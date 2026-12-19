use super::*;
use crate::{
    client::{Reply, Route, WireBackend, WireFuture},
    wire::{NativeStarted, Session},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicI64, AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use zeroize::Zeroizing;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("router-auth-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn token(byte: u8) -> String {
    URL_SAFE_NO_PAD.encode([byte; 32])
}
fn session(now: i64, access: u8, refresh: u8) -> Session {
    Session {
        version: "1".into(),
        access_token: Zeroizing::new(token(access)),
        refresh_token: Zeroizing::new(token(refresh)),
        access_expires_at: now + 600,
        refresh_expires_at: 1800000000 + 2592000,
        audience: ORIGIN.into(),
        session_id: token(3),
        policy_epoch: 1,
        user_id: "user-1".into(),
        username: "alice".into(),
        organization_id: "org-1".into(),
    }
}
fn started() -> NativeStarted {
    NativeStarted {
        version: "1".into(),
        transaction: token(9),
        verification_uri: format!("{ORIGIN}/auth/native/verify?transaction={}", token(9)),
        short_code: "ABCD-EF2_".into(),
        expires_in: 600,
        interval: 5,
    }
}
fn reply(status: u16, value: Value) -> Result<Reply> {
    Ok(Reply {
        status,
        body: Zeroizing::new(serde_json::to_vec(&value).unwrap()),
    })
}
type Handler = Arc<dyn Fn(Route, Value) -> WireFuture<'static> + Send + Sync>;
struct Mock(Handler);
impl WireBackend for Mock {
    fn post(&self, route: Route, body: Zeroizing<Vec<u8>>) -> WireFuture<'_> {
        let value = serde_json::from_slice(&body).unwrap();
        (self.0)(route, value)
    }
}
fn client(temp: &Temp, handler: Handler, clock: Arc<AtomicI64>) -> NativeClient {
    NativeClient::with_wire(
        AuthStore::open(&temp.0).unwrap(),
        Arc::new(Mock(handler)),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    )
}
fn basic() -> Handler {
    Arc::new(|route, _| {
        Box::pin(async move {
            match route {
                Route::Start => reply(201, json!(started())),
                Route::Poll => reply(
                    200,
                    json!({"status":"authenticated","session":session(1800000000,1,2)}),
                ),
                Route::Logout | Route::Cancel => reply(204, Value::Null),
                _ => Err(AuthError::Unavailable),
            }
        })
    })
}
async fn login(c: &NativeClient) {
    c.begin("cli", "Synthetic device").await.unwrap();
    assert_eq!(c.poll().await.unwrap().phase, "authenticated");
}

#[tokio::test]
async fn slow_clock_accepts_login_and_rotates_before_gateway_expiry() {
    for skew in [31, 60, 90] {
        let temp = Temp::new();
        let clock = Arc::new(AtomicI64::new(1800000000 - skew));
        let h: Handler = Arc::new(move |route, body| {
            if route != Route::Refresh {
                return basic()(route, body);
            }
            Box::pin(async move { reply(200, json!(session(1800000480 + skew, 4, 5))) })
        });
        let c = client(&temp, h, clock.clone());
        login(&c).await;
        clock.store(1800000479, Ordering::SeqCst);
        assert!(c.access_token().await.unwrap().token() == token(1));
        clock.store(1800000480, Ordering::SeqCst);
        let summary = c.maintain().await.unwrap();
        assert_eq!(summary.refresh_expires_at, Some(1800000000 + 2592000));
        assert!(c.current_grant().await.unwrap().token() == token(4));
    }
}

#[tokio::test]
async fn excessive_clock_skew_is_diagnosed_without_replaying_rotation() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    login(&client(&temp, basic(), clock.clone())).await;
    clock.store(1800000580, Ordering::SeqCst);
    let h: Handler = Arc::new(|route, _| {
        assert_eq!(route, Route::Refresh);
        Box::pin(async { reply(200, json!(session(1800000671, 4, 5))) })
    });
    let c = client(&temp, h, clock);
    let (stop, receiver) = tokio::sync::watch::channel(false);
    tokio::time::timeout(
        Duration::from_secs(3),
        c.run_maintenance_with_errors(receiver, |error| {
            assert_eq!(error.code(), "AUTH_CLOCK_SKEW");
            stop.send(true).unwrap();
        }),
    )
    .await
    .unwrap();
    assert!(c.access_token().await.is_err());
    let summary = c.summary().await.unwrap();
    assert_eq!(summary.phase, "needs_login");
    assert_eq!(summary.last_error.as_deref(), Some("AUTH_CLOCK_SKEW"));
    let path = temp.0.join("auth/state.json");
    let disk: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(disk["schema_version"], 1);
    assert_eq!(disk["last_error"], "SessionExpired");
    assert!(!disk["revocations"].as_array().unwrap().is_empty());
    let restarted = client(&temp, basic(), Arc::new(AtomicI64::new(1800000580)));
    assert_eq!(
        restarted.recover().await.unwrap().last_error.as_deref(),
        Some("AUTH_CLOCK_SKEW")
    );
    login(&restarted).await;
    assert!(restarted.access_token().await.is_err());
    assert_eq!(
        restarted.summary().await.unwrap().last_error.as_deref(),
        Some("ROUTER_SESSION_EXPIRED")
    );
}

#[tokio::test]
async fn unavailable_clock_marker_does_not_block_login_cleanup() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000 - 91));
    let c = client(&temp, basic(), clock);
    std::fs::create_dir(temp.0.join("auth/clock-skew.generation")).unwrap();
    c.begin("cli", "Synthetic device").await.unwrap();
    assert_eq!(c.poll().await.unwrap_err(), AuthError::ClockSkew);
    let summary = c.summary().await.unwrap();
    assert_eq!(summary.phase, "needs_login");
    assert_eq!(
        summary.last_error.as_deref(),
        Some("ROUTER_SESSION_EXPIRED")
    );
    assert!(summary.remote_revocation_pending);
}

#[tokio::test]
async fn maintenance_does_not_repeat_rotations_at_family_deadline() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    login(&client(&temp, basic(), clock.clone())).await;
    let deadline = 1800000000 + 2592000;
    clock.store(deadline - 100, Ordering::SeqCst);
    let h: Handler = Arc::new(move |route, body| {
        assert_eq!(route, Route::Refresh);
        assert!(body["refresh_token"] == token(2));
        Box::pin(async move { reply(200, json!(session(deadline - 600, 4, 5))) })
    });
    let c = client(&temp, h, clock.clone());
    c.maintain().await.unwrap();
    clock.store(deadline - 85, Ordering::SeqCst);
    assert!(c.access_token().await.unwrap().token() == token(4));
    clock.store(deadline, Ordering::SeqCst);
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::SessionExpired)
    ));
}

#[tokio::test]
async fn native_maintenance_completes_login_refreshes_and_recovers_offline_logout() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let online = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let refreshes = Arc::new(AtomicUsize::new(0));
    let h: Handler = {
        let online = online.clone();
        let refreshes = refreshes.clone();
        let clock = clock.clone();
        Arc::new(move |route, _| {
            let online = online.clone();
            let refreshes = refreshes.clone();
            let clock = clock.clone();
            Box::pin(async move {
                if !online.load(Ordering::SeqCst) {
                    return Err(AuthError::Unavailable);
                }
                match route {
                    Route::Start => reply(201, json!(started())),
                    Route::Poll => reply(
                        200,
                        json!({"status":"authenticated","session":session(1800000000,1,2)}),
                    ),
                    Route::Refresh => {
                        refreshes.fetch_add(1, Ordering::SeqCst);
                        reply(200, json!(session(clock.load(Ordering::SeqCst), 4, 5)))
                    }
                    Route::Cancel | Route::Logout => reply(204, Value::Null),
                }
            })
        })
    };
    let c = client(&temp, h.clone(), clock.clone());
    assert_eq!(c.maintain().await.unwrap().phase, "logged_out");
    c.begin("desktop", "Synthetic desktop").await.unwrap();
    assert_eq!(c.maintain().await.unwrap().phase, "authenticated");
    assert_eq!(refreshes.load(Ordering::SeqCst), 0);
    clock.store(1800000571, Ordering::SeqCst);
    assert_eq!(c.maintain().await.unwrap().phase, "authenticated");
    assert_eq!(refreshes.load(Ordering::SeqCst), 1);
    online.store(false, Ordering::SeqCst);
    assert_eq!(c.logout().await.unwrap().phase, "logout_pending");
    let restarted = client(&temp, h, clock);
    assert!(
        restarted
            .maintain()
            .await
            .unwrap()
            .remote_revocation_pending
    );
    online.store(true, Ordering::SeqCst);
    assert_eq!(restarted.maintain().await.unwrap().phase, "logged_out");
    assert_eq!(refreshes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn maintenance_does_not_replay_failed_exchange_or_resume_cancelled_login() {
    for failure in [
        AuthError::Unavailable,
        AuthError::LoginDenied,
        AuthError::MembershipRequired,
    ] {
        let temp = Temp::new();
        let polls = Arc::new(AtomicUsize::new(0));
        let handler: Handler = {
            let polls = polls.clone();
            Arc::new(move |route, _| {
                let polls = polls.clone();
                Box::pin(async move {
                    match route {
                        Route::Start => reply(201, json!(started())),
                        Route::Poll => {
                            polls.fetch_add(1, Ordering::SeqCst);
                            Err(failure)
                        }
                        Route::Cancel | Route::Logout => reply(204, Value::Null),
                        _ => panic!("failed login must not refresh"),
                    }
                })
            })
        };
        let c = client(&temp, handler, Arc::new(AtomicI64::new(1800000000)));
        c.begin("desktop", "Synthetic desktop").await.unwrap();
        assert_eq!(c.maintain().await.unwrap_err(), failure);
        let summary = c.maintain().await.unwrap();
        assert_eq!(
            summary.phase,
            if failure == AuthError::MembershipRequired {
                "membership_required"
            } else {
                "needs_login"
            }
        );
        assert_eq!(summary.last_error.as_deref(), Some(failure.code()));
        c.begin("desktop", "Replacement login").await.unwrap();
        c.logout().await.unwrap();
        assert_eq!(c.maintain().await.unwrap().phase, "logged_out");
        assert_eq!(polls.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn shared_fixture_and_private_store_are_independent_from_identity_and_keys() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../testdata/router-auth-v1/protocol.json"
    ))
    .unwrap();
    let s: Session = serde_json::from_value(fixture["session"].clone()).unwrap();
    s.validate().unwrap();
    assert_eq!(fixture["origin"], ORIGIN);
    let temp = Temp::new();
    std::fs::write(temp.0.join("credentials.json"), "model-key-canary").unwrap();
    std::fs::create_dir(temp.0.join("identity")).unwrap();
    let c = client(&temp, basic(), Arc::new(AtomicI64::new(1800000000)));
    login(&c).await;
    let grant = c.access_token().await.unwrap();
    assert_eq!(grant.token(), token(1));
    assert!(!format!("{grant:?}").contains(&token(1)));
    let summary = serde_json::to_string(&c.summary().await.unwrap()).unwrap();
    assert!(!summary.contains(&token(1)) && !summary.contains(&token(2)));
    assert_eq!(
        std::fs::read_to_string(temp.0.join("credentials.json")).unwrap(),
        "model-key-canary"
    );
    assert_eq!(
        std::fs::read_dir(temp.0.join("identity")).unwrap().count(),
        0
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(temp.0.join("auth/state.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[tokio::test]
async fn concurrent_clients_refresh_once_and_never_extend_the_family() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let count = Arc::new(AtomicUsize::new(0));
    let h: Handler = {
        let count = count.clone();
        Arc::new(move |r, _| {
            let count = count.clone();
            Box::pin(async move {
                match r {
                    Route::Start => reply(201, json!(started())),
                    Route::Poll => reply(
                        200,
                        json!({"status":"authenticated","session":session(1800000000,1,2)}),
                    ),
                    Route::Refresh => {
                        count.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        reply(200, json!(session(1800000580, 4, 5)))
                    }
                    _ => reply(204, Value::Null),
                }
            })
        })
    };
    let a = client(&temp, h.clone(), clock.clone());
    login(&a).await;
    let b = client(&temp, h, clock.clone());
    clock.store(1800000580, Ordering::SeqCst);
    let (a, b) = tokio::join!(a.access_token(), b.access_token());
    assert_eq!(a.unwrap().token(), token(4));
    assert_eq!(b.unwrap().token(), token(4));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn offline_logout_survives_restart_and_cannot_be_used_for_requests() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp, basic(), clock.clone());
    login(&c).await;
    let offline: Handler = Arc::new(|_, _| Box::pin(async { Err(AuthError::Unavailable) }));
    let c = client(&temp, offline, clock.clone());
    assert_eq!(c.logout().await.unwrap().phase, "logout_pending");
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::LoginRequired)
    ));
    let c = client(&temp, basic(), clock);
    assert_eq!(c.summary().await.unwrap().phase, "logout_pending");
    c.recover_cleanup().await.unwrap();
    assert_eq!(c.summary().await.unwrap().phase, "logged_out");
}

#[tokio::test]
async fn lost_refresh_response_is_not_replayed() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp, basic(), clock.clone());
    login(&c).await;
    clock.store(1800000580, Ordering::SeqCst);
    let count = Arc::new(AtomicUsize::new(0));
    let h: Handler = {
        let count = count.clone();
        Arc::new(move |r, _| {
            let count = count.clone();
            Box::pin(async move {
                if r == Route::Refresh {
                    count.fetch_add(1, Ordering::SeqCst);
                    Err(AuthError::Unavailable)
                } else {
                    reply(204, Value::Null)
                }
            })
        })
    };
    let c = client(&temp, h.clone(), clock.clone());
    assert!(c.access_token().await.is_err());
    let c = client(&temp, h, clock);
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::SessionExpired) | Err(AuthError::LoginRequired)
    ));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn corrupt_future_schema_or_symlink_is_not_reset() {
    let temp = Temp::new();
    let c = client(&temp, basic(), Arc::new(AtomicI64::new(1800000000)));
    login(&c).await;
    let path = temp.0.join("auth/state.json");
    let data = std::fs::read(&path).unwrap();
    let mut v: Value = serde_json::from_slice(&data).unwrap();
    v["schema_version"] = json!(99);
    let invalid = serde_json::to_vec(&v).unwrap();
    std::fs::write(&path, &invalid).unwrap();
    assert!(matches!(
        AuthStore::open(&temp.0),
        Err(AuthError::InvalidState)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), invalid);
    #[cfg(unix)]
    {
        std::fs::remove_file(&path).unwrap();
        let target = temp.0.join("target");
        std::fs::write(&target, &data).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert!(AuthStore::open(&temp.0).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), data);
    }
}

#[tokio::test]
async fn logout_during_refresh_rejects_late_result_without_waiting_for_network() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let base = client(&temp, basic(), clock.clone());
    login(&base).await;
    clock.store(1800000580, Ordering::SeqCst);
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let h: Handler = {
        let entered = entered.clone();
        let release = release.clone();
        Arc::new(move |route, _| {
            let entered = entered.clone();
            let release = release.clone();
            Box::pin(async move {
                if route == Route::Refresh {
                    entered.notify_one();
                    release.notified().await;
                    reply(200, json!(session(1800000580, 4, 5)))
                } else {
                    reply(204, Value::Null)
                }
            })
        })
    };
    let c = client(&temp, h, clock);
    let refreshing = {
        let c = c.clone();
        tokio::spawn(async move { c.access_token().await })
    };
    entered.notified().await;
    assert_eq!(c.summary().await.unwrap().phase, "refreshing");
    let summary = tokio::time::timeout(Duration::from_secs(1), c.logout())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary.phase, "logged_out");
    release.notify_one();
    assert!(matches!(
        refreshing.await.unwrap(),
        Err(AuthError::Conflict)
    ));
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::LoginRequired)
    ));
    assert_eq!(c.summary().await.unwrap().phase, "logout_pending");
    c.recover_cleanup().await.unwrap();
    assert_eq!(c.summary().await.unwrap().phase, "logged_out");
}

#[tokio::test]
async fn late_login_result_and_old_feedback_cannot_replace_a_new_generation() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let base = client(&temp, basic(), clock.clone());
    login(&base).await;
    let old_grant = base.access_token().await.unwrap();
    base.logout().await.unwrap();
    let other: Handler = Arc::new(|route, body| {
        if route == Route::Poll {
            return Box::pin(async {
                let mut s = session(1800000000, 7, 8);
                s.user_id = "user-2".into();
                s.username = "bob".into();
                s.session_id = token(6);
                reply(200, json!({"status":"authenticated","session":s}))
            });
        }
        (basic())(route, body)
    });
    let base = client(&temp, other, clock.clone());
    login(&base).await;
    assert_eq!(
        base.summary().await.unwrap().account.unwrap().user_id,
        "user-2"
    );
    base.feedback(&old_grant, AuthError::MembershipRequired)
        .await
        .unwrap();
    assert_eq!(base.summary().await.unwrap().phase, "authenticated");
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let h: Handler = {
        let entered = entered.clone();
        let release = release.clone();
        Arc::new(move |route, _| {
            let entered = entered.clone();
            let release = release.clone();
            Box::pin(async move {
                match route {
                    Route::Start => reply(201, json!(started())),
                    Route::Poll => {
                        entered.notify_one();
                        release.notified().await;
                        reply(
                            200,
                            json!({"status":"authenticated","session":session(1800000000,7,8)}),
                        )
                    }
                    _ => reply(204, Value::Null),
                }
            })
        })
    };
    let c = client(&temp, h, clock);
    c.begin("desktop", "Account switch").await.unwrap();
    let polling = {
        let c = c.clone();
        tokio::spawn(async move { c.poll().await })
    };
    entered.notified().await;
    c.logout().await.unwrap();
    release.notify_one();
    assert!(matches!(polling.await.unwrap(), Err(AuthError::Conflict)));
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::LoginRequired)
    ));
    c.recover_cleanup().await.unwrap();
}

#[tokio::test]
async fn failed_rotation_write_and_abandoned_future_never_reuse_refresh() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp, basic(), clock.clone());
    login(&c).await;
    clock.store(1800000580, Ordering::SeqCst);
    let store = c.store().clone();
    let failures = store.fail_write.clone();
    let count = Arc::new(AtomicUsize::new(0));
    let h: Handler = {
        let count = count.clone();
        Arc::new(move |route, _| {
            let failures = failures.clone();
            let count = count.clone();
            Box::pin(async move {
                if route == Route::Refresh {
                    count.fetch_add(1, Ordering::SeqCst);
                    failures.store(true, Ordering::SeqCst);
                    reply(200, json!(session(1800000580, 4, 5)))
                } else {
                    reply(204, Value::Null)
                }
            })
        })
    };
    let c = NativeClient::with_wire(store, Arc::new(Mock(h)), Arc::new(|| 1800000580));
    assert!(matches!(c.access_token().await, Err(AuthError::Storage)));
    assert!(c.access_token().await.is_err());
    assert_eq!(count.load(Ordering::SeqCst), 1);

    let temp2 = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp2, basic(), clock.clone());
    login(&c).await;
    clock.store(1800000580, Ordering::SeqCst);
    let entered = Arc::new(tokio::sync::Notify::new());
    let h: Handler = {
        let entered = entered.clone();
        Arc::new(move |route, _| {
            let entered = entered.clone();
            Box::pin(async move {
                if route == Route::Refresh {
                    entered.notify_one();
                    std::future::pending().await
                } else {
                    reply(204, Value::Null)
                }
            })
        })
    };
    let c = client(&temp2, h, clock);
    let task = {
        let c = c.clone();
        tokio::spawn(async move { c.access_token().await })
    };
    entered.notified().await;
    task.abort();
    let _ = task.await;
    assert_eq!(c.recover().await.unwrap().phase, "needs_login");
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::SessionExpired)
    ));
}

#[tokio::test]
async fn malformed_or_cross_origin_response_cannot_activate_credentials() {
    let temp = Temp::new();
    let h: Handler = Arc::new(|route, _| {
        Box::pin(async move {
            match route {
                Route::Start => {
                    let mut s = started();
                    s.verification_uri = "https://attacker.invalid/".into();
                    reply(201, json!(s))
                }
                _ => Err(AuthError::Unavailable),
            }
        })
    });
    let c = client(&temp, h, Arc::new(AtomicI64::new(1800000000)));
    assert!(matches!(
        c.begin("cli", "Synthetic").await,
        Err(AuthError::Unavailable)
    ));
    assert!(c.access_token().await.is_err());
}

#[tokio::test]
async fn read_only_probe_grants_never_rotate_nearly_expired_access() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp, basic(), clock.clone());
    login(&c).await;
    clock.store(1800000580, Ordering::SeqCst);
    let grant = c.current_grant().await.unwrap();
    assert!(grant.token() == token(1));
    clock.store(1800000601, Ordering::SeqCst);
    assert!(matches!(
        c.current_grant().await,
        Err(AuthError::SessionExpired)
    ));
}

#[tokio::test]
async fn unavailable_feedback_preserves_account_and_confirmed_success_recovers_it() {
    let temp = Temp::new();
    let c = client(&temp, basic(), Arc::new(AtomicI64::new(1800000000)));
    login(&c).await;
    let grant = c.access_token().await.unwrap();
    c.feedback(&grant, AuthError::Unavailable).await.unwrap();
    let summary = c.summary().await.unwrap();
    assert_eq!(summary.phase, "unavailable");
    assert!(summary.account.is_some());
    c.confirmed(&grant).await.unwrap();
    assert_eq!(c.summary().await.unwrap().phase, "authenticated");
    c.logout().await.unwrap();
    c.confirmed(&grant).await.unwrap();
    assert_eq!(c.summary().await.unwrap().phase, "logged_out");
}

#[tokio::test]
async fn member_rejection_during_refresh_remains_an_explicit_denied_state() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let c = client(&temp, basic(), clock.clone());
    login(&c).await;
    clock.store(1800000580, Ordering::SeqCst);
    let h: Handler = Arc::new(|_, _| {
        Box::pin(async {
            reply(
                403,
                json!({"code":"ORG_MEMBERSHIP_REQUIRED","error":"ORG_MEMBERSHIP_REQUIRED"}),
            )
        })
    });
    let c = client(&temp, h, clock);
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::MembershipRequired)
    ));
    assert_eq!(c.summary().await.unwrap().phase, "membership_required");
    assert!(matches!(
        c.access_token().await,
        Err(AuthError::MembershipRequired)
    ));
}

#[tokio::test]
async fn interrupted_or_unpersisted_final_exchange_requires_a_new_login() {
    let temp = Temp::new();
    let clock = Arc::new(AtomicI64::new(1800000000));
    let entered = Arc::new(tokio::sync::Notify::new());
    let h: Handler = {
        let entered = entered.clone();
        Arc::new(move |route, body| {
            let entered = entered.clone();
            if route == Route::Poll {
                return Box::pin(async move {
                    entered.notify_one();
                    std::future::pending().await
                });
            }
            (basic())(route, body)
        })
    };
    let c = client(&temp, h, clock.clone());
    c.begin("cli", "Interrupted login").await.unwrap();
    let task = {
        let c = c.clone();
        tokio::spawn(async move { c.poll().await })
    };
    entered.notified().await;
    task.abort();
    let _ = task.await;
    let polled = Arc::new(AtomicUsize::new(0));
    let h: Handler = {
        let polled = polled.clone();
        Arc::new(move |route, body| {
            if route == Route::Poll {
                polled.fetch_add(1, Ordering::SeqCst);
            }
            (basic())(route, body)
        })
    };
    let reopened = client(&temp, h, clock);
    assert!(matches!(
        reopened.poll().await,
        Err(AuthError::LoginRequired)
    ));
    assert_eq!(polled.load(Ordering::SeqCst), 0);
    assert!(reopened.summary().await.unwrap().account.is_none());

    let temp2 = Temp::new();
    let store = AuthStore::open(&temp2.0).unwrap();
    let fail = store.fail_write.clone();
    let h: Handler = Arc::new(move |route, body| {
        if route == Route::Poll {
            fail.store(true, Ordering::SeqCst);
        }
        (basic())(route, body)
    });
    let c = NativeClient::with_wire(store, Arc::new(Mock(h)), Arc::new(|| 1800000000));
    c.begin("desktop", "Write failure").await.unwrap();
    assert!(matches!(c.poll().await, Err(AuthError::Storage)));
    assert!(c.summary().await.unwrap().account.is_none());
    assert!(c.access_token().await.is_err());
    c.recover_cleanup().await.unwrap();
}

#[test]
fn process_writer() {
    let Ok(root) = std::env::var("ROUTER_AUTH_TEST_PROCESS_DIR") else {
        return;
    };
    let store = AuthStore::open(std::path::Path::new(&root)).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    if std::env::var("ROUTER_AUTH_TEST_PROCESS_MODE").as_deref() == Ok("refresh") {
        let count_path = PathBuf::from(root).join("refresh-count");
        let h: Handler = Arc::new(move |route, _| {
            let count_path = count_path.clone();
            Box::pin(async move {
                if route != Route::Refresh {
                    return Err(AuthError::Unavailable);
                }
                use std::io::Write;
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(count_path)
                    .unwrap();
                f.write_all(b"r").unwrap();
                tokio::time::sleep(Duration::from_millis(100)).await;
                reply(200, json!(session(1800000580, 4, 5)))
            })
        });
        let client = NativeClient::with_wire(store, Arc::new(Mock(h)), Arc::new(|| 1800000580));
        let grant = runtime.block_on(client.access_token()).unwrap();
        assert!(grant.token() == token(4));
        return;
    }
    for _ in 0..10 {
        runtime
            .block_on(store.change(|s| {
                s.next_generation()?;
                Ok(())
            }))
            .unwrap();
    }
}

#[tokio::test]
async fn independent_processes_rotate_a_family_only_once() {
    let temp = Temp::new();
    let c = client(&temp, basic(), Arc::new(AtomicI64::new(1800000000)));
    login(&c).await;
    let exe = std::env::current_exe().unwrap();
    let mut children = Vec::new();
    for _ in 0..4 {
        children.push(
            std::process::Command::new(&exe)
                .args(["--exact", "tests::process_writer"])
                .env("ROUTER_AUTH_TEST_PROCESS_DIR", &temp.0)
                .env("ROUTER_AUTH_TEST_PROCESS_MODE", "refresh")
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(std::fs::read(temp.0.join("refresh-count")).unwrap(), b"r");
}

#[tokio::test]
#[ignore = "driven by the Go HTTPS session interoperability harness"]
async fn external_https_session_client() {
    let root = std::env::var("MTLS_TEST_AUTH_STATE_DIR").unwrap();
    let roots = std::fs::read_to_string(std::env::var("MTLS_TEST_AUTH_CA_FILE").unwrap()).unwrap();
    let port = std::env::var("MTLS_TEST_AUTH_PORT")
        .unwrap()
        .parse::<u16>()
        .unwrap();
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let store = AuthStore::open(std::path::Path::new(&root)).unwrap();
    let c = NativeClient::https_fixture(store, &roots, address);
    c.begin("cli", "Rust HTTPS interoperability").await.unwrap();
    c.poll().await.unwrap();
    let grant = c.access_token().await.unwrap();
    let http = reqwest::Client::builder()
        .tls_backend_rustls()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .tls_certs_only(reqwest::Certificate::from_pem_bundle(roots.as_bytes()).unwrap())
        .resolve("gateway.codeasier.top", address)
        .build()
        .unwrap();
    let url = format!("{ORIGIN}:{port}/test/model");
    let response = http
        .get(&url)
        .header("X-Codeasier-Session", grant.token())
        .header("Authorization", "Bearer synthetic-model-key")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 204);
    c.feedback(&grant, AuthError::SessionExpired).await.unwrap();
    let next = c.access_token().await.unwrap();
    assert!(next.token() != grant.token());
    assert_eq!(c.logout().await.unwrap().phase, "logged_out");
    let response = http
        .get(&url)
        .header("X-Codeasier-Session", next.token())
        .header("Authorization", "Bearer synthetic-model-key")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
    let bad = Temp::new();
    let untrusted = NativeClient::https_fixture(AuthStore::open(&bad.0).unwrap(), "", address);
    assert!(matches!(
        untrusted.begin("cli", "Untrusted TLS").await,
        Err(AuthError::Unavailable)
    ));
    assert!(!format!("{untrusted:?}").contains("synthetic-model-key"));
}

#[tokio::test]
async fn independent_processes_share_private_atomic_state() {
    let temp = Temp::new();
    let store = AuthStore::open(&temp.0).unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut children = Vec::new();
    for _ in 0..4 {
        children.push(
            std::process::Command::new(&exe)
                .args(["--exact", "tests::process_writer"])
                .env("ROUTER_AUTH_TEST_PROCESS_DIR", &temp.0)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(store.read().await.unwrap().generation, 40);
}

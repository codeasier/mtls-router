use super::*;

#[test]
fn maintenance_event_only_contains_utc_time_event_and_code() {
    let event = maintenance_event(AuthError::ClockSkew);
    let time = event["timestamp"].as_str().unwrap();
    assert!(time.ends_with('Z'));
    chrono::DateTime::parse_from_rfc3339(time).unwrap();
    assert_eq!(
        event,
        json!({"timestamp":time,"event":"auth_maintenance_failed","code":"AUTH_CLOCK_SKEW"})
    );
}
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn summary(phase: &str) -> AuthSummary {
    AuthSummary {
        generation: 7,
        phase: phase.into(),
        account: None,
        access_expires_at: None,
        refresh_expires_at: None,
        verification_uri: None,
        short_code: None,
        remote_revocation_pending: false,
        last_error: None,
    }
}

#[test]
fn login_observer_rejects_replacement_generations_and_reports_terminal_errors() {
    let mut state = summary("authenticated");
    state.account = Some(router_auth::wire::Member {
        user_id: "fixture-user".into(),
        username: "fixture-member".into(),
        organization_id: "fixture-org".into(),
    });
    assert!(login_complete(&state, 7).unwrap());
    assert_eq!(
        login_complete(&state, 6).unwrap_err().code(),
        "AUTH_OPERATION_CONFLICT"
    );
    for phase in ["login_pending", "refreshing"] {
        assert!(!login_complete(&summary(phase), 7).unwrap());
    }
    for (phase, code) in [
        ("logged_out", "ROUTER_LOGIN_REQUIRED"),
        ("logout_pending", "ROUTER_LOGIN_REQUIRED"),
        ("login_expired", "AUTH_LOGIN_EXPIRED"),
        ("membership_required", "ORG_MEMBERSHIP_REQUIRED"),
        ("unavailable", "AUTH_UNAVAILABLE"),
    ] {
        assert_eq!(login_complete(&summary(phase), 7).unwrap_err().code(), code);
    }
    for code in [
        "AUTH_LOGIN_DENIED",
        "AUTH_LOGIN_CANCELLED",
        "AUTH_LOGIN_EXPIRED",
    ] {
        let mut state = summary("needs_login");
        state.last_error = Some(code.into());
        assert_eq!(login_complete(&state, 7).unwrap_err().code(), code);
    }
}

#[test]
fn no_browser_boolean_is_login_only_and_unknown_secret_inputs_are_rejected() {
    let parse = |args: &[&str]| {
        options(
            [
                "--data-dir",
                "/unused-fixture",
                "--listen",
                "127.0.0.1:19099",
            ]
            .into_iter()
            .chain(args.iter().copied())
            .map(String::from),
        )
    };
    assert!(parse(&["login", "--no-browser"]).unwrap().no_browser);
    assert!(parse(&["--no-browser=true", "login"]).unwrap().no_browser);
    assert!(!parse(&["login", "--no-browser=false"]).unwrap().no_browser);
    for args in [
        vec!["auth", "status", "--no-browser"],
        vec!["serve", "--no-browser=false"],
        vec!["login", "--token", "private-canary"],
        vec!["serve", "--upstream", "https://other.invalid"],
    ] {
        assert_eq!(parse(&args).err().unwrap().code(), "CLI_INVALID_ARGUMENTS");
    }
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn long_lived_client_and_login_waiter_observe_same_directory_updates() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let dir = Temp(std::env::temp_dir().join(format!(
        "cli-auth-relogin-{}-{}",
        std::process::id(),
        now.as_nanos()
    )));
    let client = NativeClient::new(AuthStore::for_runtime(&dir.0).unwrap()).unwrap();
    assert_eq!(client.summary().await.unwrap().phase, "logged_out");
    let observer = client.clone();
    let waiting = tokio::spawn(async move { wait_for_login(&observer, 1).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    // Simulate a second native process atomically committing its completed login.
    let mut state = json!({
        "schema_version":1,"origin":ORIGIN,"generation":1,
        "active":{
            "version":"1","access_token":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "refresh_token":"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA",
            "access_expires_at":now.as_secs()+600,"refresh_expires_at":now.as_secs()+2592000,
            "audience":ORIGIN,"session_id":"CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCA",
            "policy_epoch":1,"user_id":"fixture-user","username":"fixture-member","organization_id":"fixture-org"
        },
        "pending":null,"refreshing":false,"refresh_needed":false,
        "revocations":[],"cancellations":[],"last_error":null
    });
    let path = dir.0.join("auth/state.json");
    private_files::atomic_write(&path, &serde_json::to_vec(&state).unwrap()).unwrap();
    assert_eq!(waiting.await.unwrap().unwrap().phase, "authenticated");
    let first = client.current_grant().await.unwrap();
    assert_eq!(first.generation, 1);
    state["generation"] = json!(2);
    state["active"]["access_token"] = json!("DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDA");
    state["active"]["user_id"] = json!("another-user");
    private_files::atomic_write(&path, &serde_json::to_vec(&state).unwrap()).unwrap();
    let second = client.current_grant().await.unwrap();
    assert_eq!(second.generation, 2);
    assert_ne!(first.token(), second.token());
    assert_eq!(
        client.summary().await.unwrap().account.unwrap().user_id,
        "another-user"
    );
    let observer = client.clone();
    let waiting = tokio::spawn(async move { wait_for_login(&observer, 2).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    state["generation"] = json!(3);
    state["active"] = serde_json::Value::Null;
    private_files::atomic_write(&path, &serde_json::to_vec(&state).unwrap()).unwrap();
    assert_eq!(
        waiting.await.unwrap().unwrap_err().code(),
        "AUTH_OPERATION_CONFLICT"
    );
    assert_eq!(
        client.current_grant().await.unwrap_err(),
        AuthError::LoginRequired
    );
    assert!(!dir.0.join("identity").exists());
}

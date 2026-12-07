use super::test_support::{boxed_bytes, boxed_channel, start_https_handler, PeerCertificate};
use super::*;
use bytes::Bytes;
use http::{Request, Response};
use http_body_util::{BodyExt, Full};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, Notify};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "session-core-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn client(active: bool) -> (Temp, router_auth::NativeClient, String) {
    let dir = Temp::new();
    let store = router_auth::AuthStore::open(&dir.0).unwrap();
    let mut fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../testdata/router-auth-v1/protocol.json"
    ))
    .unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    fixture["session"]["access_expires_at"] = serde_json::json!(now + 600);
    fixture["session"]["refresh_expires_at"] = serde_json::json!(now + 2592000);
    let token = fixture["session"]["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let state = serde_json::json!({"schema_version":1,"origin":router_auth::ORIGIN,"generation":1,"active":if active {fixture["session"].clone()}else{serde_json::Value::Null},"pending":null,"refreshing":false,"refresh_needed":false,"revocations":[],"cancellations":[],"last_error":null});
    write_state(&dir, &state);
    (dir, router_auth::NativeClient::new(store).unwrap(), token)
}
fn write_state(dir: &Temp, state: &serde_json::Value) {
    let path = dir.0.join("auth/state.json");
    std::fs::write(&path, serde_json::to_vec(state).unwrap()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}
fn proxy(
    client: router_auth::NativeClient,
    server: &super::test_support::TestMtlsServer,
) -> ReverseProxy {
    let uri = server.url.parse().unwrap();
    let materials = TlsMaterials::session_fixture(client, uri, server.certs.ca.clone());
    ReverseProxy::new(
        server.url.parse().unwrap(),
        MtlsTransport::new(&materials, TlsMinVersion::Tls12).unwrap(),
    )
}

#[tokio::test]
async fn session_proxy_uses_no_client_certificate_and_preserves_business_credentials() {
    let (_dir, client, expected) = client(true);
    let received = Arc::new(AtomicUsize::new(0));
    let server = start_https_handler({
        let received = received.clone();
        move |request| {
            let received = received.clone();
            let expected = expected.clone();
            async move {
                received.fetch_add(1, Ordering::SeqCst);
                assert!(request.extensions().get::<PeerCertificate>().is_none());
                assert!(request.headers()["x-codeasier-session"] == expected);
                assert_eq!(request.headers()["authorization"], "Bearer model-canary");
                assert_eq!(request.headers()["x-api-key"], "key-canary");
                assert!(!request.headers().contains_key("x-codeasier-user"));
                assert!(!request.headers().contains_key("x-codeasier-auth-status"));
                let body = request.into_body().collect().await.unwrap().to_bytes();
                assert_eq!(body, "payload");
                Response::builder()
                    .header("x-codeasier-auth-status", "session_expired")
                    .header("x-codeasier-session", "must-not-escape")
                    .body(boxed_bytes("ok"))
                    .unwrap()
            }
        }
    })
    .await;
    let proxy = proxy(client, &server);
    let response = proxy
        .handle(
            Request::builder()
                .method("POST")
                .uri("/v1/messages?stream=true")
                .header("Authorization", "Bearer model-canary")
                .header("x-api-key", "key-canary")
                .header("x-codeasier-session", "attacker-session")
                .header("x-codeasier-user", "attacker")
                .header("x-codeasier-auth-status", "membership_required")
                .header("Connection", "x-codeasier-session")
                .body(Full::new(Bytes::from_static(b"payload")))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 200);
    assert!(!response.headers().contains_key("x-codeasier-session"));
    assert!(!response.headers().contains_key("x-codeasier-auth-status"));
    assert_eq!(received.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn ambiguous_credentials_or_changed_origin_fail_before_forwarding() {
    let (_dir, client, _) = client(true);
    let count = Arc::new(AtomicUsize::new(0));
    let server = start_https_handler({
        let count = count.clone();
        move |_| {
            let count = count.clone();
            async move {
                count.fetch_add(1, Ordering::SeqCst);
                Response::new(boxed_bytes("unexpected"))
            }
        }
    })
    .await;
    let proxy = proxy(client.clone(), &server);
    for path in [
        "/auth/session",
        "//auth/native/start",
        "/%61uth/session",
        "/v1/../auth/session",
        "/%2fauth/session",
    ] {
        let response = proxy
            .handle(
                Request::builder()
                    .uri(path)
                    .header("Authorization", "model-key")
                    .body(Full::new(Bytes::new()))
                    .unwrap(),
            )
            .await;
        assert_eq!(response.status(), 400);
    }
    for key in ["authorization", "x-api-key"] {
        let response = proxy
            .handle(
                Request::builder()
                    .uri("/v1/models")
                    .header(key, "one")
                    .header(key, "two")
                    .body(Full::new(Bytes::new()))
                    .unwrap(),
            )
            .await;
        assert_eq!(response.status(), 400);
    }
    let response = proxy
        .handle(
            Request::builder()
                .uri("/v1/models")
                .header("Connection", "Authorization")
                .header("Authorization", "model-key")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 400);
    let materials = TlsMaterials::from_session(client);
    assert!(
        materials.client_cert_pem().is_empty()
            && materials.client_key_pem().is_empty()
            && materials.upstream_ca_pem().is_empty()
    );
    let transport = MtlsTransport::new(&materials, TlsMinVersion::Tls12).unwrap();
    let changed = ReverseProxy::new(server.url.parse().unwrap(), transport);
    let response = changed
        .handle(
            Request::builder()
                .uri("/v1/models")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 502);
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn session_feedback_requires_the_trusted_status_signal_and_matching_status() {
    let (_dir, client, _) = client(true);
    let server = start_https_handler(|request| async move {
        let mut response = Response::builder()
            .status(401)
            .body(boxed_bytes("business rejection"))
            .unwrap();
        if request.uri().path() == "/denied" {
            *response.status_mut() = http::StatusCode::FORBIDDEN;
            response.headers_mut().insert(
                "x-codeasier-auth-status",
                http::HeaderValue::from_static("membership_required"),
            );
        }
        if request.uri().path() == "/mismatch" {
            response.headers_mut().insert(
                "x-codeasier-auth-status",
                http::HeaderValue::from_static("membership_required"),
            );
        }
        response
    })
    .await;
    let proxy = proxy(client.clone(), &server);
    for path in ["/business", "/mismatch"] {
        let response = proxy
            .handle(
                Request::builder()
                    .uri(path)
                    .body(Full::new(Bytes::new()))
                    .unwrap(),
            )
            .await;
        assert_eq!(response.status(), 401);
        assert_eq!(client.summary().await.unwrap().phase, "authenticated");
    }
    let response = proxy
        .handle(
            Request::builder()
                .uri("/denied")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 403);
    assert_eq!(client.summary().await.unwrap().phase, "membership_required");
}

#[tokio::test]
async fn session_upload_and_sse_remain_streaming_across_local_deactivation() {
    let (dir, client, _) = client(true);
    let release = Arc::new(Notify::new());
    let (seen_tx, mut seen_rx) = mpsc::channel(1);
    let server = start_https_handler({
        let release = release.clone();
        move |mut request| {
            let release = release.clone();
            let seen = seen_tx.clone();
            async move {
                if request.uri().path() == "/upload" {
                    let frame = request
                        .body_mut()
                        .frame()
                        .await
                        .unwrap()
                        .unwrap()
                        .into_data()
                        .unwrap();
                    assert_eq!(frame, "first");
                    seen.send(()).await.unwrap();
                    let tail = request.into_body().collect().await.unwrap().to_bytes();
                    assert_eq!(tail, "tail");
                    return Response::new(boxed_bytes("uploaded"));
                }
                let (tx, rx) = mpsc::channel(2);
                tokio::spawn(async move {
                    tx.send(Bytes::from_static(b"data: first\n\n"))
                        .await
                        .unwrap();
                    release.notified().await;
                    let _ = tx.send(Bytes::from_static(b"data: done\n\n")).await;
                });
                Response::builder()
                    .header("Content-Type", "text/event-stream")
                    .body(boxed_channel(rx))
                    .unwrap()
            }
        }
    })
    .await;
    let proxy = Arc::new(proxy(client, &server));
    let (tx, rx) = mpsc::channel(2);
    tx.send(Bytes::from_static(b"first")).await.unwrap();
    let upload = {
        let proxy = proxy.clone();
        tokio::spawn(async move {
            proxy
                .handle(
                    Request::builder()
                        .method("POST")
                        .uri("/upload")
                        .body(boxed_channel(rx))
                        .unwrap(),
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(1), seen_rx.recv())
        .await
        .unwrap()
        .unwrap();
    tx.send(Bytes::from_static(b"tail")).await.unwrap();
    drop(tx);
    assert_eq!(upload.await.unwrap().status(), 200);
    let response = proxy
        .handle(
            Request::builder()
                .uri("/stream")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
    let mut body = response.into_body();
    let frame = tokio::time::timeout(Duration::from_secs(1), body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(frame.into_data().unwrap(), "data: first\n\n");
    let mut state: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.0.join("auth/state.json")).unwrap()).unwrap();
    state["active"] = serde_json::Value::Null;
    state["generation"] = serde_json::json!(2);
    write_state(&dir, &state);
    let response = proxy
        .handle(
            Request::builder()
                .uri("/v1/models")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 401);
    release.notify_one();
    assert_eq!(body.collect().await.unwrap().to_bytes(), "data: done\n\n");
}

#[tokio::test]
async fn session_management_starts_without_login_and_keeps_code_owned_auth_identity() {
    let (dir, client, _) = client(false);
    let supervisor = RouterSupervisor::spawn(SupervisorConfig {
        defaults: RouterDefaults {
            listen_addr: "127.0.0.1:0".into(),
            upstream_url: router_auth::ORIGIN.into(),
            ..RouterDefaults::default()
        },
        env: RouterEnv::default(),
        flags: RouterFlags::default(),
        materials: TlsMaterials::from_session(client),
        identity: BuildInfo::default().with_session_auth(),
        limits: SupervisorLimits::default(),
        logger: None,
    });
    let address = supervisor.start().await.unwrap();
    let health = super::personal_tests::request(&address, "/health").await;
    assert_eq!(health.status(), 200);
    let body = health.into_body().collect().await.unwrap().to_bytes();
    let health: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(health["status"], "degraded");
    assert_eq!(health["auth"]["status"], "logged_out");
    assert_eq!(health["auth"]["remote_revocation_pending"], false);
    assert_eq!(health["auth"].as_object().unwrap().len(), 2);
    let version = super::personal_tests::request(&address, "/version")
        .await
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let version: serde_json::Value = serde_json::from_slice(&version).unwrap();
    assert_eq!(version["upstream_auth"], "gitcode_oauth");
    assert_eq!(version["auth_protocol_version"], "1");
    let missing = super::personal_tests::request(&address, "/v1/models").await;
    assert_eq!(missing.status(), 401);
    write_state(
        &dir,
        &serde_json::json!({"schema_version":99,"access_token":"health-secret-canary"}),
    );
    let health = super::personal_tests::request(&address, "/health").await;
    assert_eq!(health.status(), 200);
    let body = health.into_body().collect().await.unwrap().to_bytes();
    let health: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(health["status"], "degraded");
    assert_eq!(health["auth"]["status"], "unavailable");
    assert!(!String::from_utf8_lossy(&body).contains("health-secret-canary"));
    supervisor.shutdown().await.unwrap();
}

#[tokio::test]
async fn session_management_ignores_proxy_saturation_and_slow_auth_probe() {
    let (_dir, client, token) = client(true);
    let started = Arc::new(Notify::new());
    let server = start_https_handler({
        let started = started.clone();
        move |request| {
            let started = started.clone();
            let token = token.clone();
            async move {
                match request.uri().path() {
                    "/auth/session" => {
                        assert_eq!(
                            request.headers()["authorization"],
                            format!("Bearer {token}")
                        );
                        assert!(request.headers().get("x-api-key").is_none());
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        Response::builder()
                            .status(503)
                            .header("X-Codeasier-Auth-Status", "unavailable")
                            .body(boxed_bytes("{}"))
                            .unwrap()
                    }
                    "/v1/hang" => {
                        started.notify_one();
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        Response::new(boxed_bytes("{}"))
                    }
                    _ => panic!("management path reached upstream"),
                }
            }
        }
    })
    .await;
    let supervisor = RouterSupervisor::spawn(SupervisorConfig {
        defaults: RouterDefaults {
            listen_addr: "127.0.0.1:0".into(),
            upstream_url: server.url.clone(),
            timeout: Duration::from_secs(1),
            ..RouterDefaults::default()
        },
        env: RouterEnv::default(),
        flags: RouterFlags::default(),
        materials: TlsMaterials::session_fixture(
            client,
            server.url.parse().unwrap(),
            server.certs.ca.clone(),
        ),
        identity: BuildInfo::default().with_session_auth(),
        limits: SupervisorLimits {
            request_timeout: Duration::from_millis(50),
            max_concurrent_requests: 1,
            ..SupervisorLimits::default()
        },
        logger: None,
    });
    let address = supervisor.start().await.unwrap();
    let first = tokio::spawn({
        let address = address.clone();
        async move {
            super::personal_tests::request(&address, "/v1/hang")
                .await
                .status()
        }
    });
    tokio::time::timeout(Duration::from_secs(1), started.notified())
        .await
        .unwrap();
    let second = tokio::spawn({
        let address = address.clone();
        async move {
            super::personal_tests::request(&address, "/v1/hang")
                .await
                .status()
        }
    });
    assert_eq!(
        super::personal_tests::request(&address, "/version")
            .await
            .status(),
        200
    );
    let health = super::personal_tests::request(&address, "/health").await;
    assert_eq!(health.status(), 200);
    let body = health.into_body().collect().await.unwrap().to_bytes();
    let health: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(health["status"], "degraded");
    assert_eq!(health["auth"]["status"], "unavailable");
    assert_eq!(first.await.unwrap(), 504);
    assert_eq!(second.await.unwrap(), 504);
    assert_eq!(supervisor.status().max_active_requests, 1);
    supervisor.shutdown().await.unwrap();
}

#[tokio::test]
async fn session_requests_are_not_replayed_and_response_cancellation_reaches_upstream() {
    let (_dir, client, _) = client(true);
    let calls = Arc::new(AtomicUsize::new(0));
    let cancelled = Arc::new(Notify::new());
    let server = super::test_support::start_https_optional_handler({
        let calls = calls.clone();
        let cancelled = cancelled.clone();
        move |request| {
            let calls = calls.clone();
            let cancelled = cancelled.clone();
            async move {
                if request.uri().path() == "/reset" {
                    calls.fetch_add(1, Ordering::SeqCst);
                    let _ = request.into_body().collect().await;
                    return None;
                }
                let (tx, rx) = mpsc::channel(1);
                tokio::spawn(async move {
                    let _ = tx.send(Bytes::from_static(b"data: first\n\n")).await;
                    tx.closed().await;
                    cancelled.notify_one();
                });
                Some(
                    Response::builder()
                        .header("Content-Type", "text/event-stream")
                        .body(boxed_channel(rx))
                        .unwrap(),
                )
            }
        }
    })
    .await;
    let proxy = proxy(client, &server);
    let response = proxy
        .handle(
            Request::builder()
                .method("POST")
                .uri("/reset")
                .body(Full::new(Bytes::from_static(b"model-payload")))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status(), 502);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let mut stream = proxy
        .handle(
            Request::builder()
                .uri("/cancel")
                .body(Full::new(Bytes::new()))
                .unwrap(),
        )
        .await
        .into_body();
    let _ = stream.frame().await.unwrap().unwrap();
    drop(stream);
    tokio::time::timeout(Duration::from_secs(1), cancelled.notified())
        .await
        .unwrap();
}

#[tokio::test]
async fn session_probe_is_read_only_and_requires_a_successful_authenticated_endpoint() {
    let (_dir, client, _) = client(true);
    let status = Arc::new(AtomicUsize::new(401));
    let server = start_https_handler({
        let status = status.clone();
        move |request| {
            let status = status.clone();
            async move {
                assert_eq!(request.uri().path(), "/auth/session");
                assert!(request.headers().get("Authorization").is_some());
                assert!(request.headers().get("x-api-key").is_none());
                Response::builder()
                    .status(status.load(Ordering::SeqCst) as u16)
                    .body(boxed_bytes("{}"))
                    .unwrap()
            }
        }
    })
    .await;
    let materials = TlsMaterials::session_fixture(
        client.clone(),
        server.url.parse().unwrap(),
        server.certs.ca.clone(),
    );
    let transport = MtlsTransport::new(&materials, TlsMinVersion::Tls12).unwrap();
    let config = load_router_config(
        RouterDefaults {
            upstream_url: server.url.clone(),
            ..RouterDefaults::default()
        },
        &RouterEnv::default(),
        &RouterFlags::default(),
    )
    .unwrap();
    let probe = Prober::new(&config, &transport).unwrap();
    assert!(probe.probe().await.is_err());
    status.store(200, Ordering::SeqCst);
    assert!(probe.probe().await.is_ok());
    assert_eq!(client.summary().await.unwrap().phase, "authenticated");
}

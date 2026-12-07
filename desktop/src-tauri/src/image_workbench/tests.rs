use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::manager_core::process::{Identity, Status};

use super::channel::{BoundSession, ChannelHooks, TrustTarget};
use super::error::SafeKind;

#[test]
fn conformance_vectors_never_send_authorization_on_failure() {
    let raw = include_str!(
        "../../../../internal/manager/trustedrouter/testdata/workbench-conformance.json"
    );
    let file: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert!(raw.contains("HTTP_PROXY"));
    let key = file["key_canary"].as_str().unwrap();
    for case in file["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        if case["kind"].as_str() == Some("invariant") {
            continue;
        }
        if case["listen"].as_str() != Some("loopback") {
            let target = TrustTarget {
                expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
                authority: case["listen"]
                    .as_str()
                    .unwrap_or("10.66.0.2:19099")
                    .to_owned(),
                pid: 91,
                deployment_id: "prod-a".into(),
                protocol_version: "4".into(),
                started_at: "start".into(),
                executable: "/router".into(),
                binary_path: "/router".into(),
            };
            let err = BoundSession::connect(
                &target,
                &ChannelHooks::default(),
                Instant::now() + Duration::from_millis(50),
                Arc::new(AtomicBool::new(false)),
            )
            .err()
            .expect(id);
            assert_eq!(err.kind, SafeKind::Identity, "{id}");
            continue;
        }
        let seen_auth = Arc::new(AtomicBool::new(false));
        let hang = case["hang"].as_str().unwrap_or("").to_owned();
        let version_status = case["version_status"].as_u64().unwrap_or(200) as u16;
        let connection = case["connection"]
            .as_str()
            .unwrap_or("keep-alive")
            .to_owned();
        let version = case.get("version").cloned();
        let process = case["process"].as_str().unwrap_or("genuine").to_owned();
        let server = TestHttp::start({
            let seen_auth = seen_auth.clone();
            let hang = hang.clone();
            move |req| {
                if !req.authorization.is_empty() {
                    seen_auth.store(true, Ordering::SeqCst);
                }
                if req.path == "/version" {
                    if hang == "version" {
                        thread::sleep(Duration::from_millis(80));
                    }
                    return version_response(version_status, &connection, version.as_ref());
                }
                if req.path == "/health" {
                    return (200, "keep-alive", br#"{"status":"ok"}"#.to_vec());
                }
                (
                    200,
                    "keep-alive",
                    br#"{"data":[{"id":"model-a"}]}"#.to_vec(),
                )
            }
        });
        let target = TrustTarget {
            expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
            authority: server.authority(),
            pid: 91,
            deployment_id: "prod-a".into(),
            protocol_version: "4".into(),
            started_at: "start".into(),
            executable: "/router".into(),
            binary_path: "/router".into(),
        };
        let validate = if process == "stale" {
            Some(Arc::new(|_identity: &Identity, _path: &str| Ok(Status::Stale)) as _)
        } else {
            Some(Arc::new(|_identity: &Identity, _path: &str| Ok(Status::Genuine)) as _)
        };
        let hooks = ChannelHooks {
            dial: None,
            validate,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        if case["id"].as_str() == Some("cancel_during_version") {
            cancel.store(true, Ordering::SeqCst);
        }
        let deadline = Instant::now()
            + if hang == "version" {
                Duration::from_millis(20)
            } else {
                Duration::from_secs(2)
            };
        let result =
            BoundSession::connect(&target, &hooks, deadline, cancel).and_then(|mut session| {
                session.get(
                    "/v1/models",
                    &format!("Bearer {key}"),
                    Instant::now() + Duration::from_secs(1),
                    1024,
                )
            });
        let expect_auth = case["expect_authorization"].as_bool().unwrap_or(false);
        if expect_auth {
            assert!(result.is_ok(), "{id} {result:?}");
            assert!(seen_auth.load(Ordering::SeqCst), "{id} missing auth");
        } else {
            assert!(result.is_err(), "{id} succeeded");
            assert!(
                !seen_auth.load(Ordering::SeqCst),
                "{id} leaked Authorization"
            );
        }
    }
}

fn version_response(
    status: u16,
    connection: &str,
    version: Option<&serde_json::Value>,
) -> (u16, &'static str, Vec<u8>) {
    if status == 302 {
        return (302, "keep-alive", Vec::new());
    }
    if status == 101 || connection == "upgrade" {
        return (101, "upgrade", Vec::new());
    }
    let body = if let Some(version) = version {
        serde_json::to_vec(&serde_json::json!({
            "pid": version["pid"],
            "deployment_id": version["deployment_id"],
            "management_protocol_version": version["management_protocol_version"],
            "upstream_auth":"per_user_mtls","auth_protocol_version":"1"
        }))
        .unwrap()
    } else {
        br#"{"pid":91,"deployment_id":"prod-a","management_protocol_version":"4","upstream_auth":"per_user_mtls","auth_protocol_version":"1"}"#.to_vec()
    };
    let close = if connection == "close" {
        "close"
    } else {
        "keep-alive"
    };
    (200, close, body)
}

#[test]
fn session_workbench_never_sends_key_to_wrong_auth_or_process_generation() {
    use router_contract::upstream_auth::UpstreamAuth;
    use serde_json::json;

    for expected_auth in [Some(UpstreamAuth::GitcodeOauth), None] {
        for process_status in [Status::Genuine, Status::Stale, Status::Absent] {
            for patch in [
                json!({}),
                json!({"upstream_auth":"per_user_mtls"}),
                json!({"upstream_auth":"unknown"}),
                json!({"upstream_auth":null}),
                json!({"auth_protocol_version":"99"}),
                json!({"pid":92}),
                json!({"deployment_id":"other"}),
                json!({"management_protocol_version":"3"}),
            ] {
                let allow = expected_auth.is_some()
                    && process_status == Status::Genuine
                    && patch.as_object().unwrap().is_empty();
                let mut version = json!({
                    "pid":91, "deployment_id":"prod-a", "management_protocol_version":"4",
                    "upstream_auth":"gitcode_oauth", "auth_protocol_version":"1",
                });
                for (key, value) in patch.as_object().unwrap() {
                    version[key] = value.clone();
                }
                let count = Arc::new(AtomicU64::new(0));
                let observed = count.clone();
                let server = TestHttp::start(move |request| {
                    if !request.authorization.is_empty() {
                        observed.fetch_add(1, Ordering::SeqCst);
                    }
                    match request.path.as_str() {
                        "/version" => (200, "keep-alive", serde_json::to_vec(&version).unwrap()),
                        "/health" => (200, "keep-alive", br#"{"status":"ok"}"#.to_vec()),
                        _ => (200, "keep-alive", br#"{"data":[]}"#.to_vec()),
                    }
                });
                let target = TrustTarget {
                    expected_auth,
                    authority: server.authority(),
                    pid: 91,
                    deployment_id: "prod-a".into(),
                    protocol_version: "4".into(),
                    started_at: "start".into(),
                    executable: "/router".into(),
                    binary_path: "/router".into(),
                };
                let hooks = ChannelHooks {
                    validate: Some(Arc::new(move |_, _| Ok(process_status))),
                    ..ChannelHooks::default()
                };
                let result = BoundSession::connect(
                    &target,
                    &hooks,
                    Instant::now() + Duration::from_secs(2),
                    Arc::new(AtomicBool::new(false)),
                )
                .and_then(|mut session| {
                    let deadline = Instant::now() + Duration::from_secs(2);
                    session.get(
                        "/v1/models",
                        "Bearer workbench-session-key-canary",
                        deadline,
                        1024,
                    )?;
                    session.post(
                        "/v1/images/generations",
                        "Bearer workbench-session-key-canary",
                        b"{}",
                        deadline,
                        1024,
                    )
                });
                assert_eq!(
                    result.is_ok(),
                    allow,
                    "{expected_auth:?} {process_status:?} {patch}"
                );
                assert_eq!(count.load(Ordering::SeqCst), if allow { 2 } else { 0 });
            }
        }
    }
}

struct TestReq {
    path: String,
    authorization: String,
}

#[test]
fn workbench_uses_recorded_identity_instead_of_blessing_a_reused_pid() {
    use crate::manager_core::trustedrouter::{
        normalize_listener, Discovery, RemoteVersion, RouterIdentity,
    };
    use crate::manager_core::Classification;
    use router_contract::upstream_auth::UpstreamAuth;

    let keys = Arc::new(AtomicU64::new(0));
    let observed = keys.clone();
    let server = TestHttp::start(move |request| {
        if !request.authorization.is_empty() {
            observed.fetch_add(1, Ordering::SeqCst);
        }
        (200, "keep-alive", br#"{"pid":91,"deployment_id":"prod-a","management_protocol_version":"4","upstream_auth":"gitcode_oauth","auth_protocol_version":"1"}"#.to_vec())
    });
    let listener = normalize_listener(&server.authority()).unwrap();
    let mut found = Discovery {
        classification: Classification::ExternalCompatible,
        owner: "cli".into(),
        listen_addr: listener.router_base_url.clone(),
        version: RemoteVersion {
            pid: 91,
            deployment_id: "prod-a".into(),
            management_protocol_version: "4".into(),
        },
        state: RouterIdentity {
            pid: 91,
            owner: "cli".into(),
            listen_addr: listener.router_base_url.clone(),
            binary_path: "/recorded/router".into(),
            process_started_at: "recorded-start".into(),
            process_executable: "/recorded/router".into(),
            deployment_id: "prod-a".into(),
            management_protocol_version: "4".into(),
        },
    };
    let target =
        TrustTarget::from_discovery(&listener, &found, UpstreamAuth::GitcodeOauth, "prod-a", "4")
            .unwrap();
    let hooks = ChannelHooks {
        validate: Some(Arc::new(|identity, binary| {
            assert_eq!(identity.started_at, "recorded-start");
            assert_eq!(identity.executable, "/recorded/router");
            assert_eq!(binary, "/recorded/router");
            Ok(Status::Stale)
        })),
        ..ChannelHooks::default()
    };
    let result = BoundSession::connect(
        &target,
        &hooks,
        Instant::now() + Duration::from_secs(2),
        Arc::new(AtomicBool::new(false)),
    )
    .and_then(|mut session| {
        session.get(
            "/v1/models",
            "Bearer reused-pid-key-canary",
            Instant::now() + Duration::from_secs(2),
            1024,
        )
    });
    assert!(result.is_err());
    assert_eq!(keys.load(Ordering::SeqCst), 0);
    found.classification = Classification::UnknownOccupant;
    assert!(TrustTarget::from_discovery(
        &listener,
        &found,
        UpstreamAuth::GitcodeOauth,
        "prod-a",
        "4"
    )
    .is_err());
}

struct TestHttp {
    addr: std::net::SocketAddr,
    running: Arc<AtomicBool>,
}

impl TestHttp {
    fn start(
        handler: impl Fn(&TestReq) -> (u16, &'static str, Vec<u8>) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        thread::spawn(move || {
            let handler = Arc::new(handler);
            while flag.load(Ordering::SeqCst) {
                if let Ok((stream, _)) = listener.accept() {
                    let handler = handler.clone();
                    thread::spawn(move || serve(stream, handler.as_ref()));
                } else {
                    break;
                }
            }
        });
        Self { addr, running }
    }

    fn authority(&self) -> String {
        self.addr.to_string()
    }
}

impl Drop for TestHttp {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(20));
    }
}

fn serve(mut stream: TcpStream, handler: &dyn Fn(&TestReq) -> (u16, &'static str, Vec<u8>)) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    loop {
        let mut headers = Vec::new();
        let mut byte = [0u8; 1];
        while headers.len() < 64 * 1024 {
            if stream.read(&mut byte).ok() != Some(1) {
                return;
            }
            headers.push(byte[0]);
            if headers.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let text = String::from_utf8_lossy(&headers);
        let mut lines = text.split("\r\n");
        let request_line = lines.next().unwrap_or("");
        let mut parts = request_line.split_whitespace();
        let _method = parts.next();
        let target = parts.next().unwrap_or("/");
        let path = target.split('?').next().unwrap_or(target).to_owned();
        let mut authorization = String::new();
        for line in lines {
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("Authorization") {
                    authorization = value.trim().to_owned();
                }
            }
        }
        let (status, connection, body) = handler(&TestReq {
            path,
            authorization,
        });
        if status == 302 {
            let _ = stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return;
        }
        if status == 101 {
            let _ = stream.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n");
            return;
        }
        let header = format!(
            "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n",
            body.len()
        );
        if stream.write_all(header.as_bytes()).is_err() || stream.write_all(&body).is_err() {
            return;
        }
        if connection == "close" {
            return;
        }
    }
}

#[allow(dead_code)]
static COUNTER: AtomicU64 = AtomicU64::new(0);

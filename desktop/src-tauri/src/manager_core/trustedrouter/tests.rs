use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::manager_core::apikeyusage::{Period, REQUEST_TIMEOUT};
use crate::manager_core::httpget::{TestRequest, TestResponse, TestServer};
use crate::manager_core::process::{Identity, Status};
use crate::manager_core::types::Classification;
use crate::protocol::{ErrorCode, RouterOwner};

use super::channel::{trusted_state_matches, Channel, VERSION_BUDGET};
use super::coordinator::{Coordinator, StartOutcome, TrustedLifecycle, USAGE_ESTABLISH_BUDGET};
use super::listener::normalize_listener;
use super::{Binding, Discovery, RemoteVersion, RouterIdentity, StartedIdentity};

const CHANNEL_KEY: &str = "channel-key-canary-7831";

fn trusted_fixture(listener: &super::Listener) -> Discovery {
    Discovery {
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
            binary_path: "/router".into(),
            process_started_at: "start".into(),
            process_executable: "/router".into(),
            deployment_id: "prod-a".into(),
            management_protocol_version: "4".into(),
        },
    }
}

fn genuine_process(
    _: &Identity,
    _: &str,
) -> Result<Status, crate::manager_core::process::ProcessError> {
    Ok(Status::Genuine)
}

fn version_body() -> Vec<u8> {
    br#"{"pid":91,"deployment_id":"prod-a","management_protocol_version":"4","upstream_auth":"per_user_mtls","auth_protocol_version":"1"}"#.to_vec()
}

fn listener_for(url: &str) -> super::Listener {
    let host = url.trim_start_matches("http://");
    normalize_listener(host).expect("listener")
}

struct LifecycleStub {
    calls: AtomicUsize,
    owner: Mutex<Option<RouterOwner>>,
    remaining: Mutex<Option<Duration>>,
    state: StartedIdentity,
    error: Option<ErrorCode>,
}

impl LifecycleStub {
    fn new(state: StartedIdentity) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            owner: Mutex::new(None),
            remaining: Mutex::new(None),
            state,
            error: None,
        }
    }
}

impl TrustedLifecycle for LifecycleStub {
    fn start(&self, owner: RouterOwner, deadline: Instant) -> StartOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.owner.lock().unwrap() = Some(owner);
        *self.remaining.lock().unwrap() = deadline.checked_duration_since(Instant::now());
        StartOutcome {
            state: self.state.clone(),
            error: self.error.map(|code| {
                crate::manager_core::errors::closed_error(code, "router could not be started")
            }),
        }
    }
}

#[test]
fn normalize_listener_strict_numeric_loopback() {
    let cases = [
        (
            "127.0.0.1:19099",
            Some((
                "127.0.0.1:19099",
                "http://127.0.0.1:19099",
                "http://127.0.0.1:19099/v1",
            )),
        ),
        (
            "127.42.1.9:1",
            Some((
                "127.42.1.9:1",
                "http://127.42.1.9:1",
                "http://127.42.1.9:1/v1",
            )),
        ),
        (
            "[::1]:65535",
            Some(("[::1]:65535", "http://[::1]:65535", "http://[::1]:65535/v1")),
        ),
        ("localhost:19099", None),
        ("0.0.0.0:19099", None),
        ("192.168.1.2:19099", None),
        ("[::2]:19099", None),
        ("127.0.0.1:0", None),
        ("127.0.0.1:65536", None),
        ("127.0.0.1", None),
    ];
    for (input, want) in cases {
        match (normalize_listener(input), want) {
            (Ok(got), Some((authority, router, api))) => {
                assert_eq!(got.authority, authority);
                assert_eq!(got.router_base_url, router);
                assert_eq!(got.api_base_url, api);
            }
            (Err(_), None) => {}
            other => panic!("{input}: {other:?}"),
        }
    }
}

#[test]
fn channel_validates_and_fetches_on_exactly_one_connection() {
    let dials = Arc::new(AtomicUsize::new(0));
    let connections = Arc::new(Mutex::new(Vec::new()));
    let seen = connections.clone();
    let server = TestServer::start(move |request: &TestRequest| {
        seen.lock().unwrap().push(request.connection_id);
        match request.path.as_str() {
            "/version" => {
                assert!(request.authorization.is_empty());
                TestResponse::json(200, version_body())
            }
            "/v1/models" => {
                assert_eq!(request.authorization, format!("Bearer {CHANNEL_KEY}"));
                TestResponse::json(200, br#"{"data":[{"id":"model-a"}]}"#.to_vec())
            }
            _ => TestResponse::json(404, Vec::new()),
        }
    });
    let listener = listener_for(&server.url());
    let dial_count = dials.clone();
    let authority = listener.authority.clone();
    let models = Channel {
        expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
        simplify: false,
        dial: Some(Arc::new(move |addr| {
            assert_eq!(addr, authority);
            dial_count.fetch_add(1, Ordering::SeqCst);
            TcpStream::connect(addr)
        })),
        validate_process: Some(Arc::new(genuine_process)),
    }
    .fetch(
        &listener,
        &trusted_fixture(&listener),
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect("fetch");
    assert_eq!(models, ["model-a"]);
    let ids = connections.lock().unwrap().clone();
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], ids[1]);
}

#[test]
fn channel_fetches_usage_on_exactly_one_connection() {
    assert_usage_on_exactly_one_connection(
        br#"{"period":"7d","summary":{"requests":4,"prompt_tokens":8,"completion_tokens":2,"cost":0.5},"by_model":[]}"#,
    );
}

#[test]
fn channel_fetches_jump2_usage_on_exactly_one_connection() {
    assert_usage_on_exactly_one_connection(
        br#"{"scope":"recorded_usage","apiKey":{"id":"key-id","name":"key-name"},"period":{"start":"2026-10-18T05:00:00Z","end":"2026-10-25T05:00:00Z"},"total":{"requests":4,"promptTokens":8,"completionTokens":2,"cost":0.5},"byModel":[]}"#,
    );
}

fn assert_usage_on_exactly_one_connection(body: &'static [u8]) {
    let dials = Arc::new(AtomicUsize::new(0));
    let connections = Arc::new(Mutex::new(Vec::new()));
    let seen = connections.clone();
    let server = TestServer::start(move |request: &TestRequest| {
        seen.lock().unwrap().push(request.connection_id);
        match request.path.as_str() {
            "/version" => {
                assert!(request.authorization.is_empty());
                TestResponse::json(200, version_body())
            }
            "/v1/usage" => {
                assert!(
                    request.query.starts_with("period=7d&start="),
                    "{}",
                    request.query
                );
                assert!(request.query.contains("&end="), "{}", request.query);
                assert_eq!(request.authorization, format!("Bearer {CHANNEL_KEY}"));
                TestResponse::json(200, body.to_vec())
            }
            _ => TestResponse::json(404, Vec::new()),
        }
    });
    let listener = listener_for(&server.url());
    let dial_count = dials.clone();
    let snapshot = Channel {
        expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
        simplify: false,
        dial: Some(Arc::new(move |addr| {
            dial_count.fetch_add(1, Ordering::SeqCst);
            TcpStream::connect(addr)
        })),
        validate_process: Some(Arc::new(genuine_process)),
    }
    .fetch_usage(
        &listener,
        &trusted_fixture(&listener),
        Period::SevenDays,
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect("usage");
    assert_eq!(snapshot.summary.requests, 4);
    assert_eq!(snapshot.summary.cost, 0.5);
    let ids = connections.lock().unwrap().clone();
    assert_eq!(dials.load(Ordering::SeqCst), 1);
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], ids[1]);
}

#[test]
fn channel_simplifies_mixed_catalog() {
    let validations = Arc::new(AtomicU64::new(0));
    let server = TestServer::start(|request: &TestRequest| match request.path.as_str() {
        "/version" => {
            assert!(request.authorization.is_empty());
            TestResponse::json(200, version_body())
        }
        "/v1/models" => {
            assert_eq!(request.authorization, format!("Bearer {CHANNEL_KEY}"));
            TestResponse::json(
                200,
                br#"{"data":[{"id":"provider/model"},{"id":"model-a"}]}"#.to_vec(),
            )
        }
        _ => TestResponse::json(404, Vec::new()),
    });
    let listener = listener_for(&server.url());
    let calls = validations.clone();
    let models = Channel {
        expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
        simplify: true,
        dial: None,
        validate_process: Some(Arc::new(move |identity, path| {
            calls.fetch_add(1, Ordering::SeqCst);
            genuine_process(identity, path)
        })),
    }
    .fetch(
        &listener,
        &trusted_fixture(&listener),
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect("fetch");
    assert_eq!(models, ["model-a"]);
    assert_eq!(validations.load(Ordering::SeqCst), 1);
}

#[test]
fn channel_forced_redial_fails_before_key_transmission() {
    let model_requests = Arc::new(AtomicUsize::new(0));
    let key_observed = Arc::new(AtomicUsize::new(0));
    let models = model_requests.clone();
    let keys = key_observed.clone();
    let server = TestServer::start(move |request: &TestRequest| {
        if !request.authorization.is_empty() {
            keys.fetch_add(1, Ordering::SeqCst);
        }
        if request.path == "/version" {
            return TestResponse {
                status: 200,
                body: version_body(),
                connection_close: true,
            };
        }
        models.fetch_add(1, Ordering::SeqCst);
        TestResponse::json(200, Vec::new())
    });
    let listener = listener_for(&server.url());
    let error = Channel {
        validate_process: Some(Arc::new(genuine_process)),
        ..Channel::default()
    }
    .fetch(
        &listener,
        &trusted_fixture(&listener),
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect_err("redial");
    assert_eq!(error.code, ErrorCode::ModelDiscoveryFailed);
    assert_eq!(model_requests.load(Ordering::SeqCst), 0);
    assert_eq!(key_observed.load(Ordering::SeqCst), 0);
}

#[test]
fn channel_rejects_process_swap_before_key_transmission() {
    let key_observed = Arc::new(AtomicUsize::new(0));
    let keys = key_observed.clone();
    let server = TestServer::start(move |request: &TestRequest| {
        if !request.authorization.is_empty() {
            keys.fetch_add(1, Ordering::SeqCst);
        }
        TestResponse::json(200, version_body())
    });
    let listener = listener_for(&server.url());
    let error = Channel {
        validate_process: Some(Arc::new(|_, _| Ok(Status::Stale))),
        ..Channel::default()
    }
    .fetch(
        &listener,
        &trusted_fixture(&listener),
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect_err("stale process");
    assert_eq!(error.code, ErrorCode::ModelCatalogStale);
    assert_eq!(key_observed.load(Ordering::SeqCst), 0);
}

#[test]
fn channel_rejects_version_identity_mismatch_before_key_transmission() {
    let key_observed = Arc::new(AtomicUsize::new(0));
    let keys = key_observed.clone();
    let server = TestServer::start(move |request: &TestRequest| {
        if !request.authorization.is_empty() {
            keys.fetch_add(1, Ordering::SeqCst);
        }
        TestResponse::json(
            200,
            br#"{"pid":92,"deployment_id":"other","management_protocol_version":"1","upstream_auth":"per_user_mtls","auth_protocol_version":"1"}"#.to_vec(),
        )
    });
    let listener = listener_for(&server.url());
    let error = Channel {
        validate_process: Some(Arc::new(genuine_process)),
        ..Channel::default()
    }
    .fetch(
        &listener,
        &trusted_fixture(&listener),
        CHANNEL_KEY,
        Instant::now() + Duration::from_secs(5),
    )
    .expect_err("mismatch");
    assert_eq!(error.code, ErrorCode::ModelCatalogStale);
    assert_eq!(key_observed.load(Ordering::SeqCst), 0);
}

#[test]
fn v4_shared_or_unknown_auth_generation_never_receives_a_business_key() {
    for profile in [
        None,
        Some(("shared_mtls", "1")),
        Some(("per_user_mtls", "99")),
        Some(("gitcode_oauth", "1")),
    ] {
        let observed = Arc::new(AtomicUsize::new(0));
        let keys = observed.clone();
        let server = TestServer::start(move |request: &TestRequest| {
            if !request.authorization.is_empty() {
                keys.fetch_add(1, Ordering::SeqCst);
            }
            let mut body = serde_json::json!({"pid":91,"deployment_id":"prod-a","management_protocol_version":"4"});
            if let Some((kind, version)) = profile {
                body["upstream_auth"] = kind.into();
                body["auth_protocol_version"] = version.into();
            }
            TestResponse::json(200, serde_json::to_vec(&body).unwrap())
        });
        let listener = listener_for(&server.url());
        let result = Channel {
            validate_process: Some(Arc::new(genuine_process)),
            ..Channel::default()
        }
        .fetch(
            &listener,
            &trusted_fixture(&listener),
            CHANNEL_KEY,
            Instant::now() + Duration::from_secs(5),
        );
        assert!(result.is_err());
        assert_eq!(observed.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn session_models_and_usage_require_host_auth_generation_and_os_identity() {
    use router_contract::upstream_auth::UpstreamAuth;
    use serde_json::json;

    for expected_auth in [Some(UpstreamAuth::GitcodeOauth), None] {
        for process_status in [Status::Genuine, Status::Stale, Status::Absent] {
            for patch in [
                json!({}),
                json!({"upstream_auth": "per_user_mtls"}),
                json!({"upstream_auth": "unknown"}),
                json!({"upstream_auth": null}),
                json!({"auth_protocol_version": "99"}),
                json!({"pid": 92}),
                json!({"deployment_id": "other"}),
                json!({"management_protocol_version": "3"}),
            ] {
                let allow = expected_auth.is_some()
                    && process_status == Status::Genuine
                    && patch.as_object().unwrap().is_empty();
                let keys = Arc::new(AtomicUsize::new(0));
                let observed = keys.clone();
                let mut version = json!({
                    "pid":91, "deployment_id":"prod-a", "management_protocol_version":"4",
                    "upstream_auth":"gitcode_oauth", "auth_protocol_version":"1",
                });
                for (key, value) in patch.as_object().unwrap() {
                    version[key] = value.clone();
                }
                let connections = Mutex::new(std::collections::HashSet::new());
                let server = TestServer::start(move |request: &TestRequest| {
                    if !request.authorization.is_empty() {
                        assert!(connections.lock().unwrap().contains(&request.connection_id));
                        observed.fetch_add(1, Ordering::SeqCst);
                    }
                    match request.path.as_str() {
                        "/version" => {
                            assert!(request.authorization.is_empty());
                            connections.lock().unwrap().insert(request.connection_id);
                            TestResponse::json(200, serde_json::to_vec(&version).unwrap())
                        }
                        "/v1/models" => TestResponse::json(200, br#"{"data":[{"id":"model-a"}]}"#.to_vec()),
                        "/v1/usage" => TestResponse::json(200, br#"{"period":"7d","summary":{"requests":4,"prompt_tokens":8,"completion_tokens":2,"cost":0.5},"by_model":[]}"#.to_vec()),
                        _ => TestResponse::json(404, Vec::new()),
                    }
                });
                let listener = listener_for(&server.url());
                let channel = Channel {
                    expected_auth,
                    validate_process: Some(Arc::new(move |_, _| Ok(process_status))),
                    ..Channel::default()
                };
                let trusted = trusted_fixture(&listener);
                let models = channel.fetch(
                    &listener,
                    &trusted,
                    CHANNEL_KEY,
                    Instant::now() + Duration::from_secs(2),
                );
                let usage = channel.fetch_usage(
                    &listener,
                    &trusted,
                    Period::SevenDays,
                    CHANNEL_KEY,
                    Instant::now() + Duration::from_secs(2),
                );
                assert_eq!(
                    models.is_ok(),
                    allow,
                    "{expected_auth:?} {process_status:?} {patch}"
                );
                assert_eq!(
                    usage.is_ok(),
                    allow,
                    "{expected_auth:?} {process_status:?} {patch}"
                );
                assert_eq!(keys.load(Ordering::SeqCst), if allow { 2 } else { 0 });
            }
        }
    }
}

#[test]
fn channel_rejects_non_ok_version_before_key_transmission() {
    for (name, status) in [("redirect", 302), ("upgrade", 101)] {
        let key_observed = Arc::new(AtomicUsize::new(0));
        let keys = key_observed.clone();
        let server = TestServer::start(move |request: &TestRequest| {
            if !request.authorization.is_empty() {
                keys.fetch_add(1, Ordering::SeqCst);
            }
            TestResponse::json(status, Vec::new())
        });
        let listener = listener_for(&server.url());
        let error = Channel {
            validate_process: Some(Arc::new(genuine_process)),
            ..Channel::default()
        }
        .fetch(
            &listener,
            &trusted_fixture(&listener),
            CHANNEL_KEY,
            Instant::now() + Duration::from_secs(5),
        )
        .expect_err(name);
        assert_eq!(error.code, ErrorCode::ModelDiscoveryFailed);
        assert_eq!(key_observed.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn coordinator_absent_starts_once_under_requested_owner() {
    let listener = normalize_listener("127.0.0.1:19099").unwrap();
    let trusted = trusted_fixture(&listener);
    let discoveries = Arc::new(AtomicUsize::new(0));
    let seen = discoveries.clone();
    let after = trusted.clone();
    let starter = Arc::new(LifecycleStub::new(StartedIdentity {
        pid: trusted.state.pid,
        owner: trusted.state.owner.clone(),
        listen_addr: trusted.state.listen_addr.clone(),
        deployment_id: trusted.state.deployment_id.clone(),
        management_protocol_version: trusted.state.management_protocol_version.clone(),
    }));
    let coordinator = Coordinator {
        listener: listener.clone(),
        deployment_id: "prod-a".into(),
        protocol_version: "4".into(),
        discover: Arc::new(move || {
            let count = seen.fetch_add(1, Ordering::SeqCst);
            if count == 0 {
                Discovery::absent()
            } else {
                after.clone()
            }
        }),
        lifecycle: starter.clone(),
        channel: Channel {
            expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
            dial: Some(Arc::new(|_: &str| {
                Err(io::Error::other("stop after trust test"))
            })),
            validate_process: Some(Arc::new(genuine_process)),
            simplify: false,
        },
        desktop_eligible: Arc::new(|| true),
        absent_start_ok: Arc::new(|| true),
    };
    let error = coordinator
        .fetch(
            RouterOwner::Desktop,
            "secret",
            Instant::now() + Duration::from_secs(5),
        )
        .expect_err("dial fail");
    assert_eq!(error.code, ErrorCode::ModelDiscoveryFailed);
    assert_eq!(starter.calls.load(Ordering::SeqCst), 1);
    assert_eq!(*starter.owner.lock().unwrap(), Some(RouterOwner::Desktop));
    assert_eq!(discoveries.load(Ordering::SeqCst), 2);
}

#[test]
fn coordinator_fetch_usage_gives_start_its_own_budget() {
    let listener = normalize_listener("127.0.0.1:19099").unwrap();
    let trusted = trusted_fixture(&listener);
    let discoveries = Arc::new(AtomicUsize::new(0));
    let seen = discoveries.clone();
    let after = trusted.clone();
    let starter = Arc::new(LifecycleStub::new(StartedIdentity {
        pid: trusted.state.pid,
        owner: trusted.state.owner.clone(),
        listen_addr: trusted.state.listen_addr.clone(),
        deployment_id: trusted.state.deployment_id.clone(),
        management_protocol_version: trusted.state.management_protocol_version.clone(),
    }));
    let coordinator = Coordinator {
        listener: listener.clone(),
        deployment_id: "prod-a".into(),
        protocol_version: "4".into(),
        discover: Arc::new(move || {
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                Discovery::absent()
            } else {
                after.clone()
            }
        }),
        lifecycle: starter.clone(),
        channel: Channel {
            expected_auth: Some(router_contract::upstream_auth::UpstreamAuth::PersonalMtls),
            dial: Some(Arc::new(|_: &str| Err(io::Error::other("stop")))),
            validate_process: Some(Arc::new(genuine_process)),
            simplify: false,
        },
        desktop_eligible: Arc::new(|| true),
        absent_start_ok: Arc::new(|| true),
    };
    let _ = coordinator.fetch_usage(
        RouterOwner::Desktop,
        Period::SevenDays,
        "secret",
        Instant::now() + Duration::from_secs(60),
    );
    let remaining = starter.remaining.lock().unwrap().expect("deadline");
    assert!(
        remaining >= Duration::from_secs(19) && remaining <= Duration::from_secs(21),
        "{remaining:?}"
    );
}

#[test]
fn coordinator_rejects_unsafe_states_without_start() {
    let listener = normalize_listener("127.0.0.1:19099").unwrap();
    for (name, classification, start_ok, code) in [
        (
            "unknown",
            Classification::UnknownOccupant,
            true,
            ErrorCode::PortOccupied,
        ),
        (
            "stale",
            Classification::Stale,
            true,
            ErrorCode::RouterStateStale,
        ),
        (
            "legacy",
            Classification::LegacyManaged,
            true,
            ErrorCode::RouterLegacyManaged,
        ),
        (
            "unexpected exit latch",
            Classification::Absent,
            false,
            ErrorCode::RouterStateStale,
        ),
    ] {
        let starter = Arc::new(LifecycleStub::new(StartedIdentity::default()));
        let coordinator = Coordinator {
            listener: listener.clone(),
            deployment_id: "prod-a".into(),
            protocol_version: "4".into(),
            discover: Arc::new(move || Discovery {
                classification,
                ..Discovery::absent()
            }),
            lifecycle: starter.clone(),
            channel: Channel::default(),
            desktop_eligible: Arc::new(|| true),
            absent_start_ok: Arc::new(move || start_ok),
        };
        let error = coordinator
            .fetch(
                RouterOwner::Cli,
                "secret",
                Instant::now() + Duration::from_secs(2),
            )
            .expect_err(name);
        assert_eq!(error.code, code, "{name}");
        assert_eq!(starter.calls.load(Ordering::SeqCst), 0, "{name}");
    }
}

#[test]
fn coordinator_rejects_desktop_owner_before_discovery() {
    let discoveries = Arc::new(AtomicUsize::new(0));
    let seen = discoveries.clone();
    let coordinator = Coordinator {
        listener: normalize_listener("127.0.0.1:19099").unwrap(),
        deployment_id: "prod-a".into(),
        protocol_version: "4".into(),
        discover: Arc::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
            Discovery::absent()
        }),
        lifecycle: Arc::new(LifecycleStub::new(StartedIdentity::default())),
        channel: Channel::default(),
        desktop_eligible: Arc::new(|| false),
        absent_start_ok: Arc::new(|| true),
    };
    let error = coordinator
        .fetch(
            RouterOwner::Desktop,
            CHANNEL_KEY,
            Instant::now() + Duration::from_secs(2),
        )
        .expect_err("ineligible");
    assert_eq!(error.code, ErrorCode::InvalidParams);
    assert_eq!(discoveries.load(Ordering::SeqCst), 0);
}

#[test]
fn coordinator_rejects_changed_write_binding_before_discovery() {
    let discoveries = Arc::new(AtomicUsize::new(0));
    let seen = discoveries.clone();
    let listener = normalize_listener("127.0.0.1:19099").unwrap();
    let coordinator = Coordinator {
        listener: listener.clone(),
        deployment_id: "prod-a".into(),
        protocol_version: "4".into(),
        discover: Arc::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
            Discovery::absent()
        }),
        lifecycle: Arc::new(LifecycleStub::new(StartedIdentity::default())),
        channel: Channel::default(),
        desktop_eligible: Arc::new(|| true),
        absent_start_ok: Arc::new(|| true),
    };
    let error = coordinator
        .revalidate(
            RouterOwner::Cli,
            CHANNEL_KEY,
            &Binding {
                router_base_url: "http://127.0.0.1:19100".into(),
                api_base_url: "http://127.0.0.1:19100/v1".into(),
                deployment_id: "prod-a".into(),
                protocol_version: "4".into(),
            },
            Instant::now() + Duration::from_secs(2),
        )
        .expect_err("binding");
    assert_eq!(error.code, ErrorCode::ModelCatalogStale);
    assert_eq!(discoveries.load(Ordering::SeqCst), 0);
}

#[test]
fn trusted_state_matches_only_exact_owned_or_degraded_binding() {
    let listener = normalize_listener("127.0.0.1:19099").unwrap();
    let base = trusted_fixture(&listener);
    for classification in [
        Classification::ExternalCompatible,
        Classification::DesktopOwned,
        Classification::Degraded,
    ] {
        let mut found = base.clone();
        found.classification = classification;
        if classification == Classification::DesktopOwned {
            found.owner = "desktop".into();
            found.state.owner = "desktop".into();
        }
        assert!(
            trusted_state_matches(&found, &listener, "prod-a", "4"),
            "{classification:?}"
        );
    }
    for mutate in [
        |found: &mut Discovery| found.listen_addr = "http://127.0.0.1:19100".into(),
        |found: &mut Discovery| found.state.listen_addr = "http://127.0.0.1:19100".into(),
        |found: &mut Discovery| found.version.deployment_id = "other".into(),
        |found: &mut Discovery| found.state.deployment_id = "other".into(),
        |found: &mut Discovery| found.version.management_protocol_version = "1".into(),
        |found: &mut Discovery| found.state.management_protocol_version = "1".into(),
        |found: &mut Discovery| found.state.owner = "unknown".into(),
    ] {
        let mut found = base.clone();
        mutate(&mut found);
        assert!(
            !trusted_state_matches(&found, &listener, "prod-a", "4"),
            "{found:?}"
        );
    }
}

#[test]
fn apikey_usage_deadline_covers_independent_budgets() {
    assert_eq!(
        crate::protocol::deadline(crate::protocol::Method::ApiKeyUsage),
        USAGE_ESTABLISH_BUDGET + VERSION_BUDGET + REQUEST_TIMEOUT
    );
}

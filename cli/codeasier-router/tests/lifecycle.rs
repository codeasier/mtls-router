#![cfg(unix)]
use router_contract::cli_state::ProcessRecord;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
                "codeasier-cli-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            )))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn get(address: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(stream,"GET {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer model-canary\r\nConnection: close\r\n\r\n").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn headless_serve_publishes_own_identity_and_cleans_after_sigterm() {
    let dir = Temp::new();
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = probe.local_addr().unwrap().to_string();
    drop(probe);
    let child = Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
        .args(["serve", "--data-dir"])
        .arg(&dir.0)
        .args(["--listen", &address])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = Running(child);
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let ready: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(ready["state"], "listening");
    let record: ProcessRecord =
        serde_json::from_slice(&std::fs::read(dir.0.join("router-state.json")).unwrap()).unwrap();
    let live = router_contract::process::inspect(child.0.id() as i32).unwrap();
    assert_eq!(record.pid, live.pid);
    assert_eq!(record.process_started_at, live.started_at);
    assert_eq!(record.process_executable, live.executable);
    assert_eq!(record.upstream_auth, "gitcode_oauth");
    assert_eq!(record.auth_protocol_version, "1");
    assert!(get(&address, "/version").contains("gitcode_oauth"));
    assert!(get(&address, "/health").starts_with("HTTP/1.1 200"));
    let response = get(&address, "/v1/models");
    assert!(response.contains("ROUTER_LOGIN_REQUIRED"));
    assert!(!response.contains("model-canary"));
    // Another native process can change admission state without restarting serve.
    let denied = serde_json::json!({
        "schema_version":1,"origin":router_auth::ORIGIN,"generation":5,
        "active":null,"pending":null,"refreshing":false,"refresh_needed":false,
        "revocations":[],"cancellations":[],"last_error":"MembershipRequired"
    });
    {
        let _lock =
            router_identity::private_files::Lock::acquire(&dir.0.join("auth/state.lock")).unwrap();
        router_identity::private_files::atomic_write(
            &dir.0.join("auth/state.json"),
            &serde_json::to_vec(&denied).unwrap(),
        )
        .unwrap();
    }
    assert!(get(&address, "/health").contains("membership_required"));
    assert!(get(&address, "/v1/models").contains("ORG_MEMBERSHIP_REQUIRED"));
    let logout = cli(&dir, &["logout"]);
    assert!(logout.status.success());
    assert!(String::from_utf8_lossy(&logout.stdout).contains("logged_out"));
    assert!(get(&address, "/v1/models").contains("ROUTER_LOGIN_REQUIRED"));
    assert!(child.0.try_wait().unwrap().is_none());
    assert_eq!(unsafe { libc::kill(child.0.id() as i32, libc::SIGTERM) }, 0);
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(
            Instant::now() < deadline,
            "SIGTERM shutdown exceeded its bound"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!dir.0.join("router-state.json").exists());
    let mut logs = String::new();
    child
        .0
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut logs)
        .unwrap();
    assert!(!logs.contains("model-canary"));
    assert!(!logs.contains("PRIVATE KEY"));
    assert!(!dir.0.join("identity").exists());
}

#[test]
fn occupied_port_is_not_stolen_and_no_process_record_is_published() {
    let dir = Temp::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
        .args(["serve", "--data-dir"])
        .arg(&dir.0)
        .args(["--listen", &address])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("CLI_LISTEN_FAILED"));
    assert!(!dir.0.join("router-state.json").exists());
    assert!(TcpStream::connect(address).is_ok());
}

#[test]
fn version_needs_no_user_identity_and_unknown_secret_flags_are_closed() {
    let output = Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
        .arg("--version")
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .output()
        .unwrap();
    assert!(output.status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(metadata["upstream_auth"], "gitcode_oauth");
    let output = Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
        .args(["login", "--api-key", "secret-argument-canary"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret-argument-canary"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("secret-argument-canary"));
}

fn cli(dir: &Temp, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
        .args(args)
        .arg("--data-dir")
        .arg(&dir.0)
        .output()
        .unwrap()
}

#[test]
fn status_and_logout_need_no_certificate_and_legacy_commands_only_explain_migration() {
    let dir = Temp::new();
    for args in [["identity", "status"], ["identity", "renew"]] {
        let output = cli(&dir, &args);
        assert!(output.status.success());
        let message: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(message["code"], "CLI_AUTH_MIGRATION_REQUIRED");
        assert!(message["error"].as_str().unwrap().contains("auth status"));
        assert!(
            !dir.0.exists(),
            "migration hints must not open old identity storage"
        );
    }
    for args in [
        vec!["auth", "status"],
        vec!["logout"],
        vec!["auth", "status"],
    ] {
        let output = cli(&dir, &args);
        assert!(output.status.success());
        let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(summary["phase"], "logged_out");
        assert_eq!(summary["account"], serde_json::Value::Null);
        assert_eq!(summary["remote_revocation_pending"], false);
    }
    assert!(!dir.0.join("identity").exists());
    assert!(dir.0.join("auth/state.json").exists());
}

#[test]
fn status_is_read_only_and_never_exports_private_session_or_pending_proofs() {
    use router_identity::private_files;
    let dir = Temp::new();
    router_auth::AuthStore::for_runtime(&dir.0).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let state = serde_json::json!({
        "schema_version":1,"origin":router_auth::ORIGIN,"generation":9,
        "active":{
            "version":"1","access_token":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "refresh_token":"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA",
            "access_expires_at":now+600,"refresh_expires_at":now+2592000,
            "audience":router_auth::ORIGIN,"session_id":"CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCA",
            "policy_epoch":1,"user_id":"fixture-user","username":"fixture-member","organization_id":"fixture-org"
        },
        "pending":null,"refreshing":false,"refresh_needed":false,
        "revocations":[{"family":"DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDA",
            "token":"EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEA","expires_at":now+100}],
        "cancellations":[{"transaction":"FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFA",
            "verifier":"GGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGA","expires_at":now+100}],
        "last_error":null
    });
    let path = dir.0.join("auth/state.json");
    let bytes = serde_json::to_vec(&state).unwrap();
    private_files::atomic_write(&path, &bytes).unwrap();
    let output = cli(&dir, &["auth", "status"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(summary["phase"], "authenticated");
    assert_eq!(summary["account"]["username"], "fixture-member");
    assert_eq!(summary["remote_revocation_pending"], true);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let public = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for canary in [
        state["active"]["access_token"].as_str().unwrap(),
        state["active"]["refresh_token"].as_str().unwrap(),
        state["cancellations"][0]["verifier"].as_str().unwrap(),
        state["revocations"][0]["token"].as_str().unwrap(),
    ] {
        assert!(!public.contains(canary));
    }
    assert!(!public.contains("refresh_token"));
    assert!(!public.contains("verifier"));
    assert!(!dir.0.join("identity").exists());
}

#[test]
fn corrupt_auth_state_keeps_management_available_and_is_not_reset() {
    let dir = Temp::new();
    router_auth::AuthStore::for_runtime(&dir.0).unwrap();
    let path = dir.0.join("auth/state.json");
    router_identity::private_files::atomic_write(&path, b"corrupt-state-canary").unwrap();
    let output = cli(&dir, &["auth", "status"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("AUTH_STATE_INVALID"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("corrupt-state-canary"));
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = probe.local_addr().unwrap().to_string();
    drop(probe);
    let mut child = Running(
        Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
            .args(["serve", "--data-dir"])
            .arg(&dir.0)
            .args(["--listen", &address])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.contains("listening"));
    let health = get(&address, "/health");
    assert!(health.starts_with("HTTP/1.1 200"));
    assert!(health.contains("unavailable"));
    assert!(get(&address, "/version").contains("gitcode_oauth"));
    assert_eq!(std::fs::read(&path).unwrap(), b"corrupt-state-canary");
    assert!(!dir.0.join("identity").exists());
}

#[test]
fn same_directory_lease_and_changed_record_are_not_taken_over() {
    let dir = Temp::new();
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = probe.local_addr().unwrap().to_string();
    drop(probe);
    let mut child = Running(
        Command::new(env!("CARGO_BIN_EXE_codeasier-router"))
            .args(["serve", "--data-dir"])
            .arg(&dir.0)
            .args(["--listen", &address])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.contains("listening"));
    let original = std::fs::read(dir.0.join("router-state.json")).unwrap();
    let output = cli(&dir, &["serve"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("AUTH_BUSY"));
    assert_eq!(
        std::fs::read(dir.0.join("router-state.json")).unwrap(),
        original
    );
    let replacement = b"replacement-owner-record";
    router_identity::private_files::atomic_write(&dir.0.join("router-state.json"), replacement)
        .unwrap();
    assert_eq!(unsafe { libc::kill(child.0.id() as i32, libc::SIGTERM) }, 0);
    let deadline = Instant::now() + Duration::from_secs(8);
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        std::fs::read(dir.0.join("router-state.json")).unwrap(),
        replacement
    );
}

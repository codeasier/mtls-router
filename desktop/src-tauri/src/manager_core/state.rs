//! Durable router identity state files.
//!
//! Frozen against Go `internal/manager/state` Read/WriteJSON. This module is
//! not the default sidecar runtime path.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterState {
    #[serde(default)]
    pub pid: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub listen_addr: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub binary_path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub log_path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub started_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub process_started_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub process_executable: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub desktop_session_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub installation_id: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub package_generation: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub manager_pid: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manager_process_started_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manager_process_executable: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manager_version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub router_version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub deployment_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub management_protocol_version: String,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StateError {
    NotFound,
    PermissionDenied,
    Corrupt,
    Io,
}

impl StateError {
    fn from_io(error: &io::Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            _ => Self::Io,
        }
    }
}

/// Decodes one JSON object. Missing and permission errors stay distinguishable
/// from trailing or malformed JSON (`Corrupt`).
pub fn read(path: impl AsRef<Path>) -> Result<RouterState, StateError> {
    let path = path.as_ref();
    let value: serde_json::Value = read_json(path)?;
    if value["schema_version"] == 1 && value["owner"] == "cli" {
        let parent = path.parent().ok_or(StateError::Corrupt)?;
        let meta = fs::symlink_metadata(parent).map_err(|_| StateError::Corrupt)?;
        if !meta.is_dir() {
            return Err(StateError::Corrupt);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            if meta.uid() != unsafe { libc::geteuid() }
                || meta.permissions().mode() & 0o777 != 0o700
            {
                return Err(StateError::Corrupt);
            }
        }
        #[cfg(windows)]
        if !crate::windows_security::private_permissions_ok(parent) {
            return Err(StateError::Corrupt);
        }
        let data = router_identity::private_files::read(path)
            .map_err(|_| StateError::Corrupt)?
            .ok_or(StateError::NotFound)?;
        if data.len() > 16384 {
            return Err(StateError::Corrupt);
        }
        let record: router_contract::cli_state::ProcessRecord =
            serde_json::from_slice(&data).map_err(|_| StateError::Corrupt)?;
        if record.schema_version != 1
            || record.owner != "cli"
            || router_contract::upstream_auth::UpstreamAuth::from_markers(
                &record.upstream_auth,
                &record.auth_protocol_version,
            )
            .is_none()
            || record.pid <= 0
            || record.process_started_at.is_empty()
            || !Path::new(&record.process_executable).is_absolute()
        {
            return Err(StateError::Corrupt);
        }
        let address: std::net::SocketAddr = record
            .listen_addr
            .parse()
            .map_err(|_| StateError::Corrupt)?;
        if address.ip() != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
            || address.port() == 0
        {
            return Err(StateError::Corrupt);
        }
        let mut result: RouterState =
            serde_json::from_slice(&data).map_err(|_| StateError::Corrupt)?;
        result.listen_addr = format!("http://{}", record.listen_addr);
        result.binary_path = record.process_executable;
        return Ok(result);
    }
    serde_json::from_value(value).map_err(|_| StateError::Corrupt)
}

pub fn write(path: impl AsRef<Path>, value: &RouterState) -> Result<(), StateError> {
    write_json(path, value)
}

pub fn read_json<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T, StateError> {
    let bytes = fs::read(path.as_ref()).map_err(|error| StateError::from_io(&error))?;
    let bytes = strip_bom(&bytes);
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(&mut de).map_err(|_| StateError::Corrupt)?;
    match de.end() {
        Ok(()) => Ok(value),
        Err(_) => Err(StateError::Corrupt),
    }
}

/// Writes through a same-directory temp file and rename so readers never see
/// a partial document.
pub fn write_json<T: Serialize>(path: impl AsRef<Path>, value: &T) -> Result<(), StateError> {
    let path = path.as_ref();
    let dir = path.parent().ok_or(StateError::Io)?;
    fs::create_dir_all(dir).map_err(|error| StateError::from_io(&error))?;
    let encoded = serde_json::to_vec_pretty(value).map_err(|_| StateError::Io)?;
    let tmp = dir.join(format!(
        ".{}-{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("state"),
        uuid::Uuid::new_v4().simple()
    ));
    fs::write(&tmp, encoded).map_err(|error| {
        let _ = fs::remove_file(&tmp);
        StateError::from_io(&error)
    })?;
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(StateError::from_io(&error));
    }
    Ok(())
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes)
}

/// True when a readable state file records this positive PID.
pub fn protects_pid(paths: &[impl AsRef<Path>], pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    paths.iter().any(|path| {
        read(path)
            .ok()
            .is_some_and(|value| value.pid > 0 && value.pid == pid)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager_core::process;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "mtls-manager-state-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ))
    }

    #[test]
    fn read_distinguishes_missing_corrupt_and_valid() {
        let path = temp_path("read");
        assert_eq!(read(&path), Err(StateError::NotFound));

        fs::write(&path, b"not-json").unwrap();
        assert_eq!(read(&path), Err(StateError::Corrupt));

        fs::write(&path, b"{\"pid\":4101}{\"pid\":1}").unwrap();
        assert_eq!(read(&path), Err(StateError::Corrupt));

        fs::write(&path, b"\xEF\xBB\xBF{\"pid\":4101}\n").unwrap();
        assert_eq!(read(&path).unwrap().pid, 4101);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn write_then_read_round_trips_identity_fields() {
        let path = temp_path("write");
        let value = RouterState {
            pid: 4101,
            process_started_at: "start".into(),
            process_executable: "/bin/router".into(),
            owner: "desktop".into(),
            ..RouterState::default()
        };
        write(&path, &value).unwrap();
        assert_eq!(read(&path).unwrap(), value);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn protects_pid_skips_read_errors_and_non_positive() {
        let dir = temp_path("protect-dir");
        fs::create_dir_all(&dir).unwrap();
        let desktop = dir.join("desktop-state.json");
        let cli = dir.join("cli-state.json");
        let missing = dir.join("missing-state.json");
        write(
            &desktop,
            &RouterState {
                pid: 4101,
                ..RouterState::default()
            },
        )
        .unwrap();
        fs::write(&cli, b"not-json").unwrap();

        assert!(protects_pid(&[&desktop, &cli], 4101));
        assert!(!protects_pid(&[&cli, &missing], 4201));
        assert!(!protects_pid(&[&desktop], 0));
        assert!(!protects_pid(&[&desktop], 4102));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn private_cli_record_recognizes_both_generations_without_trusting_unknown_markers() {
        use router_contract::upstream_auth::UpstreamAuth;
        let dir = temp_path("private-cli");
        router_identity::private_files::directory(&dir).unwrap();
        let path = dir.join("router-state.json");
        let mut record = router_contract::cli_state::ProcessRecord::new(
            process::Identity {
                pid: 91,
                started_at: "start".into(),
                executable: std::env::current_exe()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            },
            "127.0.0.1:19099".into(),
            "v1".into(),
            "prod-a".into(),
        );
        for mode in [UpstreamAuth::PersonalMtls, UpstreamAuth::GitcodeOauth] {
            record.upstream_auth = mode.kind().into();
            record.auth_protocol_version = mode.protocol_version().into();
            router_identity::private_files::atomic_write(
                &path,
                &serde_json::to_vec(&record).unwrap(),
            )
            .unwrap();
            let state = read(&path).unwrap();
            assert_eq!(state.listen_addr, "http://127.0.0.1:19099");
            assert_eq!(state.process_started_at, "start");
            assert_eq!(state.binary_path, record.process_executable);
        }
        record.auth_protocol_version = "99".into();
        router_identity::private_files::atomic_write(&path, &serde_json::to_vec(&record).unwrap())
            .unwrap();
        assert_eq!(read(&path), Err(StateError::Corrupt));
        record.auth_protocol_version = "1".into();
        record.upstream_auth = "unknown".into();
        router_identity::private_files::atomic_write(&path, &serde_json::to_vec(&record).unwrap())
            .unwrap();
        assert_eq!(read(&path), Err(StateError::Corrupt));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn same_identity_uses_state_process_triple() {
        let started = "2026-09-06T00:00:00.000000000Z";
        let live = process::Identity {
            pid: 9,
            started_at: started.into(),
            executable: "/bin/router".into(),
        };
        let value = RouterState {
            pid: 9,
            process_started_at: started.into(),
            process_executable: "/bin/router".into(),
            ..RouterState::default()
        };
        let managed = process::Identity {
            pid: value.pid,
            started_at: value.process_started_at,
            executable: value.process_executable,
        };
        assert_eq!(process::same_identity(&live, &managed), Ok(true));
    }
}

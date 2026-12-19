#![allow(dead_code)]

//! Rust representation of the manager protocol v4.
//!
//! This module is deliberately independent from the current sidecar transport.
//! It freezes the wire contract before the manager implementation moves into
//! the Tauri process.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

pub const MANAGEMENT_PROTOCOL_VERSION: &str = "4";

/// Legacy ancestor protocol versions that explicit migration may replace.
/// Discovery and lifecycle gating must use this single source of truth.
pub fn is_legacy_lineage_version(version: &str) -> bool {
    matches!(version, "1" | "3")
}

/// Server-side deadline for every protocol v4 method, matching Go `Deadlines()`.
pub fn deadline(method: Method) -> Duration {
    match method {
        Method::ManagerInfo | Method::RouterStatus | Method::RouterVersion => {
            Duration::from_secs(1)
        }
        Method::RouterLogs | Method::RouterInspectOccupant => Duration::from_secs(2),
        Method::RouterForceTerminateOccupant => Duration::from_secs(3),
        Method::DiagnosticsCollect
        | Method::AgentDetect
        | Method::AgentRender
        | Method::AgentPreview
        | Method::AgentCleanupPreview => Duration::from_secs(5),
        Method::RouterStop => Duration::from_secs(7),
        Method::RouterHealth => Duration::from_secs(12),
        Method::RouterStart => Duration::from_secs(20),
        Method::RouterMigrateLegacy => Duration::from_secs(27),
        Method::AgentModels | Method::AgentWrite | Method::AgentCleanupWrite => {
            Duration::from_secs(30)
        }
        Method::ApiKeyUsage => Duration::from_secs(60),
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[serde(rename = "manager.info")]
    ManagerInfo,
    #[serde(rename = "diagnostics.collect")]
    DiagnosticsCollect,
    #[serde(rename = "router.status")]
    RouterStatus,
    #[serde(rename = "router.start")]
    RouterStart,
    #[serde(rename = "router.migrate_legacy")]
    RouterMigrateLegacy,
    #[serde(rename = "router.stop")]
    RouterStop,
    #[serde(rename = "router.health")]
    RouterHealth,
    #[serde(rename = "router.version")]
    RouterVersion,
    #[serde(rename = "router.logs")]
    RouterLogs,
    #[serde(rename = "router.inspect_occupant")]
    RouterInspectOccupant,
    #[serde(rename = "router.force_terminate_occupant")]
    RouterForceTerminateOccupant,
    #[serde(rename = "agent.detect")]
    AgentDetect,
    #[serde(rename = "agent.models")]
    AgentModels,
    #[serde(rename = "agent.render")]
    AgentRender,
    #[serde(rename = "agent.preview")]
    AgentPreview,
    #[serde(rename = "agent.write")]
    AgentWrite,
    #[serde(rename = "agent.cleanup.preview")]
    AgentCleanupPreview,
    #[serde(rename = "agent.cleanup.write")]
    AgentCleanupWrite,
    #[serde(rename = "apikey.usage")]
    ApiKeyUsage,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InvalidRequest,
    UnknownMethod,
    InvalidParams,
    SidecarMissing,
    SidecarInvalid,
    RouterNotFound,
    RouterAlreadyRunning,
    RouterStartFailed,
    RouterNotReady,
    RouterDegraded,
    RouterNotOwned,
    RouterStateStale,
    RouterLegacyManaged,
    PortOccupied,
    AgentNotFound,
    ConfigInvalid,
    ConfigNotWritable,
    PreviewStale,
    BackupFailed,
    WriteFailed,
    RollbackFailed,
    OperationTimeout,
    OccupantNotFound,
    OccupantNotOwned,
    OccupantIdentityUnavailable,
    OccupantChanged,
    OccupantProtected,
    OccupantPermissionDenied,
    OccupantTerminationFailed,
    PortReleaseTimeout,
    ConfirmationExpired,
    ModelAuthFailed,
    ModelDiscoveryFailed,
    ModelResponseInvalid,
    ModelCatalogEmpty,
    ModelCatalogStale,
    ModelConfigInvalid,
    ModelNotAvailable,
    ManagedConfigDrift,
    ModelStateInvalid,
    AgentOperationBusy,
    CodexAuthUnsupported,
    AgentNotManaged,
    UsageAuthFailed,
    UsageUnavailable,
    UsageRequestFailed,
    UsageResponseInvalid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Request {
    pub id: String,
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Response {
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ProtocolError>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProtocolError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<ErrorDetails>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ErrorDetails {
    pub path: String,
    pub rule: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RouterStartParams {
    pub owner: RouterOwner,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RouterOwner {
    Desktop,
    Cli,
}

impl RouterOwner {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Cli => "cli",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RouterLogsParams {
    #[serde(default)]
    pub limit: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ManagerInfoResult {
    pub version: String,
    pub commit: String,
    pub build_date: String,
    pub target: String,
    pub deployment_id: String,
    pub management_protocol_version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticsResult {
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub router_state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager_failure: Option<ManagerFailure>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ManagerFailure {
    pub stage: String,
    pub code: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterStatusResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen_addr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_logs: Option<Vec<String>>,
}

/// Secret-free authentication lifecycle reported next to router health, so a
/// degraded upstream can be told apart from a missing or rejected login.
/// Only the lifecycle phase and the remote revocation flag cross the
/// management protocol; account, token and proof material never do.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterAuthStatus {
    pub status: String,
    #[serde(default)]
    pub remote_revocation_pending: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterHealthResult {
    pub status: String,
    pub checked_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<RouterAuthStatus>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterVersionResult {
    pub version: String,
    pub deployment_id: String,
    pub management_protocol_version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RouterLogsResult {
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ForceTerminateOccupantParams {
    pub confirmation_token: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentModelsParams {
    pub owner: RouterOwner,
    pub agents: Vec<String>,
    pub api_key: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub probe: bool,
}

/// Rust-only dsh route configuration. Never part of the shared `model_config`
/// v1 document: the frozen Go manager has no dsh target at all.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshModelParams {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub context_window: u64,
    pub max_tokens: u64,
    pub input: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshParams {
    pub profiles: Vec<String>,
    pub api_key_env: String,
    pub models: Vec<DshModelParams>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentConfigParams {
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub modes: std::collections::HashMap<String, String>,
    pub catalog_token: String,
    pub model_config: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_models: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dsh: Option<DshParams>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentWriteParams {
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub modes: std::collections::HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approve_rebuild: Vec<String>,
    pub catalog_token: String,
    pub model_config: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_models: Option<Vec<String>>,
    pub revision_token: String,
    pub approve_managed_overwrite: Option<bool>,
    pub approve_codex_auth_change: Option<bool>,
    pub api_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dsh: Option<DshParams>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCleanupParams {
    pub agent: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCleanupWriteParams {
    pub agent: String,
    pub revision_token: String,
    pub approve_managed_overwrite: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct APIKeyUsageParams {
    pub owner: RouterOwner,
    #[serde(default)]
    pub period: String,
    pub api_key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct APIKeyUsageSummary {
    pub requests: i64,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct APIKeyUsageQuota {
    pub used: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    pub unit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub resets_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct APIKeyUsageModel {
    pub model: String,
    pub requests: i64,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct APIKeyUsageProviderQuota {
    pub provider: String,
    pub period: String,
    pub used: f64,
    pub limit: f64,
    pub unit: String,
    pub resets_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct APIKeyUsageResult {
    pub period: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub as_of: String,
    pub summary: APIKeyUsageSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota: Option<APIKeyUsageQuota>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quotas: Vec<APIKeyUsageProviderQuota>,
    pub by_model: Vec<APIKeyUsageModel>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn freezes_protocol_v4_method_names_and_error_codes() {
        let methods = [
            (Method::ManagerInfo, "manager.info"),
            (Method::DiagnosticsCollect, "diagnostics.collect"),
            (Method::RouterStatus, "router.status"),
            (Method::RouterStart, "router.start"),
            (Method::RouterMigrateLegacy, "router.migrate_legacy"),
            (Method::RouterStop, "router.stop"),
            (Method::RouterHealth, "router.health"),
            (Method::RouterVersion, "router.version"),
            (Method::RouterLogs, "router.logs"),
            (Method::RouterInspectOccupant, "router.inspect_occupant"),
            (
                Method::RouterForceTerminateOccupant,
                "router.force_terminate_occupant",
            ),
            (Method::AgentDetect, "agent.detect"),
            (Method::AgentModels, "agent.models"),
            (Method::AgentRender, "agent.render"),
            (Method::AgentPreview, "agent.preview"),
            (Method::AgentWrite, "agent.write"),
            (Method::AgentCleanupPreview, "agent.cleanup.preview"),
            (Method::AgentCleanupWrite, "agent.cleanup.write"),
            (Method::ApiKeyUsage, "apikey.usage"),
        ];
        for (method, wire_name) in methods {
            assert_eq!(
                serde_json::to_string(&method).unwrap(),
                format!("\"{wire_name}\"")
            );
        }

        let request = Request {
            id: "request-1".into(),
            method: Method::RouterStart,
            params: Some(json!({"owner": "desktop"})),
        };
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"id":"request-1","method":"router.start","params":{"owner":"desktop"}}"#
        );

        let response = Response {
            id: Some("request-1".into()),
            result: None,
            error: Some(ProtocolError {
                code: ErrorCode::PortOccupied,
                message: "local port is occupied".into(),
                details: None,
            }),
        };
        assert_eq!(
            serde_json::to_string(&response).unwrap(),
            r#"{"id":"request-1","error":{"code":"PORT_OCCUPIED","message":"local port is occupied"}}"#
        );
    }

    #[test]
    fn rejects_unknown_or_sensitive_force_termination_fields() {
        for raw in [
            r#"{"confirmation_token":"token","pid":42}"#,
            r#"{"confirmation_token":"token","api_key":"secret"}"#,
        ] {
            assert!(serde_json::from_str::<ForceTerminateOccupantParams>(raw).is_err());
        }
        let parsed: ForceTerminateOccupantParams =
            serde_json::from_str(r#"{"confirmation_token":"token"}"#).unwrap();
        assert_eq!(parsed.confirmation_token, "token");
    }

    #[test]
    fn freezes_protocol_v4_deadlines_and_legacy_lineage() {
        assert_eq!(deadline(Method::ManagerInfo), Duration::from_secs(1));
        assert_eq!(deadline(Method::DiagnosticsCollect), Duration::from_secs(5));
        assert_eq!(deadline(Method::RouterStart), Duration::from_secs(20));
        assert_eq!(
            deadline(Method::RouterMigrateLegacy),
            Duration::from_secs(27)
        );
        assert_eq!(deadline(Method::RouterStop), Duration::from_secs(7));
        assert_eq!(deadline(Method::RouterHealth), Duration::from_secs(12));
        assert_eq!(deadline(Method::ApiKeyUsage), Duration::from_secs(60));
        assert!(is_legacy_lineage_version("1"));
        assert!(is_legacy_lineage_version("3"));
        assert!(!is_legacy_lineage_version(MANAGEMENT_PROTOCOL_VERSION));
        assert!(!is_legacy_lineage_version("2"));
    }

    #[test]
    fn protocol_error_serialization_does_not_add_sensitive_fields() {
        let error = ProtocolError {
            code: ErrorCode::InvalidParams,
            message: "invalid method parameters".into(),
            details: Some(ErrorDetails {
                path: "/owner".into(),
                rule: "required".into(),
            }),
        };
        let encoded = serde_json::to_string(&error).unwrap();
        assert!(!encoded.contains("api_key"));
        assert!(!encoded.contains("PEM"));
        assert!(!encoded.contains("request_body"));
    }

    #[test]
    fn dsh_is_an_additive_optional_field_on_agent_config_and_write() {
        let base_config = json!({
            "agents": ["claude"],
            "catalog_token": "token",
            "model_config": { "version": 1 },
        });
        // Absent field behaves exactly as before: no dsh, no error.
        let params: AgentConfigParams = serde_json::from_value(base_config.clone()).unwrap();
        assert!(params.dsh.is_none());
        assert_eq!(params.agents, vec!["claude".to_owned()]);

        let base_write = json!({
            "agents": ["dsh"],
            "catalog_token": "token",
            "model_config": { "version": 1 },
            "revision_token": "revision",
            "approve_managed_overwrite": false,
            "approve_codex_auth_change": false,
            "approve_rebuild": [],
            "api_key": "redacted-test-key",
        });
        let write: AgentWriteParams = serde_json::from_value(base_write.clone()).unwrap();
        assert!(write.dsh.is_none());

        // Present field round-trips on both sides.
        // Routes are derived by the manager from the catalog protocols, so the
        // request carries only profiles, the shared reference, and the models.
        let dsh = json!({
            "profiles": ["desktop"],
            "api_key_env": "CODEASIER_ROUTER_API_KEY",
            "models": [{
                "id": "model-a",
                "context_window": 1000,
                "max_tokens": 100,
                "input": ["text"],
            }],
        });
        let mut with_dsh = base_config.clone();
        with_dsh["dsh"] = dsh.clone();
        let params: AgentConfigParams = serde_json::from_value(with_dsh).unwrap();
        let encoded = serde_json::to_value(&params).unwrap();
        assert_eq!(encoded["dsh"], dsh);

        let mut write_with_dsh = base_write;
        write_with_dsh["dsh"] = dsh.clone();
        let write: AgentWriteParams = serde_json::from_value(write_with_dsh).unwrap();
        assert_eq!(serde_json::to_value(&write).unwrap()["dsh"], dsh);

        // Unknown fields stay rejected, and dsh stays bounded.
        let mut unknown = dsh.clone();
        unknown["surprise"] = json!(true);
        let mut payload = base_config;
        payload["dsh"] = unknown;
        assert!(serde_json::from_value::<AgentConfigParams>(payload).is_err());
    }

    #[test]
    fn selected_models_are_optional_and_round_trip() {
        let base =
            json!({"agents":["claude"],"catalog_token":"token","model_config":{"version":1}});
        let legacy: AgentConfigParams = serde_json::from_value(base.clone()).unwrap();
        assert!(legacy.selected_models.is_none());
        assert!(serde_json::to_value(legacy)
            .unwrap()
            .get("selected_models")
            .is_none());
        let mut value = base;
        value["selected_models"] = json!(["model-b", "model-a"]);
        let params: AgentConfigParams = serde_json::from_value(value).unwrap();
        assert_eq!(
            params.selected_models,
            Some(vec!["model-b".into(), "model-a".into()])
        );
    }
}

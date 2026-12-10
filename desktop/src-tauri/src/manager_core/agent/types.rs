use serde::{Deserialize, Serialize};

use super::modelconfig::Agent;
use crate::protocol::ErrorCode;

pub const MAX_CONFIG_SIZE: usize = 16 << 20;
pub const MAX_RENDER_SIZE: usize = 2 << 20;
pub const REDACTED_API_KEY: &str = "<redacted-api-key>";
pub const PROVIDER_DISPLAY_NAME: &str = "CodeasierRouter";
pub const LEGACY_PROVIDER_DISPLAY_NAME: &str = "mtls-router";
/// Managed provider id written into OpenCode and Codex configurations.
pub const PROVIDER_ID: &str = "cRouter";
/// Provider id written by earlier builds; migrated away on the next write.
pub const LEGACY_PROVIDER_ID: &str = "mtls-router";

/// One OpenCode provider route, mirroring model-config-lab's protocol table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProtocolRoute {
    pub key: &'static str,
    pub suffix: &'static str,
    pub npm: &'static str,
    pub base_path: &'static str,
}

pub const PROTOCOL_ROUTES: [ProtocolRoute; 4] = [
    ProtocolRoute {
        key: "openai-chat",
        suffix: "Chat",
        npm: "@ai-sdk/openai-compatible",
        base_path: "/v1",
    },
    ProtocolRoute {
        key: "openai-resp",
        suffix: "Resp",
        npm: "@ai-sdk/openai",
        base_path: "/v1",
    },
    ProtocolRoute {
        key: "anthropic-msg",
        suffix: "Msg",
        npm: "@ai-sdk/anthropic",
        base_path: "/v1",
    },
    ProtocolRoute {
        key: "google",
        suffix: "Gemini",
        npm: "@ai-sdk/google",
        base_path: "/v1beta",
    },
];

/// Provider ids written by the previous build, kept so an existing
/// configuration is still detected, migrated, and cleaned up.
const SUPERSEDED_PROVIDER_SUFFIXES: [&str; 4] = [
    "OpenAIChat",
    "OpenAIResponses",
    "AnthropicMessages",
    "Google",
];

/// Route for a catalog protocol id. Both naming families are accepted; an
/// unknown id falls back to the OpenAI chat route, which is what earlier
/// builds always wrote.
pub fn protocol_route(raw: &str) -> ProtocolRoute {
    match raw {
        "openai-chat" | "openai-completions" => PROTOCOL_ROUTES[0],
        "openai-resp" | "openai-responses" => PROTOCOL_ROUTES[1],
        "anthropic-msg" | "anthropic-messages" => PROTOCOL_ROUTES[2],
        "google" | "google-generative-ai" => PROTOCOL_ROUTES[3],
        _ => PROTOCOL_ROUTES[0],
    }
}

/// Provider id for a route. The id always names the protocol, so a block is
/// recognisable without reading its npm package.
pub fn provider_id_for(route: ProtocolRoute) -> String {
    format!("{PROVIDER_ID}{}", route.suffix)
}

/// Every provider id this manager may have written: the current ids, the ids
/// from the previous build, the bare id, and the legacy one.
pub fn managed_provider_ids() -> Vec<String> {
    let mut ids = vec![PROVIDER_ID.to_owned(), LEGACY_PROVIDER_ID.to_owned()];
    for route in PROTOCOL_ROUTES {
        ids.push(provider_id_for(route));
    }
    for suffix in SUPERSEDED_PROVIDER_SUFFIXES {
        ids.push(format!("{PROVIDER_ID}{suffix}"));
    }
    ids
}

pub fn is_managed_provider_id(id: &str) -> bool {
    managed_provider_ids().iter().any(|value| value == id)
}

/// Split a `<provider>/<model>` reference when the provider is one of ours.
pub fn managed_model_ref(reference: &str) -> Option<(&str, &str)> {
    let (provider, model) = reference.split_once('/')?;
    if model.is_empty() || !is_managed_provider_id(provider) {
        return None;
    }
    Some((provider, model))
}

/// True when a catalog protocol id can serve the Codex responses wire API.
pub fn supports_responses(raw: &str) -> bool {
    matches!(raw, "openai-resp" | "openai-responses" | "all")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Json,
    Jsonc,
    Toml,
    /// Rust-only: dsh profile patches and the credentials document are YAML.
    Yaml,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Jsonc => "jsonc",
            Self::Toml => "toml",
            Self::Yaml => "yaml",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryReason {
    SyntaxInvalid,
    UnsupportedStructure,
    Unreadable,
    Oversized,
    NonRegular,
    Linked,
    NotWritable,
    ParentUnavailable,
    TransactionRecoveryPending,
    WritesDisabled,
}

impl RecoveryReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SyntaxInvalid => "syntax_invalid",
            Self::UnsupportedStructure => "unsupported_structure",
            Self::Unreadable => "unreadable",
            Self::Oversized => "oversized",
            Self::NonRegular => "non_regular",
            Self::Linked => "linked",
            Self::NotWritable => "not_writable",
            Self::ParentUnavailable => "parent_unavailable",
            Self::TransactionRecoveryPending => "transaction_recovery_pending",
            Self::WritesDisabled => "writes_disabled",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupUnavailableReason {
    NotManaged,
    ModelStateInvalid,
    WritesDisabled,
}

impl CleanupUnavailableReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotManaged => "not_managed",
            Self::ModelStateInvalid => "model_state_invalid",
            Self::WritesDisabled => "writes_disabled",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct CleanupState {
    pub managed: bool,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<CleanupUnavailableReason>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecoveryFileState {
    pub role: String,
    pub path: String,
    pub format: Format,
    pub exists: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<RecoveryReason>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecoveryState {
    pub eligible: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<RecoveryReason>,
    pub files: Vec<RecoveryFileState>,
}

/// One discovered dsh profile, as reported by detection.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct DshProfileState {
    pub name: String,
    pub patch_path: String,
    pub exists: bool,
    pub writable: bool,
    pub configured: bool,
    pub invalid: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<RecoveryReason>,
}

/// Rust-only detection detail for the dsh target. `State` carries one config
/// path and one auth path; dsh manages one patch per profile plus a single
/// harness-level credentials document, so the per-file detail lives here.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct DshState {
    pub home: String,
    pub credentials_path: String,
    pub home_patch_path: String,
    /// The home patch defines `llm-pi-ai` configuration, so dsh itself refuses
    /// profile edits and this manager must not write them.
    pub home_patch_overrides: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<DshProfileState>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub agent: Agent,
    pub name: String,
    pub detected: bool,
    pub command: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auth_path: String,
    pub format: Format,
    pub exists: bool,
    pub writable: bool,
    pub configured: bool,
    pub invalid: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub migratable: bool,
    pub recovery: RecoveryState,
    pub cleanup: CleanupState,
    #[serde(skip)]
    pub path_overridden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dsh: Option<DshState>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationError {
    pub code: ErrorCode,
    pub message: String,
    pub path: Option<String>,
    pub rule: Option<String>,
}

impl OperationError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            path: None,
            rule: None,
        }
    }

    pub fn with_details(mut self, path: impl Into<String>, rule: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self.rule = Some(rule.into());
        self
    }
}

impl std::fmt::Display for OperationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for OperationError {}

pub fn is_managed_provider_display_name(name: &str) -> bool {
    name == PROVIDER_DISPLAY_NAME || name == LEGACY_PROVIDER_DISPLAY_NAME
}

pub fn append_reason(reasons: &mut Vec<RecoveryReason>, reason: RecoveryReason) {
    if !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

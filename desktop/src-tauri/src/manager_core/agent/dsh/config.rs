//! Rust-only dsh route configuration.
//!
//! Deliberately separate from the shared `model_config` v1 schema: dsh never
//! enters `modelconfig::Config`, `decode`, `validate`, or `canonical`.

use serde::{Deserialize, Serialize};

use super::constants::{
    is_catalog_provider_id, is_supported_modality, is_supported_protocol, valid_credential_ref,
    valid_model_id, valid_model_name, valid_profile_name, valid_route_key, MAX_MODELS,
    MAX_PROFILES, MAX_SELECTED_PROFILES, MAX_TOKENS,
};
use crate::manager_core::agent::modelconfig::ValidationError;

fn invalid(path: impl Into<String>, rule: impl Into<String>) -> ValidationError {
    ValidationError {
        path: path.into(),
        rule: rule.into(),
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshModel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub context_window: u64,
    pub max_tokens: u64,
    pub input: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshConfig {
    pub profiles: Vec<String>,
    pub route_key: String,
    pub api_key_env: String,
    pub api: String,
    pub models: Vec<DshModel>,
}

impl DshConfig {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.profiles.is_empty() {
            return Err(invalid("dsh.profiles", "at least one profile is required"));
        }
        if self.profiles.len() > MAX_PROFILES {
            return Err(invalid("dsh.profiles", "too many profiles"));
        }
        if self.profiles.len() > MAX_SELECTED_PROFILES {
            return Err(invalid(
                "dsh.profiles",
                "too many profiles for one managed route",
            ));
        }
        let mut seen_profiles = std::collections::BTreeSet::new();
        for profile in &self.profiles {
            if !valid_profile_name(profile) {
                return Err(invalid("dsh.profiles", "profile name is not usable"));
            }
            if !seen_profiles.insert(profile.as_str()) {
                return Err(invalid("dsh.profiles", "profile is listed twice"));
            }
        }
        if !valid_route_key(&self.route_key) {
            return Err(invalid("dsh.route_key", "route key is not usable"));
        }
        if is_catalog_provider_id(&self.route_key) {
            return Err(invalid(
                "dsh.route_key",
                "route key collides with an installed catalog provider",
            ));
        }
        if !valid_credential_ref(&self.api_key_env) {
            return Err(invalid(
                "dsh.api_key_env",
                "credential reference is not a POSIX identifier",
            ));
        }
        if !is_supported_protocol(&self.api) {
            return Err(invalid(
                "dsh.api",
                "protocol is not supported by the installed dsh build",
            ));
        }
        if self.models.is_empty() {
            return Err(invalid("dsh.models", "at least one model is required"));
        }
        if self.models.len() > MAX_MODELS {
            return Err(invalid("dsh.models", "too many models"));
        }
        let mut seen_models = std::collections::BTreeSet::new();
        for (index, model) in self.models.iter().enumerate() {
            let path = format!("dsh.models[{index}]");
            if !valid_model_id(&model.id) {
                return Err(invalid(path, "model id is not usable"));
            }
            if !seen_models.insert(model.id.as_str()) {
                return Err(invalid(path, "model id is listed twice"));
            }
            if let Some(name) = &model.name {
                if !valid_model_name(name) {
                    return Err(invalid(path, "model name is not usable"));
                }
            }
            if model.context_window == 0 || model.context_window > MAX_TOKENS {
                return Err(invalid(path, "contextWindow must be a positive integer"));
            }
            if model.max_tokens == 0 || model.max_tokens > MAX_TOKENS {
                return Err(invalid(path, "maxTokens must be a positive integer"));
            }
            if model.input.is_empty() {
                return Err(invalid(path, "input must name at least one modality"));
            }
            let mut seen_modalities = std::collections::BTreeSet::new();
            for modality in &model.input {
                if !is_supported_modality(modality) {
                    return Err(invalid(path, "input names an unsupported modality"));
                }
                if !seen_modalities.insert(modality.as_str()) {
                    return Err(invalid(path, "input lists a modality twice"));
                }
            }
        }
        Ok(())
    }

    /// Deterministic form used for revision and catalog token binding.
    pub fn normalized(&self) -> DshConfig {
        let mut normalized = self.clone();
        normalized.profiles.sort();
        normalized
            .models
            .sort_by(|left, right| left.id.cmp(&right.id));
        for model in &mut normalized.models {
            model.input.sort();
        }
        normalized
    }

    pub fn canonical(&self) -> String {
        serde_json::to_string(&self.normalized()).expect("dsh config serializes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> DshModel {
        DshModel {
            id: id.to_owned(),
            name: None,
            context_window: 200_000,
            max_tokens: 8_192,
            input: vec!["text".to_owned()],
        }
    }

    fn config() -> DshConfig {
        DshConfig {
            profiles: vec!["desktop".to_owned()],
            route_key: "codeasier-router".to_owned(),
            api_key_env: "CODEASIER_ROUTER_KEY".to_owned(),
            api: "openai-responses".to_owned(),
            models: vec![model("alias/model")],
        }
    }

    #[test]
    fn accepts_a_minimal_valid_config() {
        config().validate().expect("valid");
    }

    #[test]
    fn rejects_each_invalid_field() {
        let mut candidate = config();
        candidate.profiles.clear();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.profiles = vec!["../escape".to_owned()];
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.profiles = vec!["desktop".to_owned(), "desktop".to_owned()];
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.route_key = "anthropic".to_owned();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.route_key = "-bad".to_owned();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.api_key_env = "1BAD".to_owned();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.api = "google-generate-content".to_owned();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models.clear();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models = vec![model("a"), model("a")];
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].context_window = 0;
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].max_tokens = 0;
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].input = vec!["audio".to_owned()];
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].input.clear();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].input = vec!["text".to_owned(), "text".to_owned()];
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].id = " model".to_owned();
        assert!(candidate.validate().is_err());

        let mut candidate = config();
        candidate.models[0].name = Some(String::new());
        assert!(candidate.validate().is_err());
    }

    #[test]
    fn forbids_unknown_and_forbidden_fields() {
        let raw = r#"{
            "profiles":["desktop"],"route_key":"codeasier-router",
            "api_key_env":"KEY","api":"openai-responses",
            "models":[{"id":"m","context_window":1,"max_tokens":1,"input":["text"]}],
            "compat":{"supportsToolSearch":true}
        }"#;
        assert!(serde_json::from_str::<DshConfig>(raw).is_err());
        let raw = r#"{
            "profiles":["desktop"],"route_key":"codeasier-router",
            "api_key_env":"KEY","api":"openai-responses",
            "models":[{"id":"m","context_window":1,"max_tokens":1,"input":["text"],
                       "reasoningEfforts":false}]
        }"#;
        assert!(serde_json::from_str::<DshConfig>(raw).is_err());
    }

    #[test]
    fn canonical_is_order_independent_and_stable() {
        let mut left = config();
        left.profiles = vec!["dsh-tui".to_owned(), "desktop".to_owned()];
        left.models = vec![model("b"), model("a")];
        left.models[0].input = vec!["image".to_owned(), "text".to_owned()];
        let mut right = left.clone();
        right.profiles.reverse();
        right.models.reverse();
        right.models[1].input.reverse();
        assert_eq!(left.canonical(), right.canonical());
        assert_eq!(left.canonical(), left.canonical());
        let value: serde_json::Value = serde_json::from_str(&left.canonical()).expect("json");
        assert_eq!(value["profiles"], serde_json::json!(["desktop", "dsh-tui"]));
        assert_eq!(value["models"][0]["id"], "a");
        assert_eq!(value["models"][1]["id"], "b");
        assert_eq!(
            value["models"][1]["input"],
            serde_json::json!(["image", "text"])
        );
    }

    #[test]
    fn serialization_carries_only_allowed_fields() {
        let value = serde_json::to_value(config().normalized()).expect("value");
        let object = value.as_object().expect("object");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["api", "api_key_env", "models", "profiles", "route_key"]
        );
        let model = value["models"][0].as_object().expect("model");
        let mut model_keys: Vec<&str> = model.keys().map(String::as_str).collect();
        model_keys.sort_unstable();
        assert_eq!(model_keys, ["context_window", "id", "input", "max_tokens"]);
    }
}

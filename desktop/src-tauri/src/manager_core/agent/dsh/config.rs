//! Rust-only dsh route configuration.
//!
//! Deliberately separate from the shared `model_config` v1 schema: dsh never
//! enters `modelconfig::Config`, `decode`, `validate`, or `canonical`.
//!
//! A configuration is a set of managed routes. The client sends profiles, one
//! shared credential reference, and the models; the routes themselves are
//! derived here from the catalog's recommended protocol per model, so a
//! protocol can never disagree with the route it is written into.

use std::collections::{BTreeMap, BTreeSet};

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

/// One managed provider entry inside a profile patch.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshRoute {
    pub route_key: String,
    pub api: String,
    pub models: Vec<DshModel>,
}

/// What the client sends: profiles, the shared credential reference, and the
/// models. Routes are derived from the catalog protocols.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshRequest {
    pub profiles: Vec<String>,
    pub api_key_env: String,
    pub models: Vec<DshModel>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DshConfig {
    pub profiles: Vec<String>,
    pub api_key_env: String,
    pub routes: Vec<DshRoute>,
}

/// Managed route key and dsh protocol for a catalog protocol id. Both naming
/// families are accepted; an unknown id falls back to OpenAI chat.
pub fn route_for_protocol(protocol: &str) -> (&'static str, &'static str) {
    match protocol {
        "openai-resp" | "openai-responses" => ("cRouterResp", "openai-responses"),
        "anthropic-msg" | "anthropic-messages" => ("cRouterMsg", "anthropic-messages"),
        "google" | "google-generative-ai" => ("cRouterGemini", "google-generative-ai"),
        _ => ("cRouterChat", "openai-completions"),
    }
}

/// Route keys this manager writes.
pub const MANAGED_ROUTE_KEYS: [&str; 4] =
    ["cRouterChat", "cRouterResp", "cRouterMsg", "cRouterGemini"];

/// Route keys earlier builds wrote; migrated away on the next write.
pub const LEGACY_ROUTE_KEYS: [&str; 1] = ["codeasier-router"];

pub fn is_managed_route_key(value: &str) -> bool {
    MANAGED_ROUTE_KEYS.contains(&value)
}

fn validate_models(
    models: &[DshModel],
    seen: &mut BTreeSet<String>,
    path_prefix: &str,
) -> Result<(), ValidationError> {
    if models.is_empty() {
        return Err(invalid(
            format!("{path_prefix}.models"),
            "at least one model is required",
        ));
    }
    for (index, model) in models.iter().enumerate() {
        let path = format!("{path_prefix}.models[{index}]");
        if !valid_model_id(&model.id) {
            return Err(invalid(path, "model id is not usable"));
        }
        if !seen.insert(model.id.clone()) {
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
        let mut seen_modalities = BTreeSet::new();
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

impl DshConfig {
    /// Derive the managed routes from a client request and the catalog's
    /// recommended protocol per model.
    pub fn from_request(
        request: &DshRequest,
        protocols: &BTreeMap<String, String>,
    ) -> Result<DshConfig, ValidationError> {
        if request.models.is_empty() {
            return Err(invalid("dsh.models", "at least one model is required"));
        }
        if request.models.len() > MAX_MODELS {
            return Err(invalid("dsh.models", "too many models"));
        }
        let mut grouped: BTreeMap<&'static str, (String, Vec<DshModel>)> = BTreeMap::new();
        for model in &request.models {
            let protocol = protocols.get(&model.id).map(String::as_str).unwrap_or("");
            let (route_key, api) = route_for_protocol(protocol);
            let entry = grouped
                .entry(route_key)
                .or_insert_with(|| (api.to_owned(), Vec::new()));
            entry.1.push(model.clone());
        }
        let routes = grouped
            .into_iter()
            .map(|(route_key, (api, models))| DshRoute {
                route_key: route_key.to_owned(),
                api,
                models,
            })
            .collect();
        let config = DshConfig {
            profiles: request.profiles.clone(),
            api_key_env: request.api_key_env.clone(),
            routes,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn route_keys(&self) -> Vec<String> {
        self.routes
            .iter()
            .map(|route| route.route_key.clone())
            .collect()
    }

    /// Every model across every route.
    pub fn models(&self) -> Vec<&DshModel> {
        self.routes
            .iter()
            .flat_map(|route| route.models.iter())
            .collect()
    }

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
        let mut seen_profiles = BTreeSet::new();
        for profile in &self.profiles {
            if !valid_profile_name(profile) {
                return Err(invalid("dsh.profiles", "profile name is not usable"));
            }
            if !seen_profiles.insert(profile.as_str()) {
                return Err(invalid("dsh.profiles", "profile is listed twice"));
            }
        }
        if !valid_credential_ref(&self.api_key_env) {
            return Err(invalid(
                "dsh.api_key_env",
                "credential reference is not a POSIX identifier",
            ));
        }
        if self.routes.is_empty() {
            return Err(invalid("dsh.routes", "at least one route is required"));
        }
        let mut seen_routes = BTreeSet::new();
        let mut seen_models = BTreeSet::new();
        let mut total_models = 0usize;
        for route in &self.routes {
            if !valid_route_key(&route.route_key) {
                return Err(invalid("dsh.routes", "route key is not usable"));
            }
            if is_catalog_provider_id(&route.route_key) {
                return Err(invalid(
                    "dsh.routes",
                    "route key collides with an installed catalog provider",
                ));
            }
            if !seen_routes.insert(route.route_key.as_str()) {
                return Err(invalid("dsh.routes", "route key is listed twice"));
            }
            if !is_supported_protocol(&route.api) {
                return Err(invalid(
                    "dsh.routes",
                    "protocol is not supported by the installed dsh build",
                ));
            }
            total_models += route.models.len();
            if total_models > MAX_MODELS {
                return Err(invalid("dsh.models", "too many models"));
            }
            validate_models(&route.models, &mut seen_models, "dsh.routes")?;
        }
        Ok(())
    }

    /// Deterministic form used for revision and catalog token binding.
    pub fn normalized(&self) -> DshConfig {
        let mut normalized = self.clone();
        normalized.profiles.sort();
        normalized
            .routes
            .sort_by(|left, right| left.route_key.cmp(&right.route_key));
        for route in &mut normalized.routes {
            route.models.sort_by(|left, right| left.id.cmp(&right.id));
            for model in &mut route.models {
                model.input.sort();
            }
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

    fn request() -> DshRequest {
        DshRequest {
            profiles: vec!["desktop".to_owned()],
            api_key_env: "CODEASIER_ROUTER_KEY".to_owned(),
            models: vec![model("alias/model")],
        }
    }

    fn protocols(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(model, protocol)| ((*model).to_owned(), (*protocol).to_owned()))
            .collect()
    }

    #[test]
    fn derives_one_route_per_recommended_protocol() {
        let mut request = request();
        request.models = vec![model("a"), model("b"), model("c"), model("d")];
        let config = DshConfig::from_request(
            &request,
            &protocols(&[
                ("a", "openai-chat"),
                ("b", "openai-resp"),
                ("c", "anthropic-messages"),
                ("d", "google"),
            ]),
        )
        .expect("valid");
        assert_eq!(
            config.route_keys(),
            ["cRouterChat", "cRouterGemini", "cRouterMsg", "cRouterResp"]
        );
        let by_key = |key: &str| {
            config
                .routes
                .iter()
                .find(|route| route.route_key == key)
                .expect("route")
        };
        assert_eq!(by_key("cRouterChat").api, "openai-completions");
        assert_eq!(by_key("cRouterResp").api, "openai-responses");
        assert_eq!(by_key("cRouterMsg").api, "anthropic-messages");
        assert_eq!(by_key("cRouterGemini").api, "google-generative-ai");
        // One shared credential reference for every route.
        assert_eq!(config.api_key_env, "CODEASIER_ROUTER_KEY");
    }

    #[test]
    fn falls_back_to_the_openai_chat_route_without_protocols() {
        let config = DshConfig::from_request(&request(), &BTreeMap::new()).expect("valid");
        assert_eq!(config.route_keys(), ["cRouterChat"]);
        assert_eq!(config.routes[0].api, "openai-completions");
    }

    #[test]
    fn rejects_each_invalid_field() {
        let mut candidate = request();
        candidate.profiles.clear();
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.profiles = vec!["../escape".to_owned()];
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.profiles = vec!["desktop".to_owned(), "desktop".to_owned()];
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.api_key_env = "1BAD".to_owned();
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models.clear();
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models = vec![model("a"), model("a")];
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].context_window = 0;
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].max_tokens = 0;
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].input = vec!["audio".to_owned()];
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].input.clear();
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].input = vec!["text".to_owned(), "text".to_owned()];
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].id = " model".to_owned();
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());

        let mut candidate = request();
        candidate.models[0].name = Some(String::new());
        assert!(DshConfig::from_request(&candidate, &BTreeMap::new()).is_err());
    }

    #[test]
    fn rejects_a_model_listed_under_two_routes() {
        let config = DshConfig {
            profiles: vec!["desktop".to_owned()],
            api_key_env: "KEY".to_owned(),
            routes: vec![
                DshRoute {
                    route_key: "cRouterChat".to_owned(),
                    api: "openai-completions".to_owned(),
                    models: vec![model("m")],
                },
                DshRoute {
                    route_key: "cRouterResp".to_owned(),
                    api: "openai-responses".to_owned(),
                    models: vec![model("m")],
                },
            ],
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_a_route_key_that_collides_with_a_catalog_provider() {
        let config = DshConfig {
            profiles: vec!["desktop".to_owned()],
            api_key_env: "KEY".to_owned(),
            routes: vec![DshRoute {
                route_key: "anthropic".to_owned(),
                api: "anthropic-messages".to_owned(),
                models: vec![model("m")],
            }],
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn forbids_unknown_and_forbidden_fields() {
        let raw = r#"{
            "profiles":["desktop"],"api_key_env":"KEY",
            "models":[{"id":"m","context_window":1,"max_tokens":1,"input":["text"]}],
            "compat":{"supportsToolSearch":true}
        }"#;
        assert!(serde_json::from_str::<DshRequest>(raw).is_err());
        let raw = r#"{
            "profiles":["desktop"],"api_key_env":"KEY",
            "models":[{"id":"m","context_window":1,"max_tokens":1,"input":["text"],
                       "reasoningEfforts":false}]
        }"#;
        assert!(serde_json::from_str::<DshRequest>(raw).is_err());
    }

    #[test]
    fn canonical_is_order_independent_and_stable() {
        let mut request = request();
        request.profiles = vec!["dsh-tui".to_owned(), "desktop".to_owned()];
        request.models = vec![model("b"), model("a")];
        request.models[0].input = vec!["image".to_owned(), "text".to_owned()];
        let protocols = protocols(&[("a", "openai-chat"), ("b", "openai-chat")]);
        let left = DshConfig::from_request(&request, &protocols).expect("valid");
        let mut reversed = request.clone();
        reversed.profiles.reverse();
        reversed.models.reverse();
        reversed.models[1].input.reverse();
        let right = DshConfig::from_request(&reversed, &protocols).expect("valid");
        assert_eq!(left.canonical(), right.canonical());
        assert_eq!(left.canonical(), left.canonical());
        let value: serde_json::Value = serde_json::from_str(&left.canonical()).expect("json");
        assert_eq!(value["profiles"], serde_json::json!(["desktop", "dsh-tui"]));
        assert_eq!(value["routes"][0]["route_key"], "cRouterChat");
        assert_eq!(value["routes"][0]["models"][0]["id"], "a");
        assert_eq!(
            value["routes"][0]["models"][1]["input"],
            serde_json::json!(["image", "text"])
        );
    }

    #[test]
    fn serialization_carries_only_allowed_fields() {
        let config = DshConfig::from_request(&request(), &BTreeMap::new()).expect("valid");
        let value = serde_json::to_value(config.normalized()).expect("value");
        let object = value.as_object().expect("object");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["api_key_env", "profiles", "routes"]);
        let route = value["routes"][0].as_object().expect("route");
        let mut route_keys: Vec<&str> = route.keys().map(String::as_str).collect();
        route_keys.sort_unstable();
        assert_eq!(route_keys, ["api", "models", "route_key"]);
        let model = route["models"][0].as_object().expect("model");
        let mut model_keys: Vec<&str> = model.keys().map(String::as_str).collect();
        model_keys.sort_unstable();
        assert_eq!(model_keys, ["context_window", "id", "input", "max_tokens"]);
    }
}

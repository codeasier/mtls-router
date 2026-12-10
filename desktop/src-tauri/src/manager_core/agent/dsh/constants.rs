//! Constants frozen against the locally installed dsh `0.2.2-rc.5`.
//!
//! Rust-only divergence from the frozen Go manager: the Go side has no dsh
//! target at all.

pub const ENTRY_ID: &str = "llm-pi-ai";
pub const ENTRY_NAME: &str = "@deepseek-ai/dsh-llm-pi-ai";
pub const PROFILES_DIR: &str = "profiles";
pub const PROFILE_PATCH_FILE: &str = "cordis.patch.yml";
pub const HOME_PATCH_FILE: &str = "cordis.patch.yml";
pub const CREDENTIALS_FILE: &str = ".credentials.yaml";
pub const PROFILE_MANIFEST_FILE: &str = "package.json";

/// `supportedProtocols()` of the installed `@deepseek-ai/dsh-llm-pi-ai`.
pub const SUPPORTED_PROTOCOLS: [&str; 4] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
    "google-generative-ai",
];

/// `MODALITIES` of the installed `@deepseek-ai/dsh-llm-pi-ai`.
pub const MODALITIES: [&str; 2] = ["text", "image"];

/// Built-in pi-ai catalog provider ids. A route key must never collide with one
/// of these: dsh would then merge catalog defaults into the declared models.
pub const CATALOG_PROVIDER_IDS: [&str; 43] = [
    "amazon-bedrock",
    "ant-ling",
    "anthropic",
    "azure",
    "baseten",
    "cerebras",
    "cloudflare-ai-gateway",
    "cloudflare-workers-ai",
    "deepseek",
    "fireworks",
    "github-copilot",
    "google",
    "google-vertex",
    "groq",
    "huggingface",
    "kimi-coding",
    "meta",
    "minimax",
    "minimax-cn",
    "mistral",
    "moonshotai",
    "moonshotai-cn",
    "nvidia",
    "openai",
    "openai-codex",
    "opencode",
    "opencode-go",
    "openrouter",
    "qwen-token-plan",
    "qwen-token-plan-cn",
    "qwen-token-plan-individual",
    "qwen-token-plan-individual-cn",
    "radius",
    "together",
    "typesafe",
    "vercel-ai-gateway",
    "xai",
    "xiaomi",
    "xiaomi-token-plan-ams",
    "xiaomi-token-plan-cn",
    "xiaomi-token-plan-sgp",
    "zai",
    "zai-coding-cn",
];

pub const MAX_PROFILES: usize = 16;

/// Profiles that may be selected for one managed route.
///
/// Bounded by the revision-token file cap that stays frozen against the Go
/// manager: the three shared-v1 Agents contribute at most four files
/// (claude 1 + opencode 1 + codex 2) and dsh contributes one file per selected
/// profile plus one credentials document, so `4 + MAX_SELECTED_PROFILES + 1`
/// must not exceed the 16-file cap.
pub const MAX_SELECTED_PROFILES: usize = 11;

/// Files one managed dsh route contributes: one profile patch per selected
/// profile plus the harness-level credentials document.
pub const fn dsh_max_files() -> usize {
    MAX_SELECTED_PROFILES + 1
}
pub const MAX_PROFILE_NAME_BYTES: usize = 64;
pub const MAX_ROUTE_KEY_BYTES: usize = 64;
pub const MAX_REF_BYTES: usize = 64;
pub const MAX_MODEL_ID_BYTES: usize = 256;
pub const MAX_MODEL_NAME_BYTES: usize = 128;
pub const MAX_MODELS: usize = 1000;
pub const MAX_TOKENS: u64 = 1 << 40;

pub fn is_supported_protocol(value: &str) -> bool {
    SUPPORTED_PROTOCOLS.contains(&value)
}

pub fn is_supported_modality(value: &str) -> bool {
    MODALITIES.contains(&value)
}

pub fn is_catalog_provider_id(value: &str) -> bool {
    CATALOG_PROVIDER_IDS.contains(&value)
}

/// A route key must be usable as an unquoted YAML mapping key.
pub fn valid_route_key(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_ROUTE_KEY_BYTES {
        return false;
    }
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// `credentialRef` accepts POSIX shell identifiers only.
pub fn valid_credential_ref(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_REF_BYTES {
        return false;
    }
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A profile name must survive `resolveProfileDir` and stay a single path
/// segment.
pub fn valid_profile_name(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_PROFILE_NAME_BYTES {
        return false;
    }
    if value == "." || value == ".." || value == "node_modules" {
        return false;
    }
    value.chars().all(|ch| {
        !ch.is_control() && !matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    })
}

pub fn valid_model_id(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_MODEL_ID_BYTES {
        return false;
    }
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let last = chars.next_back().unwrap_or(first);
    if first.is_whitespace() || last.is_whitespace() {
        return false;
    }
    value.chars().all(|ch| !ch.is_control())
}

pub fn valid_model_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_MODEL_NAME_BYTES
        && value.chars().all(|ch| !ch.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_and_modality_tables_match_installed_build() {
        assert_eq!(SUPPORTED_PROTOCOLS.len(), 4);
        assert!(is_supported_protocol("google-generative-ai"));
        assert!(!is_supported_protocol("google-generate-content"));
        assert_eq!(MODALITIES, ["text", "image"]);
        assert!(!is_supported_modality("audio"));
    }

    #[test]
    fn catalog_ids_are_unique_and_exclude_route_key_candidates() {
        let mut sorted = CATALOG_PROVIDER_IDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), CATALOG_PROVIDER_IDS.len());
        for candidate in ["codeasier-router", "mtls-router", "local-router"] {
            assert!(!is_catalog_provider_id(candidate), "{candidate}");
        }
        assert!(is_catalog_provider_id("anthropic"));
    }

    #[test]
    fn route_keys_are_yaml_safe() {
        for value in ["router", "codeasier-router", "a.b_c-1"] {
            assert!(valid_route_key(value), "{value}");
        }
        for value in [
            "",
            "-leading",
            ".leading",
            "_leading",
            "has space",
            "has:colon",
            "has/slash",
            "has\nnewline",
            "ünicode",
        ] {
            assert!(!valid_route_key(value), "{value}");
        }
        assert!(!valid_route_key(&"a".repeat(MAX_ROUTE_KEY_BYTES + 1)));
    }

    #[test]
    fn credential_refs_follow_posix_identifier_grammar() {
        for value in ["KEY", "_KEY", "MTLS_ROUTER_KEY", "a1"] {
            assert!(valid_credential_ref(value), "{value}");
        }
        for value in ["", "1KEY", "KEY-1", "KEY.1", "KEY VALUE", "KEY\n"] {
            assert!(!valid_credential_ref(value), "{value}");
        }
    }

    #[test]
    fn profile_names_reject_traversal_and_separators() {
        for value in ["desktop", "dsh-tui", "headless"] {
            assert!(valid_profile_name(value), "{value}");
        }
        for value in [
            "",
            ".",
            "..",
            "node_modules",
            "a/b",
            "a\\b",
            "a:b",
            "a*b",
            "a?b",
            "a|b",
            "a\nb",
        ] {
            assert!(!valid_profile_name(value), "{value}");
        }
    }

    #[test]
    fn model_ids_and_names_are_bounded() {
        assert!(valid_model_id("alias/model"));
        assert!(!valid_model_id(""));
        assert!(!valid_model_id(" model"));
        assert!(!valid_model_id("model "));
        assert!(!valid_model_id("model\n"));
        assert!(!valid_model_id(&"m".repeat(MAX_MODEL_ID_BYTES + 1)));
        assert!(valid_model_name("Model"));
        assert!(!valid_model_name(""));
        assert!(!valid_model_name(&"n".repeat(MAX_MODEL_NAME_BYTES + 1)));
    }
}

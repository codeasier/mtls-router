use super::*;
use std::collections::HashMap;

use base64::Engine;

fn jcs_vectors_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../internal/manager/agent/modelconfig/testdata/jcs-vectors.json")
}

#[test]
fn jcs_vectors_match_go() {
    let data = std::fs::read(jcs_vectors_path()).expect("jcs vectors");
    let vectors: serde_json::Value = serde_json::from_slice(&data).expect("vectors json");
    for vector in vectors.as_array().expect("array") {
        let name = vector["name"].as_str().unwrap();
        let agents: Vec<Agent> = vector["agents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| Agent::parse(value.as_str().unwrap()).unwrap())
            .collect();
        let catalog: Vec<String> = vector["catalog"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_owned())
            .collect();
        let input = vector["input"].as_str().unwrap();
        let want = vector["canonical"].as_str().unwrap();
        let config = decode(input.as_bytes(), &agents, &catalog)
            .unwrap_or_else(|error| panic!("{name}: decode failed: {error}"));
        let got = String::from_utf8(canonical(&config).expect(name)).expect("utf8");
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn decode_rejects_invalid_documents() {
    let base = r#"{"version":1,"opencode":{"default_model":"m","models":{"m":{}}}}"#;
    let trailing = format!("{base} {{}}");
    let extra = format!(
        "{},\"codex\":{{\"model\":\"m\"}}}}",
        &base[..base.len() - 1]
    );
    let cases: &[(&[u8], &[Agent], &[String], &str)] = &[
        (b"{\"\xff\"}", &[Agent::OpenCode], &["m".into()], "utf8"),
        (
            br#"{"version":1,"version":1,"opencode":{"default_model":"m","models":{"m":{}}}}"#,
            &[Agent::OpenCode],
            &["m".into()],
            "duplicate_key",
        ),
        (
            trailing.as_bytes(),
            &[Agent::OpenCode],
            &["m".into()],
            "trailing_json",
        ),
        (
            br#"{"version":1,"opencode":{"default_model":"m","models":{"m":{"name":"\ud800"}}}}"#,
            &[Agent::OpenCode],
            &["m".into()],
            "unicode",
        ),
        (
            br#"{"version":1,"opencode":{"default_model":"m","models":{"m":{"bogus":true}}}}"#,
            &[Agent::OpenCode],
            &["m".into()],
            "unknown_field",
        ),
        (
            br#"{"version":1}"#,
            &[Agent::OpenCode],
            &["m".into()],
            "section_scope",
        ),
        (
            extra.as_bytes(),
            &[Agent::OpenCode],
            &["m".into()],
            "section_scope",
        ),
        (
            base.as_bytes(),
            &[Agent::OpenCode, Agent::OpenCode],
            &["m".into()],
            "unique_agents",
        ),
        (
            base.as_bytes(),
            &[Agent::OpenCode],
            &["other".into()],
            "catalog",
        ),
        (
            br#"{"version":1,"opencode":{"default_model":"x","models":{"m":{}}}}"#,
            &[Agent::OpenCode],
            &["m".into(), "x".into()],
            "selected_model",
        ),
        (
            br#"{"version":1,"codex":{"model":"m","context_window":9007199254740992}}"#,
            &[Agent::Codex],
            &["m".into()],
            "positive_integer",
        ),
    ];
    for (input, agents, catalog, rule) in cases {
        let error = decode(input, agents, catalog).expect_err("expected reject");
        assert_eq!(
            error.rule,
            *rule,
            "input {}",
            String::from_utf8_lossy(input)
        );
    }
}

#[test]
fn claude_budgets_and_opencode_variants_round_trip() {
    let input = br#"{"version":1,"claude":{"primary":{"model":"m"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true},"context_window":353400,"max_output_tokens":100000},"opencode":{"default_model":"m","models":{"m":{"variants":{"medium":{"reasoningEffort":"medium"},"custom":{"reasoningSummary":"auto"}}}}}}"#;
    let config = decode(input, &[Agent::Claude, Agent::OpenCode], &["m".into()]).unwrap();
    assert_eq!(config.claude.as_ref().unwrap().context_window, Some(353400));
    assert_eq!(
        config.claude.as_ref().unwrap().max_output_tokens,
        Some(100000)
    );
    let got = String::from_utf8(canonical(&config).unwrap()).unwrap();
    assert!(got.contains(r#""context_window":353400"#));
    assert!(got.contains(r#""max_output_tokens":100000"#));
    assert!(got.contains(
        r#""variants":{"custom":{"reasoningSummary":"auto"},"medium":{"reasoningEffort":"medium"}}"#
    ));
}

#[test]
fn decode_structural_skips_catalog_and_still_rejects_keys() {
    let input = br#"{"version":1,"claude":{"primary":{"model":"not-live","context":"1m"},"haiku":{"inherit_primary":true},"sonnet":{"model":"also-not-live"},"opus":{"inherit_primary":true}},"codex":{"model":"codex-not-live"}}"#;
    let config = decode_structural(input).unwrap();
    assert!(config.claude.is_some() && config.codex.is_some() && config.opencode.is_none());
    assert!(decode(input, &[Agent::Claude, Agent::Codex], &[]).is_err());
    let error = decode_structural(br#"{"version":1}"#).unwrap_err();
    assert_eq!(error.rule, "agents");
}

#[test]
fn protected_extension_fields_are_rejected() {
    let error = decode(
        br#"{"version":1,"opencode":{"default_model":"m","models":{"m":{"options":{"api-Key":"x"}}}}}"#,
        &[Agent::OpenCode],
        &["m".into()],
    )
    .unwrap_err();
    assert_eq!(error.rule, "protected_path");
}

#[test]
fn deep_merge_is_recursive_and_non_mutating() {
    let mut nested = HashMap::new();
    nested.insert("x".into(), JsonValue::Number(JsonNumber("1".into())));
    nested.insert(
        "y".into(),
        JsonValue::Array(vec![JsonValue::Number(JsonNumber("1".into()))]),
    );
    let mut base = HashMap::new();
    base.insert("a".into(), JsonValue::Object(nested));
    base.insert("b".into(), JsonValue::Bool(true));
    let mut overlay_nested = HashMap::new();
    overlay_nested.insert("z".into(), JsonValue::Number(JsonNumber("2".into())));
    overlay_nested.insert(
        "y".into(),
        JsonValue::Array(vec![JsonValue::Number(JsonNumber("3".into()))]),
    );
    let mut overlay = HashMap::new();
    overlay.insert("a".into(), JsonValue::Object(overlay_nested));
    overlay.insert("b".into(), JsonValue::String("new".into()));
    let got = deep_merge(&base, &overlay);
    let a = got["a"].as_object().unwrap();
    assert_eq!(a["x"].as_number().unwrap().as_str(), "1");
    assert_eq!(a["z"].as_number().unwrap().as_str(), "2");
    if let JsonValue::Object(inner) = &base["a"] {
        assert_eq!(inner["x"].as_number().unwrap().as_str(), "1");
    }
}

#[test]
fn catalog_tokens_bind_context_and_reject_tampering() {
    let signer = TokenSigner::new(&[7u8; 32], "generation-1234567890").unwrap();
    let token = signer
        .sign_catalog(CatalogClaims {
            version: 0,
            models: vec!["z".into(), "a".into(), "a".into()],
            protocols: Default::default(),
            model_metadata: [(
                "a".into(),
                CatalogModelMetadata::from_details(&crate::manager_core::ModelDetails {
                    protocols: Some(vec!["openai-chat".into(), "anthropic-messages".into()]),
                    capability_score: Some(0),
                    ..Default::default()
                }),
            )]
            .into_iter()
            .collect(),
            agents: vec![Agent::Codex, Agent::Claude],
            owner: "cli".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "deployment-a".into(),
            protocol_version: "4".into(),
            simplify: true,
            canonicalization: String::new(),
            key_generation: String::new(),
        })
        .unwrap();
    let verified = signer.verify_catalog(&token).unwrap();
    assert_eq!(verified.models, vec!["a", "z"]);
    assert_eq!(verified.agents, vec![Agent::Claude, Agent::Codex]);
    assert_eq!(verified.model_metadata["a"].capability_score, Some(0));
    assert!(verified.model_metadata["a"].supports_anthropic);
    assert!(verified.simplify);
    let parts: Vec<&str> = token.split('.').collect();
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(parts[0])
        .unwrap();
    let tampered = String::from_utf8(payload)
        .unwrap()
        .replace("deployment-a", "deployment-b");
    let forged = format!(
        "{}.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(tampered.as_bytes()),
        parts[1]
    );
    assert_eq!(
        signer.verify_catalog(&forged).unwrap_err(),
        TokenError::Invalid
    );
    let other = TokenSigner::new(&[0u8; 32], "generation-1234567890").unwrap();
    assert_eq!(
        other.verify_catalog(&token).unwrap_err(),
        TokenError::Invalid
    );
}

#[test]
fn catalog_token_omits_false_simplify() {
    let signer = TokenSigner::new(&[0x31u8; 32], "generation-legacy").unwrap();
    let token = signer
        .sign_catalog(CatalogClaims {
            version: 0,
            models: vec!["provider/model".into()],
            protocols: Default::default(),
            model_metadata: Default::default(),
            agents: vec![Agent::Claude],
            owner: "cli".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "deployment".into(),
            protocol_version: "4".into(),
            simplify: false,
            canonicalization: String::new(),
            key_generation: String::new(),
        })
        .unwrap();
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(token.split('.').next().unwrap())
        .unwrap();
    assert!(!String::from_utf8(payload).unwrap().contains("simplify"));
}

#[test]
fn protocol_commitments_are_bounded_and_detect_complete_protocol_changes() {
    let mut details = crate::manager_core::ModelDetails {
        protocols: Some(vec!["anthropic-messages".into(), "openai-chat".into()]),
        capability_score: Some(50),
        ..Default::default()
    };
    let original = CatalogModelMetadata::from_details(&details);
    details
        .protocols
        .as_mut()
        .unwrap()
        .push("future-protocol".into());
    let changed = CatalogModelMetadata::from_details(&details);
    assert!(original.supports_anthropic && changed.supports_anthropic);
    assert_ne!(original.protocols_hash, changed.protocols_hash);

    details.protocols = Some(
        (0..32)
            .map(|index| format!("{index:02}{}", "x".repeat(126)))
            .collect(),
    );
    let metadata = CatalogModelMetadata::from_details(&details);
    let models: Vec<String> = (0..1000)
        .map(|index| format!("model-{index:04}{}", "x".repeat(240)))
        .collect();
    let model_metadata = models
        .iter()
        .cloned()
        .map(|id| (id, metadata.clone()))
        .collect();
    let signer = TokenSigner::new(&[7u8; 32], "generation-1234567890").unwrap();
    let token = signer
        .sign_catalog(CatalogClaims {
            version: 0,
            models,
            model_metadata,
            protocols: Default::default(),
            agents: vec![Agent::Claude],
            owner: "desktop".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "test".into(),
            protocol_version: "4".into(),
            simplify: false,
            canonicalization: String::new(),
            key_generation: String::new(),
        })
        .unwrap();
    assert_eq!(
        signer.verify_catalog(&token).unwrap().model_metadata.len(),
        1000
    );
}

#[test]
fn dsh_stays_out_of_the_shared_v1_schema() {
    assert_eq!(Agent::all().len(), 4);
    assert_eq!(
        Agent::shared_v1(),
        [Agent::Claude, Agent::OpenCode, Agent::Codex]
    );
    assert_eq!(Agent::parse("dsh"), Some(Agent::Dsh));
    assert_eq!(Agent::Dsh.as_str(), "dsh");
    assert_eq!(Agent::Dsh.rank(), 3);

    // dsh is never a shared v1 section, however it is reached.
    assert!(decode(br#"{"version":1,"dsh":{}}"#, &[Agent::Dsh], &[]).is_err());
    assert!(decode_structural(br#"{"version":1,"dsh":{}}"#).is_err());
    let base = br#"{"version":1,"opencode":{"default_model":"m","models":{"m":{}}}}"#;
    assert!(decode(base, &[Agent::OpenCode, Agent::Dsh], &["m".to_owned()]).is_err());
    assert!(decode(base, &[Agent::OpenCode], &["m".to_owned()]).is_ok());
}

fn created_file(agent: Agent, role: &str, format: &str, path: &str) -> RevisionFile {
    RevisionFile {
        agent,
        role: role.to_owned(),
        format: format.to_owned(),
        source_path: path.to_owned(),
        target_path: path.to_owned(),
        operation: "create".to_owned(),
        backup_required: false,
        backup_source: String::new(),
        source_revision: RevisionState {
            exists: false,
            size: 0,
            mode: 0,
            digest: String::new(),
        },
        target_revision: RevisionState {
            exists: false,
            size: 0,
            mode: 0,
            digest: String::new(),
        },
        companion_exists: false,
    }
}

fn four_agent_claims(dsh_files: Vec<RevisionFile>) -> RevisionClaims {
    let mut files = vec![
        created_file(Agent::Claude, "config", "json", "/claude/settings.json"),
        created_file(Agent::OpenCode, "config", "json", "/opencode/opencode.json"),
        created_file(Agent::Codex, "config", "toml", "/codex/config.toml"),
        created_file(Agent::Codex, "auth", "json", "/codex/auth.json"),
    ];
    files.extend(dsh_files);
    RevisionClaims {
        version: 0,
        agent_plans: vec![
            RevisionAgent {
                agent: Agent::Claude,
                mode: "merge".into(),
            },
            RevisionAgent {
                agent: Agent::OpenCode,
                mode: "merge".into(),
            },
            RevisionAgent {
                agent: Agent::Codex,
                mode: "merge".into(),
            },
            RevisionAgent {
                agent: Agent::Dsh,
                mode: "merge".into(),
            },
        ],
        canonical_config: br#"{"version":1}"#.to_vec(),
        catalog_identity: "catalog-mac".into(),
        sidecar_revision: RevisionState {
            exists: true,
            size: 1,
            mode: 0o600,
            digest: "sidecar-mac".into(),
        },
        router_base_url: "http://127.0.0.1:19099".into(),
        deployment_id: "deployment".into(),
        protocol_version: "4".into(),
        canonicalization: String::new(),
        key_generation: String::new(),
        managed_drift: false,
        requires_codex_auth_approval: false,
        drifted_agents: Vec::new(),
        files,
    }
}

fn dsh_patch(profile: &str) -> RevisionFile {
    created_file(
        Agent::Dsh,
        "config",
        "yaml",
        &format!("/dsh/profiles/{profile}/cordis.patch.yml"),
    )
}

#[test]
fn revision_tokens_bind_four_agents_and_dsh_files() {
    let signer = TokenSigner::new(&[9u8; 32], "generation-r").unwrap();
    let claims = four_agent_claims(vec![
        dsh_patch("desktop"),
        dsh_patch("dsh-tui"),
        created_file(Agent::Dsh, "auth", "yaml", "/dsh/.credentials.yaml"),
    ]);
    let token = signer.sign_revision(claims).expect("four-agent token");
    let verified = signer.verify_revision(&token).expect("verified");
    assert_eq!(verified.agent_plans.len(), 4);
    assert_eq!(verified.files.len(), 7);

    // One credentials file per route: a second auth file is rejected.
    let duplicate_auth = four_agent_claims(vec![
        dsh_patch("desktop"),
        created_file(Agent::Dsh, "auth", "yaml", "/dsh/.credentials.yaml"),
        created_file(Agent::Dsh, "auth", "yaml", "/dsh/other.yaml"),
    ]);
    assert!(signer.sign_revision(duplicate_auth).is_err());

    // A managed dsh route must carry at least one profile patch.
    let no_config = four_agent_claims(vec![created_file(
        Agent::Dsh,
        "auth",
        "yaml",
        "/dsh/.credentials.yaml",
    )]);
    assert!(signer.sign_revision(no_config).is_err());

    // dsh documents are YAML only.
    let mut wrong_format = four_agent_claims(vec![
        dsh_patch("desktop"),
        created_file(Agent::Dsh, "auth", "yaml", "/dsh/.credentials.yaml"),
    ]);
    wrong_format.files[4].format = "json".into();
    assert!(signer.sign_revision(wrong_format).is_err());

    // The frozen 16-file cap still bounds a four-Agent plan.
    let mut too_many = four_agent_claims(vec![created_file(
        Agent::Dsh,
        "auth",
        "yaml",
        "/dsh/.credentials.yaml",
    )]);
    for index in 0..12 {
        too_many.files.push(dsh_patch(&format!("p{index}")));
    }
    assert!(signer.sign_revision(too_many).is_err());

    // Selecting more profiles than one route may manage is rejected earlier,
    // by the dsh config itself.
    assert!(
        crate::manager_core::agent::dsh::MAX_SELECTED_PROFILES + 1
            <= crate::manager_core::agent::dsh::dsh_max_files()
    );
    assert_eq!(crate::manager_core::agent::dsh::dsh_max_files(), 12);
}

#[test]
fn revision_tokens_bind_config_and_separate_mac_contexts() {
    let signer = TokenSigner::new(&[9u8; 32], "generation-r").unwrap();
    let token = signer
        .sign_revision(RevisionClaims {
            version: 0,
            agent_plans: vec![RevisionAgent {
                agent: Agent::OpenCode,
                mode: "rebuild".into(),
            }],
            canonical_config: br#"{"version":1}"#.to_vec(),
            catalog_identity: "catalog-mac".into(),
            sidecar_revision: RevisionState {
                exists: true,
                size: 1,
                mode: 0o600,
                digest: "sidecar-mac".into(),
            },
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "deployment".into(),
            protocol_version: "4".into(),
            canonicalization: String::new(),
            key_generation: String::new(),
            managed_drift: true,
            requires_codex_auth_approval: false,
            drifted_agents: vec![Agent::OpenCode],
            files: vec![RevisionFile {
                agent: Agent::OpenCode,
                role: "config".into(),
                format: "json".into(),
                source_path: "/config".into(),
                target_path: "/config".into(),
                operation: "replace".into(),
                backup_required: true,
                backup_source: "/config".into(),
                source_revision: RevisionState {
                    exists: true,
                    size: 2,
                    mode: 0o600,
                    digest: "revision-mac".into(),
                },
                target_revision: RevisionState {
                    exists: true,
                    size: 2,
                    mode: 0o600,
                    digest: "revision-mac".into(),
                },
                companion_exists: false,
            }],
        })
        .unwrap();
    let verified = signer.verify_revision(&token).unwrap();
    assert!(verified.managed_drift);
    assert_eq!(verified.canonical_config, br#"{"version":1}"#);
    let mac1 = signer
        .revision_mac("agent-file", "/config", b"secret")
        .unwrap();
    let mac2 = signer
        .revision_mac("backup-verification", "/config", b"secret")
        .unwrap();
    assert_ne!(mac1, mac2);
}

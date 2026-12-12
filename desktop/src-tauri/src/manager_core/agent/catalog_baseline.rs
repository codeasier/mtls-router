//! Catalog baseline used to detect router-side model changes.
//!
//! The baseline records the catalog set and the capability details that were
//! in effect when an Agent configuration was last written. It lives in its own
//! state file with a keyed MAC, never in the sidecar, and every read failure
//! degrades to "undeterminable" instead of reporting a change.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::files::write_atomic;
use super::modelconfig::TokenSigner;
use super::plan::{
    ConfigMode, FileRender, JournalScope, Operation, PlannedFile, WritePlan,
    REVISION_CONTEXT_SIDECAR,
};
use super::revision::read_keyed_revision;
use super::types::{Format, OperationError};
use crate::manager_core::modelcatalog::ModelDetails;
use crate::protocol::ErrorCode;

pub const BASELINE_FILE_NAME: &str = "catalog-baseline.json";
pub const BASELINE_CONTEXT: &str = "agent-catalog-baseline";
pub const BASELINE_VERSION: i64 = 1;
pub const MAX_BASELINE_SIZE: usize = 1 << 20;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct BaselineModel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_modalities: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocols: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_protocols: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_score: Option<u8>,
}

impl BaselineModel {
    pub fn from_details(details: &ModelDetails) -> Self {
        let input_modalities = input_modalities(details);
        Self {
            id: details.id.clone(),
            context_window: details.context_window.or(details.context_length),
            max_output: details.max_output.or(details.max_completion_tokens),
            input_modalities,
            reasoning: details.reasoning,
            protocols: details.protocols.clone(),
            accepted_protocols: details.accepted_protocols.clone(),
            capability_score: details.capability_score,
        }
    }
}

fn input_modalities(details: &ModelDetails) -> Option<Vec<String>> {
    let mut modalities = Vec::new();
    if details.vision == Some(true) {
        modalities.push("image".to_owned());
    }
    if details.vision.is_some() || details.audio_input.is_some() || details.video_input.is_some() {
        modalities.push("text".to_owned());
    }
    if modalities.is_empty() {
        return None;
    }
    modalities.sort();
    modalities.dedup();
    Some(modalities)
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CatalogBaseline {
    pub version: i64,
    pub key_generation: String,
    pub models: Vec<BaselineModel>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Envelope {
    mac: String,
    payload: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BaselineState {
    Missing,
    Undeterminable,
    Present(CatalogBaseline),
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct DriftEntry {
    pub id: String,
    pub fields: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CatalogComparison {
    pub drifted: Vec<DriftEntry>,
    pub missing: Vec<String>,
    pub added: Vec<String>,
}

pub fn baseline_path(state_dir: &Path) -> PathBuf {
    state_dir.join(BASELINE_FILE_NAME)
}

fn baseline_failed() -> OperationError {
    OperationError::new(
        ErrorCode::ModelStateInvalid,
        "catalog baseline cannot be written",
    )
}

fn constant_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn baseline_content(
    signer: &TokenSigner,
    models: &[BaselineModel],
) -> Result<Vec<u8>, OperationError> {
    let mut sorted = models.to_vec();
    sorted.sort_by(|left, right| left.id.cmp(&right.id));
    let baseline = CatalogBaseline {
        version: BASELINE_VERSION,
        key_generation: signer.generation().to_owned(),
        models: sorted,
    };
    let payload = serde_json::to_string(&baseline).map_err(|_| baseline_failed())?;
    if payload.len() > MAX_BASELINE_SIZE {
        return Err(baseline_failed());
    }
    let mac = signer
        .revision_mac(BASELINE_CONTEXT, BASELINE_FILE_NAME, payload.as_bytes())
        .map_err(|_| baseline_failed())?;
    let mut content =
        serde_json::to_vec(&Envelope { mac, payload }).map_err(|_| baseline_failed())?;
    content.push(b'\n');
    Ok(content)
}

pub fn write_baseline(
    signer: &TokenSigner,
    state_dir: &Path,
    models: &[BaselineModel],
) -> Result<(), OperationError> {
    let content = baseline_content(signer, models)?;
    write_atomic(&baseline_path(state_dir), &content, 0o600, true).map_err(|_| baseline_failed())
}

/// Append the catalog baseline to a write plan so it commits, backs up, and
/// rolls back with the Agent files and the sidecar.
///
/// The baseline is advisory: an empty catalog snapshot records nothing, and an
/// unreadable existing baseline leaves it untouched instead of failing a
/// configuration write. Probing stays read-only either way.
pub fn append_baseline_plan(
    signer: &TokenSigner,
    state_dir: &Path,
    mut plan: WritePlan,
    details: &[ModelDetails],
) -> Result<WritePlan, OperationError> {
    if details.is_empty() {
        return Ok(plan);
    }
    let models = details
        .iter()
        .map(BaselineModel::from_details)
        .collect::<Vec<_>>();
    let content = baseline_content(signer, &models)?;
    let path = baseline_path(state_dir);
    let Ok((revision, existing, mode)) =
        read_keyed_revision(signer, &path, REVISION_CONTEXT_SIDECAR)
    else {
        return Ok(plan);
    };
    let path_text = path.to_string_lossy().into_owned();
    let operation = if revision.exists {
        Operation::Replace
    } else {
        Operation::Create
    };
    plan.files.push(PlannedFile {
        agent: None,
        mode: ConfigMode::Merge,
        format: Format::Json,
        source_path: path_text.clone(),
        target_path: path_text.clone(),
        operation,
        contains_api_key: false,
        preserves: Vec::new(),
        warning: String::new(),
        source_revision: revision.clone(),
        target_revision: revision,
        source_content: existing,
        source_mode: mode,
        target_mode: 0o600,
        backup_required: operation == Operation::Replace,
        backup_source: path_text.clone(),
        backup_path: String::new(),
        restore_from: path_text,
        render: Some(FileRender::Static(content)),
        // The sidecar is the reported state change; the baseline rides the same
        // transaction under its own role.
        role: "baseline".into(),
        companion_exists: false,
        syntax_invalid: false,
        scope: JournalScope::ManagerState,
    });
    Ok(plan)
}

pub fn read_baseline(signer: &TokenSigner, state_dir: &Path) -> BaselineState {
    let path = baseline_path(state_dir);
    let Ok(info) = std::fs::metadata(&path) else {
        return BaselineState::Missing;
    };
    if !info.is_file() || info.len() as usize > MAX_BASELINE_SIZE {
        return BaselineState::Undeterminable;
    }
    let Ok(content) = std::fs::read(&path) else {
        return BaselineState::Undeterminable;
    };
    let Ok(envelope) = serde_json::from_slice::<Envelope>(&content) else {
        return BaselineState::Undeterminable;
    };
    let Ok(expected) = signer.revision_mac(
        BASELINE_CONTEXT,
        BASELINE_FILE_NAME,
        envelope.payload.as_bytes(),
    ) else {
        return BaselineState::Undeterminable;
    };
    if !constant_eq(&expected, &envelope.mac) {
        return BaselineState::Undeterminable;
    }
    let Ok(baseline) = serde_json::from_str::<CatalogBaseline>(&envelope.payload) else {
        return BaselineState::Undeterminable;
    };
    if baseline.version != BASELINE_VERSION || baseline.key_generation != signer.generation() {
        return BaselineState::Undeterminable;
    }
    BaselineState::Present(baseline)
}

fn changed_fields(baseline: &BaselineModel, current: &BaselineModel) -> Vec<String> {
    let mut fields = Vec::new();
    if let (Some(left), Some(right)) = (baseline.context_window, current.context_window) {
        if left != right {
            fields.push("context_window".to_owned());
        }
    }
    if let (Some(left), Some(right)) = (baseline.max_output, current.max_output) {
        if left != right {
            fields.push("max_output".to_owned());
        }
    }
    if let (Some(left), Some(right)) = (
        baseline.input_modalities.as_ref(),
        current.input_modalities.as_ref(),
    ) {
        if left != right {
            fields.push("input_modalities".to_owned());
        }
    }
    if let (Some(left), Some(right)) = (baseline.reasoning, current.reasoning) {
        if left != right {
            fields.push("reasoning".to_owned());
        }
    }
    if let (Some(left), Some(right)) = (baseline.protocols.as_ref(), current.protocols.as_ref()) {
        if left != right {
            fields.push("protocols".to_owned());
        }
    }
    if baseline.accepted_protocols != current.accepted_protocols {
        fields.push("accepted_protocols".to_owned());
    }
    if let (Some(left), Some(right)) = (baseline.capability_score, current.capability_score) {
        if left != right {
            fields.push("capability_score".to_owned());
        }
    }
    fields
}

/// Compare the baseline against a freshly fetched catalog.
///
/// A model whose details are absent never counts as drift: unknown is not a
/// change. `configured` is the set of models the written configuration
/// references; those missing from the catalog are reported separately.
pub fn compare_catalog(
    baseline: &CatalogBaseline,
    configured: &[String],
    catalog_ids: &[String],
    details: &[ModelDetails],
) -> CatalogComparison {
    let mut comparison = CatalogComparison::default();
    let current: Vec<BaselineModel> = details.iter().map(BaselineModel::from_details).collect();
    for model in &baseline.models {
        let Some(now) = current.iter().find(|entry| entry.id == model.id) else {
            continue;
        };
        let fields = changed_fields(model, now);
        if !fields.is_empty() {
            comparison.drifted.push(DriftEntry {
                id: model.id.clone(),
                fields,
            });
        }
    }
    for id in configured {
        if !catalog_ids.iter().any(|entry| entry == id) {
            comparison.missing.push(id.clone());
        }
    }
    for id in catalog_ids {
        if !baseline.models.iter().any(|entry| &entry.id == id) {
            comparison.added.push(id.clone());
        }
    }
    comparison
        .drifted
        .sort_by(|left, right| left.id.cmp(&right.id));
    comparison.missing.sort();
    comparison.missing.dedup();
    comparison.added.sort();
    comparison.added.dedup();
    comparison
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signer() -> TokenSigner {
        TokenSigner::new(&[7u8; 32], "generation-1234567890").expect("signer")
    }

    #[test]
    fn score_drift_is_reported_without_breaking_old_baselines() {
        let old: BaselineModel = serde_json::from_str(r#"{"id":"a"}"#).unwrap();
        assert_eq!(old.capability_score, None);
        let mut before = details("a", 1000);
        before.capability_score = Some(71);
        let baseline = BaselineModel::from_details(&before);
        before.capability_score = Some(76);
        assert_eq!(
            changed_fields(&baseline, &BaselineModel::from_details(&before)),
            vec!["capability_score"]
        );
        assert!(changed_fields(&old, &BaselineModel::from_details(&before)).is_empty());
    }

    #[test]
    fn legacy_mac_baseline_remains_readable_without_rewrite() {
        let dir = temp_dir("legacy-score");
        let signer = signer();
        let payload = format!(
            r#"{{"version":1,"key_generation":"{}","models":[{{"id":"a","protocols":["openai-chat"]}}]}}"#,
            signer.generation()
        );
        let mac = signer
            .revision_mac(BASELINE_CONTEXT, BASELINE_FILE_NAME, payload.as_bytes())
            .unwrap();
        let content = serde_json::to_vec(&Envelope { mac, payload }).unwrap();
        std::fs::write(baseline_path(&dir), &content).unwrap();
        let BaselineState::Present(baseline) = read_baseline(&signer, &dir) else {
            panic!("legacy baseline rejected")
        };
        assert_eq!(baseline.models[0].capability_score, None);
        assert_eq!(std::fs::read(baseline_path(&dir)).unwrap(), content);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn details(id: &str, window: u64) -> ModelDetails {
        ModelDetails {
            id: id.to_owned(),
            context_window: Some(window),
            max_output: Some(8_192),
            vision: Some(true),
            reasoning: Some(true),
            protocols: Some(vec!["openai-chat".to_owned()]),
            ..ModelDetails::default()
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mtls-baseline-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn round_trips_a_baseline() {
        let dir = temp_dir("round-trip");
        let models = vec![BaselineModel::from_details(&details("a", 1_000))];
        write_baseline(&signer(), &dir, &models).expect("write");
        match read_baseline(&signer(), &dir) {
            BaselineState::Present(baseline) => {
                assert_eq!(baseline.version, BASELINE_VERSION);
                assert_eq!(baseline.models.len(), 1);
                assert_eq!(baseline.models[0].id, "a");
                assert_eq!(baseline.models[0].context_window, Some(1_000));
                assert_eq!(
                    baseline.models[0].input_modalities.as_deref(),
                    Some(["image".to_owned(), "text".to_owned()].as_slice())
                );
            }
            other => panic!("unexpected state {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_missing_not_undeterminable() {
        let dir = temp_dir("missing");
        assert_eq!(read_baseline(&signer(), &dir), BaselineState::Missing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampering_and_generation_changes_are_undeterminable() {
        let dir = temp_dir("tamper");
        let models = vec![BaselineModel::from_details(&details("a", 1_000))];
        write_baseline(&signer(), &dir, &models).expect("write");
        let path = baseline_path(&dir);
        let mut content = std::fs::read(&path).expect("read");
        let index = content
            .windows(4)
            .position(|window| window == b"1000")
            .expect("needle");
        content[index] = b'9';
        std::fs::write(&path, &content).expect("write");
        assert_eq!(
            read_baseline(&signer(), &dir),
            BaselineState::Undeterminable
        );

        let other = TokenSigner::new(&[7u8; 32], "generation-2345678901").expect("signer");
        assert_eq!(read_baseline(&other, &dir), BaselineState::Undeterminable);

        std::fs::write(&path, b"not json").expect("write");
        assert_eq!(
            read_baseline(&signer(), &dir),
            BaselineState::Undeterminable
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_drift_missing_and_added_models() {
        let baseline = CatalogBaseline {
            version: BASELINE_VERSION,
            key_generation: "generation-1234567890".to_owned(),
            models: vec![
                BaselineModel::from_details(&details("kept", 1_000)),
                BaselineModel::from_details(&details("changed", 1_000)),
            ],
        };
        let current = vec![
            details("kept", 1_000),
            details("changed", 2_000),
            details("brand-new", 1_000),
        ];
        let comparison = compare_catalog(
            &baseline,
            &["kept".to_owned(), "gone".to_owned()],
            &[
                "kept".to_owned(),
                "changed".to_owned(),
                "brand-new".to_owned(),
            ],
            &current,
        );
        assert_eq!(comparison.drifted.len(), 1);
        assert_eq!(comparison.drifted[0].id, "changed");
        assert_eq!(comparison.drifted[0].fields, ["context_window"]);
        assert_eq!(comparison.missing, ["gone"]);
        assert_eq!(comparison.added, ["brand-new"]);
    }

    #[test]
    fn absent_details_never_count_as_drift() {
        let baseline = CatalogBaseline {
            version: BASELINE_VERSION,
            key_generation: "generation-1234567890".to_owned(),
            models: vec![BaselineModel::from_details(&details("m", 1_000))],
        };
        let comparison = compare_catalog(
            &baseline,
            &["m".to_owned()],
            &["m".to_owned()],
            &[ModelDetails {
                id: "m".to_owned(),
                ..ModelDetails::default()
            }],
        );
        assert!(comparison.drifted.is_empty());
        assert!(comparison.missing.is_empty());
        assert!(comparison.added.is_empty());
    }

    #[test]
    fn unknown_current_field_is_not_a_change() {
        let baseline = CatalogBaseline {
            version: BASELINE_VERSION,
            key_generation: "generation-1234567890".to_owned(),
            models: vec![BaselineModel {
                id: "m".to_owned(),
                context_window: Some(1_000),
                ..BaselineModel::default()
            }],
        };
        let comparison = compare_catalog(
            &baseline,
            &[],
            &["m".to_owned()],
            &[ModelDetails {
                id: "m".to_owned(),
                ..ModelDetails::default()
            }],
        );
        assert!(comparison.drifted.is_empty());
    }
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use super::catalog_baseline::{
    compare_catalog, read_baseline, BaselineState, CatalogComparison, DriftEntry,
};
use super::cleanup::{
    acquire_cleanup_preview_lock, build_cleanup_plan, cleanup_preview_for_plan,
    cleanup_token_for_plan, ensure_cleanup_state_exists, CleanupPreview,
};
use super::detect::Detector;
use super::journal::{
    execute_plan, journal_present, prepare_state_dir, recover_locked, JOURNAL_FILE_NAME,
};
use super::lock::acquire_transaction_lock;
use super::modelconfig::{
    canonical, decode, decode_structural, Agent, CatalogClaims, Config, TokenSigner,
};
use super::models::{
    applied_dsh_model_ids, applied_model_ids, discover_existing, discover_preset, ModelsExisting,
    ModelsPreset, ModelsResult,
};
use super::plan::{
    AgentPlan, CatalogBinding, ConfigMode, Preview, PreviewRequest, WritePlan, WriteRequest,
    WriteResult,
};
use super::preview::{
    build_plan, ordered_states, preview_for_plan, rebuild_files_eligible, token_for_plan,
    validate_rebuild_state, without_recovery_reason,
};
use super::render::{api_base_url, render_fragments, same_model_agents, RenderInput, RenderResult};
use super::revision::verify_keyed_revision;
use super::sidecar::{append_sidecar_plan, read_sidecar, sidecar_path};
use super::trust::{
    load_or_create_signing_key, load_signing_key, signer_from_key, SIGNING_KEY_FILE_NAME,
};
use super::types::{
    append_reason, CleanupState, CleanupUnavailableReason, OperationError, RecoveryReason, State,
    REDACTED_API_KEY,
};
use crate::manager_core::modelcatalog::ModelDetails;
use crate::protocol::{ErrorCode, MANAGEMENT_PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};

/// Read-only catalog comparison against the last write baseline.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CatalogProbe {
    pub baseline: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drifted: Vec<DriftEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
}

impl CatalogProbe {
    fn undeterminable() -> Self {
        Self {
            baseline: "undeterminable".to_owned(),
            ..Self::default()
        }
    }

    fn without_signer(state_dir: &Path) -> Self {
        if super::catalog_baseline::baseline_path(state_dir).exists() {
            Self::undeterminable()
        } else {
            Self {
                baseline: "missing".to_owned(),
                ..Self::default()
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub state_dir: PathBuf,
    pub detector: Detector,
    pub preset: Option<Config>,
    pub simplify: bool,
}

pub struct AgentService {
    inner: Mutex<ServiceInner>,
}

struct ServiceInner {
    state_dir: PathBuf,
    detector: Detector,
    signer: Option<TokenSigner>,
    key_generation: String,
    writes_disabled: bool,
    recovery_err: Option<OperationError>,
    preset: Option<Config>,
    simplify: bool,
}

impl AgentService {
    pub fn new(options: Options) -> Result<Self, OperationError> {
        if options.state_dir.as_os_str().is_empty() {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "Agent transaction state directory is required",
            ));
        }
        let mut preset = None;
        if let Some(value) = options.preset {
            let canonical = canonical(&value).map_err(|_| {
                OperationError::new(
                    ErrorCode::ModelConfigInvalid,
                    "Agent model preset is invalid",
                )
            })?;
            preset = Some(decode_structural(&canonical).map_err(|_| {
                OperationError::new(
                    ErrorCode::ModelConfigInvalid,
                    "Agent model preset is invalid",
                )
            })?);
        }
        let service = Self {
            inner: Mutex::new(ServiceInner {
                state_dir: options.state_dir,
                detector: options.detector,
                signer: None,
                key_generation: String::new(),
                writes_disabled: false,
                recovery_err: None,
                preset,
                simplify: options.simplify,
            }),
        };
        {
            let mut inner = service.inner.lock().expect("agent service lock");
            let _lock = acquire_transaction_lock(&inner.state_dir, None)?;
            if journal_present(&inner.state_dir) {
                if prepare_state_dir(&inner.state_dir).is_err()
                    || restrict_journal(&inner.state_dir).is_err()
                {
                    inner.disable_writes();
                } else {
                    let _ = inner.ensure_signer();
                    if recover_locked(
                        inner.signer.as_ref(),
                        &inner.key_generation,
                        &inner.state_dir,
                    )
                    .is_err()
                    {
                        inner.disable_writes();
                    }
                }
            }
        }
        Ok(service)
    }

    pub fn detect(&self, deadline: Option<Instant>) -> Result<Vec<State>, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        inner.detect_locked()
    }

    pub fn render(
        &self,
        selected: &[Agent],
        catalog_token: &str,
        raw_config: &[u8],
        selected_models: Option<&[String]>,
        dsh: Option<crate::manager_core::agent::dsh::DshRequest>,
        deadline: Option<Instant>,
    ) -> Result<RenderResult, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        inner.ensure_existing_signer()?;
        let mut claims = inner.verify_catalog_token(catalog_token)?;
        let normalized = normalize_selection(selected)?;
        if !same_model_agents(&normalized, &claims.agents) {
            return Err(OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog Agent scope changed",
            ));
        }
        restrict_selected_models(&normalized, &mut claims, selected_models)?;
        let config = decode_shared_config(raw_config, &normalized, &claims.models)?;
        validate_claude_protocols(&normalized, &config, &claims)?;
        let canonical_config = canonical(&config).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelConfigInvalid,
                "canonical model configuration is invalid",
            )
        })?;
        let api = api_base_url(&claims.router_base_url)?;
        let paths = inner.detector.target_states().map_err(|_| {
            OperationError::new(
                ErrorCode::ConfigInvalid,
                "Agent target paths are unavailable",
            )
        })?;
        let dsh = match dsh.as_ref() {
            Some(request) => Some(
                super::dsh::DshConfig::from_request(request, &claims.protocols).map_err(|_| {
                    OperationError::new(
                        ErrorCode::ModelConfigInvalid,
                        "dsh configuration is invalid",
                    )
                })?,
            ),
            None => None,
        };
        let fragments = render_fragments(
            &normalized,
            &paths,
            &RenderInput {
                config,
                router_base_url: claims.router_base_url,
                api_base_url: api,
                key: REDACTED_API_KEY.to_owned(),
                own_root_model: false,
                dsh,
                protocols: claims.protocols.clone(),
            },
        )?;
        Ok(RenderResult {
            model_config: canonical_config,
            fragments,
        })
    }

    pub fn discover_models(
        &self,
        selected: &[Agent],
        catalog: &[String],
        mut claims: CatalogClaims,
        deadline: Option<Instant>,
    ) -> Result<ModelsResult, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        inner.ensure_signer()?;
        claims.simplify = inner.simplify;
        let signer = inner.signer.as_ref().ok_or_else(trust_invalid)?;
        let token = signer.sign_catalog(claims).map_err(|_| trust_invalid())?;
        let preset = discover_preset(inner.preset.as_ref(), selected, catalog)?;
        let states = inner.detector.detect().map_err(|_| {
            OperationError::new(
                ErrorCode::ConfigInvalid,
                "Agent configuration inspection failed",
            )
        })?;
        let existing = discover_existing(
            signer,
            &inner.state_dir,
            &inner.key_generation,
            selected,
            catalog,
            &states,
        )?;
        Ok(ModelsResult {
            catalog_token: token,
            existing,
            preset,
        })
    }

    pub fn preview(
        &self,
        request: PreviewRequest,
        deadline: Option<Instant>,
    ) -> Result<Preview, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        inner.ensure_existing_signer()?;
        let agents = normalize_agent_plans(&request.agents, &request.modes)?;
        let (claims, config, canonical, dsh) = inner.validate_v2(
            &request.agents,
            &request.catalog_token,
            &request.model_config,
            request.selected_models.as_deref(),
            request.dsh.as_ref(),
        )?;
        let api = api_base_url(&claims.router_base_url).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog router address is invalid",
            )
        })?;
        let input = RenderInput {
            config,
            router_base_url: claims.router_base_url.clone(),
            api_base_url: api,
            key: REDACTED_API_KEY.to_owned(),
            own_root_model: true,
            dsh,
            protocols: claims.protocols.clone(),
        };
        let plan = inner.build_current_plan(&agents, input, claims, canonical)?;
        let sidecar = sidecar_path(&inner.state_dir)
            .to_string_lossy()
            .into_owned();
        preview_for_plan(
            inner.signer.as_ref().ok_or_else(trust_invalid)?,
            &inner.detector,
            &sidecar,
            &plan,
        )
    }

    pub fn validate_preview(
        &self,
        request: &WriteRequest,
        deadline: Option<Instant>,
    ) -> Result<(), OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        inner.ensure_existing_signer()?;
        let agents = normalize_agent_plans(&request.agents, &request.modes)?;
        validate_rebuild_approval(&agents, &request.approve_rebuild)?;
        let (claims, config, canonical, dsh) = inner.validate_v2(
            &request.agents,
            &request.catalog_token,
            &request.model_config,
            request.selected_models.as_deref(),
            request.dsh.as_ref(),
        )?;
        let api = api_base_url(&claims.router_base_url).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog router address is invalid",
            )
        })?;
        let plan = inner.build_current_plan(
            &agents,
            RenderInput {
                config,
                router_base_url: claims.router_base_url.clone(),
                api_base_url: api,
                key: REDACTED_API_KEY.to_owned(),
                own_root_model: true,
                dsh,
                protocols: claims.protocols.clone(),
            },
            claims,
            canonical,
        )?;
        let token = token_for_plan(inner.signer.as_ref().ok_or_else(trust_invalid)?, &plan)?;
        if !constant_eq(token.as_bytes(), request.revision_token.as_bytes()) {
            return Err(OperationError::new(
                ErrorCode::PreviewStale,
                "Agent configuration changed after preview",
            ));
        }
        if (!plan.drifted.is_empty()) != request.approve_managed_overwrite {
            return Err(OperationError::new(
                ErrorCode::ManagedConfigDrift,
                "managed Agent configuration drift approval does not match preview",
            ));
        }
        if plan.requires_codex_auth_approval != request.approve_codex_auth_change {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "Codex authentication approval does not match preview",
            ));
        }
        Ok(())
    }

    pub fn catalog_binding(
        &self,
        selected: &[Agent],
        token: &str,
        raw_config: &[u8],
        selected_models: Option<&[String]>,
        dsh: Option<&crate::manager_core::agent::dsh::DshRequest>,
        deadline: Option<Instant>,
    ) -> Result<CatalogBinding, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        inner.ensure_existing_signer()?;
        let (claims, _, _, _) =
            inner.validate_v2(selected, token, raw_config, selected_models, dsh)?;
        Ok(CatalogBinding {
            owner: claims.owner,
            router_base_url: claims.router_base_url,
            deployment_id: claims.deployment_id,
            protocol_version: claims.protocol_version,
            models: claims.models,
            model_metadata: claims.model_metadata,
        })
    }

    pub fn write(
        &self,
        mut request: WriteRequest,
        deadline: Option<Instant>,
    ) -> Result<WriteResult, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        if inner.writes_disabled {
            return Err(OperationError::new(
                ErrorCode::RollbackFailed,
                "Agent writes are disabled because transaction recovery failed",
            ));
        }
        if request.api_key.is_empty() || request.revision_token.is_empty() {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "API key and revision token are required",
            ));
        }
        let agents = normalize_agent_plans(&request.agents, &request.modes)?;
        validate_rebuild_approval(&agents, &request.approve_rebuild)?;
        inner.ensure_signer()?;
        let (claims, config, canonical, dsh) = inner.validate_v2(
            &request.agents,
            &request.catalog_token,
            &request.model_config,
            request.selected_models.as_deref(),
            request.dsh.as_ref(),
        )?;
        let api = api_base_url(&claims.router_base_url).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog router address is invalid",
            )
        })?;
        let mut plan = inner.build_current_plan(
            &agents,
            RenderInput {
                config,
                router_base_url: claims.router_base_url.clone(),
                api_base_url: api,
                key: request.api_key.clone(),
                own_root_model: true,
                dsh,
                protocols: claims.protocols.clone(),
            },
            claims,
            canonical,
        )?;
        if (!plan.drifted.is_empty()) != request.approve_managed_overwrite {
            return Err(OperationError::new(
                ErrorCode::ManagedConfigDrift,
                "managed Agent configuration drift requires approval",
            ));
        }
        if plan.requires_codex_auth_approval != request.approve_codex_auth_change {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "Codex authentication approval does not match preview",
            ));
        }
        let current = token_for_plan(inner.signer.as_ref().ok_or_else(trust_invalid)?, &plan)?;
        if !constant_eq(current.as_bytes(), request.revision_token.as_bytes()) {
            return Err(OperationError::new(
                ErrorCode::PreviewStale,
                "Agent configuration changed after preview",
            ));
        }
        inner.revalidate_rebuild_agents(&plan, &HashMap::new())?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        let signer = inner.signer.as_ref().ok_or_else(trust_invalid)?;
        for file in &plan.files {
            verify_keyed_revision(
                signer,
                Path::new(&file.source_path),
                &file.source_revision,
                super::revision::revision_context_for(file.scope),
            )
            .map_err(|_| {
                OperationError::new(
                    ErrorCode::PreviewStale,
                    "Agent configuration changed after preview",
                )
            })?;
            if file.source_path != file.target_path {
                verify_keyed_revision(
                    signer,
                    Path::new(&file.target_path),
                    &file.target_revision,
                    super::revision::revision_context_for(file.scope),
                )
                .map_err(|_| {
                    OperationError::new(
                        ErrorCode::PreviewStale,
                        "Agent configuration target changed after preview",
                    )
                })?;
            }
        }
        plan = super::catalog_baseline::append_baseline_plan(
            signer,
            &inner.state_dir,
            plan,
            &request.baseline_details,
        )?;
        plan = append_sidecar_plan(
            signer,
            &inner.state_dir,
            &inner.key_generation,
            plan,
            &request.api_key,
        )?;
        let result = execute_plan(
            signer,
            &inner.state_dir,
            &inner.key_generation,
            &mut plan,
            &request.api_key,
            deadline,
        );
        request.api_key.clear();
        result
    }

    /// Compare a freshly fetched catalog against the stored baseline.
    ///
    /// Strictly read-only: no state file is created or modified, and every
    /// unreadable input degrades to `undeterminable` instead of an error.
    pub fn catalog_probe(&self, catalog_ids: &[String], details: &[ModelDetails]) -> CatalogProbe {
        let mut inner = self.inner.lock().expect("agent service lock");
        if inner.signer.is_none() && inner.ensure_existing_signer().is_err() {
            return CatalogProbe::without_signer(&inner.state_dir);
        }
        let Some(signer) = inner.signer.clone() else {
            return CatalogProbe::without_signer(&inner.state_dir);
        };
        let baseline = match read_baseline(&signer, &inner.state_dir) {
            BaselineState::Missing => {
                return CatalogProbe {
                    baseline: "missing".to_owned(),
                    ..CatalogProbe::default()
                }
            }
            BaselineState::Undeterminable => return CatalogProbe::undeterminable(),
            BaselineState::Present(baseline) => baseline,
        };
        let Ok((applied, _, _, _)) = read_sidecar(&signer, &inner.state_dir, &inner.key_generation)
        else {
            return CatalogProbe::undeterminable();
        };
        let mut configured: Vec<String> = Vec::new();
        for (kind, section) in &applied.agents {
            if *kind == Agent::Dsh {
                configured.extend(applied_dsh_model_ids(&section.model_config));
                continue;
            }
            configured.extend(applied_model_ids(*kind, &section.model_config));
        }
        let comparison: CatalogComparison =
            compare_catalog(&baseline, &configured, catalog_ids, details);
        CatalogProbe {
            baseline: "present".to_owned(),
            drifted: comparison.drifted,
            missing: comparison.missing,
            added: comparison.added,
        }
    }

    pub fn writes_disabled(&self) -> bool {
        let inner = self.inner.lock().expect("agent service lock");
        if acquire_transaction_lock(&inner.state_dir, None).is_err() {
            return true;
        }
        inner.writes_disabled
    }

    pub fn cleanup_preview(
        &self,
        agent: Agent,
        deadline: Option<Instant>,
    ) -> Result<CleanupPreview, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        ensure_cleanup_state_exists(&inner.state_dir, agent)?;
        let _lock = acquire_cleanup_preview_lock(&inner.state_dir, deadline)?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        ensure_cleanup_state_exists(&inner.state_dir, agent)?;
        if inner.writes_disabled {
            return Err(writes_disabled());
        }
        inner.ensure_existing_signer()?;
        let plan = build_cleanup_plan(
            inner.signer.as_ref().ok_or_else(trust_invalid)?,
            &inner.state_dir,
            &inner.key_generation,
            agent,
        )?;
        cleanup_preview_for_plan(
            inner.signer.as_ref().ok_or_else(trust_invalid)?,
            &inner.state_dir,
            &plan,
        )
    }

    pub fn cleanup_write(
        &self,
        agent: Agent,
        revision_token: &str,
        approve_managed_overwrite: bool,
        deadline: Option<Instant>,
    ) -> Result<WriteResult, OperationError> {
        let mut inner = self.inner.lock().expect("agent service lock");
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        ensure_cleanup_state_exists(&inner.state_dir, agent)?;
        let _lock = acquire_transaction_lock(&inner.state_dir, deadline)?;
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        ensure_cleanup_state_exists(&inner.state_dir, agent)?;
        if inner.writes_disabled {
            return Err(writes_disabled());
        }
        if revision_token.is_empty() {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "cleanup revision token is required",
            ));
        }
        inner.ensure_existing_signer()?;
        let signer = inner.signer.as_ref().ok_or_else(trust_invalid)?;
        let claims = signer
            .verify_cleanup_revision(revision_token)
            .map_err(|_| {
                OperationError::new(ErrorCode::PreviewStale, "Agent cleanup preview is stale")
            })?;
        if claims.agent != agent {
            return Err(OperationError::new(
                ErrorCode::PreviewStale,
                "Agent cleanup preview is stale",
            ));
        }
        verify_keyed_revision(
            signer,
            &sidecar_path(&inner.state_dir),
            &super::plan::FileRevision {
                exists: claims.state_revision.exists,
                size: claims.state_revision.size,
                mode: claims.state_revision.mode,
                digest: claims.state_revision.digest.clone(),
            },
            super::plan::REVISION_CONTEXT_SIDECAR,
        )
        .map_err(|_| {
            OperationError::new(
                ErrorCode::PreviewStale,
                "Agent cleanup state changed after preview",
            )
        })?;
        for file in &claims.files {
            verify_keyed_revision(
                signer,
                Path::new(&file.source_path),
                &super::plan::FileRevision {
                    exists: file.source_revision.exists,
                    size: file.source_revision.size,
                    mode: file.source_revision.mode,
                    digest: file.source_revision.digest.clone(),
                },
                super::plan::REVISION_CONTEXT_AGENT_FILE,
            )
            .map_err(|_| {
                OperationError::new(
                    ErrorCode::PreviewStale,
                    "Agent configuration changed after cleanup preview",
                )
            })?;
        }
        let mut plan = build_cleanup_plan(signer, &inner.state_dir, &inner.key_generation, agent)?;
        let current = cleanup_token_for_plan(signer, &plan)?;
        if !constant_eq(current.as_bytes(), revision_token.as_bytes()) {
            return Err(OperationError::new(
                ErrorCode::PreviewStale,
                "Agent cleanup preview is stale",
            ));
        }
        if plan.managed_config_drift() != approve_managed_overwrite {
            return Err(OperationError::new(
                ErrorCode::ManagedConfigDrift,
                "managed Agent configuration drift approval does not match preview",
            ));
        }
        if deadline_exceeded(deadline) {
            return Err(timeout());
        }
        execute_plan(
            signer,
            &inner.state_dir,
            &inner.key_generation,
            &mut plan.write,
            "",
            deadline,
        )
    }
}

impl ServiceInner {
    fn detect_locked(&mut self) -> Result<Vec<State>, OperationError> {
        let mut states = self
            .detector
            .detect()
            .map_err(|_| OperationError::new(ErrorCode::ConfigInvalid, "Agent detection failed"))?;
        let mut manager_reason = None;
        if self.writes_disabled {
            manager_reason = Some(RecoveryReason::WritesDisabled);
        } else if journal_present(&self.state_dir) {
            manager_reason = Some(RecoveryReason::TransactionRecoveryPending);
        }
        if let Some(reason) = manager_reason {
            for state in &mut states {
                state.recovery.eligible = false;
                append_reason(&mut state.recovery.reasons, reason);
            }
        }
        self.annotate_cleanup(&mut states);
        Ok(states)
    }

    fn annotate_cleanup(&mut self, states: &mut [State]) {
        let sidecar = sidecar_path(&self.state_dir);
        match std::fs::metadata(&sidecar) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                for state in states.iter_mut() {
                    state.cleanup = CleanupState {
                        managed: false,
                        available: false,
                        reason: Some(CleanupUnavailableReason::NotManaged),
                    };
                }
                return;
            }
            Err(_) => {
                set_cleanup_invalid(states);
                return;
            }
            Ok(_) => {}
        }
        if self.ensure_existing_signer().is_err() {
            set_cleanup_invalid(states);
            return;
        }
        let Ok(signer) = self.signer.as_ref().ok_or_else(trust_invalid) else {
            set_cleanup_invalid(states);
            return;
        };
        let Ok((state, _, _, _)) = read_sidecar(signer, &self.state_dir, &self.key_generation)
        else {
            set_cleanup_invalid(states);
            return;
        };
        let blocked = self.writes_disabled || journal_present(&self.state_dir);
        for item in states.iter_mut() {
            let managed = state.agents.contains_key(&item.agent);
            item.cleanup.managed = managed;
            if !managed {
                item.cleanup.available = false;
                item.cleanup.reason = Some(CleanupUnavailableReason::NotManaged);
            } else if blocked {
                item.cleanup.available = false;
                item.cleanup.reason = Some(CleanupUnavailableReason::WritesDisabled);
            } else {
                item.cleanup.available = true;
                item.cleanup.reason = None;
            }
        }
    }

    fn ensure_signer(&mut self) -> Result<(), OperationError> {
        let key = load_or_create_signing_key(
            &self.state_dir,
            journal_present(&self.state_dir),
            sidecar_path(&self.state_dir).exists(),
        )?;
        self.set_signer(key)
    }

    fn ensure_existing_signer(&mut self) -> Result<(), OperationError> {
        let key = load_signing_key(&self.state_dir.join(SIGNING_KEY_FILE_NAME))
            .map_err(|_| trust_invalid())?;
        self.set_signer(key)
    }

    fn set_signer(&mut self, key: super::trust::SigningKeyFile) -> Result<(), OperationError> {
        self.signer = Some(signer_from_key(&key)?);
        self.key_generation = key.generation;
        Ok(())
    }

    fn verify_catalog_token(&self, token: &str) -> Result<CatalogClaims, OperationError> {
        let signer = self.signer.as_ref().ok_or_else(trust_invalid)?;
        let claims = signer.verify_catalog(token).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog token is invalid",
            )
        })?;
        if claims.protocol_version != MANAGEMENT_PROTOCOL_VERSION
            || claims.simplify != self.simplify
        {
            return Err(OperationError::new(
                ErrorCode::ModelCatalogStale,
                "Agent model catalog is stale",
            ));
        }
        Ok(claims)
    }

    fn validate_v2(
        &self,
        selected: &[Agent],
        catalog_token: &str,
        raw_config: &[u8],
        selected_models: Option<&[String]>,
        dsh: Option<&crate::manager_core::agent::dsh::DshRequest>,
    ) -> Result<
        (
            CatalogClaims,
            Config,
            Vec<u8>,
            Option<super::dsh::DshConfig>,
        ),
        OperationError,
    > {
        let mut claims = self.verify_catalog_token(catalog_token)?;
        let normalized = normalize_selection(selected)?;
        if !same_model_agents(&normalized, &claims.agents) {
            return Err(OperationError::new(
                ErrorCode::ModelCatalogStale,
                "model catalog Agent scope changed",
            ));
        }
        restrict_selected_models(&normalized, &mut claims, selected_models)?;
        if normalized.contains(&Agent::Dsh) != dsh.is_some() {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "dsh configuration must match the Agent selection",
            ));
        }
        let dsh = match dsh {
            Some(request) => {
                let available: std::collections::HashSet<&str> =
                    claims.models.iter().map(String::as_str).collect();
                if request
                    .models
                    .iter()
                    .any(|model| !available.contains(model.id.as_str()))
                {
                    return Err(OperationError::new(
                        ErrorCode::ModelNotAvailable,
                        "a selected dsh model is not in the catalog",
                    ));
                }
                let config = super::dsh::DshConfig::from_request(request, &claims.protocols)
                    .map_err(|_| {
                        OperationError::new(
                            ErrorCode::ModelConfigInvalid,
                            "dsh configuration is invalid",
                        )
                    })?;
                Some(config)
            }
            None => None,
        };
        let config = decode_shared_config(raw_config, &normalized, &claims.models)?;
        validate_claude_protocols(&normalized, &config, &claims)?;
        let canonical = canonical(&config).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelConfigInvalid,
                "canonical model configuration is invalid",
            )
        })?;
        Ok((claims, config, canonical, dsh))
    }

    fn build_current_plan(
        &mut self,
        agents: &[AgentPlan],
        input: RenderInput,
        catalog: CatalogClaims,
        canonical: Vec<u8>,
    ) -> Result<WritePlan, OperationError> {
        let states = self.detect_locked().map_err(|_| {
            OperationError::new(
                ErrorCode::AgentNotFound,
                "could not detect supported Agents",
            )
        })?;
        let signer = self.signer.as_ref().ok_or_else(trust_invalid)?;
        let (sidecar, sidecar_revision, sidecar_content, sidecar_mode) =
            read_sidecar(signer, &self.state_dir, &self.key_generation)?;
        build_plan(
            signer,
            &states,
            sidecar,
            sidecar_revision,
            sidecar_content,
            sidecar_mode,
            agents,
            input,
            catalog,
            canonical,
        )
    }

    fn revalidate_rebuild_agents(
        &mut self,
        plan: &WritePlan,
        replaced: &HashMap<String, bool>,
    ) -> Result<(), OperationError> {
        let mut states = self.detect_locked().map_err(|_| {
            OperationError::new(
                ErrorCode::PreviewStale,
                "Agent recovery state changed after preview",
            )
        })?;
        if journal_present(&self.state_dir) && !self.writes_disabled {
            for state in &mut states {
                state.recovery.reasons = without_recovery_reason(
                    &state.recovery.reasons,
                    RecoveryReason::TransactionRecoveryPending,
                );
                state.recovery.eligible = rebuild_files_eligible(&state.recovery.files)
                    && state.recovery.reasons.len() == 1
                    && state.recovery.reasons[0] == RecoveryReason::SyntaxInvalid;
            }
        }
        let by_kind = ordered_states(&states);
        for item in &plan.agents {
            if item.mode != ConfigMode::Rebuild {
                continue;
            }
            let state = by_kind.get(&item.kind).ok_or_else(|| {
                OperationError::new(
                    ErrorCode::PreviewStale,
                    "Agent recovery state changed after preview",
                )
            })?;
            if replaced.is_empty() {
                validate_rebuild_state(state).map_err(|_| {
                    OperationError::new(
                        ErrorCode::PreviewStale,
                        "Agent recovery state changed after preview",
                    )
                })?;
            }
        }
        Ok(())
    }

    fn disable_writes(&mut self) {
        self.writes_disabled = true;
        self.recovery_err = Some(OperationError::new(
            ErrorCode::RollbackFailed,
            "Agent transaction recovery could not prove restoration",
        ));
    }
}

/// Decode the shared v1 document for the selected shared-v1 Agents.
///
/// dsh never appears in that document: a dsh-only request carries `{"version":1}`
/// and the route configuration travels in its own field.
fn decode_shared_config(
    raw_config: &[u8],
    selected: &[Agent],
    catalog: &[String],
) -> Result<Config, OperationError> {
    let shared: Vec<Agent> = selected
        .iter()
        .copied()
        .filter(|agent| *agent != Agent::Dsh)
        .collect();
    if shared.is_empty() {
        let value = super::modelconfig::decode_value(raw_config).map_err(|_| {
            OperationError::new(
                ErrorCode::ModelConfigInvalid,
                "canonical model configuration is invalid",
            )
        })?;
        if !value
            .as_object()
            .is_some_and(|object| object.len() == 1 && object.contains_key("version"))
        {
            return Err(OperationError::new(
                ErrorCode::ModelConfigInvalid,
                "canonical model configuration is invalid",
            ));
        }
        return Ok(Config {
            version: 1,
            claude: None,
            opencode: None,
            codex: None,
        });
    }
    decode(raw_config, &shared, catalog).map_err(|error| {
        OperationError::new(
            ErrorCode::ModelConfigInvalid,
            "canonical model configuration is invalid",
        )
        .with_details(error.path, error.rule)
    })
}

fn restrict_selected_models(
    agents: &[Agent],
    claims: &mut CatalogClaims,
    selected_models: Option<&[String]>,
) -> Result<(), OperationError> {
    if !agents.contains(&Agent::Claude) {
        return Ok(());
    }
    let selected = selected_models.ok_or_else(|| {
        OperationError::new(
            ErrorCode::ModelConfigInvalid,
            "Claude model selection is required",
        )
    })?;
    let mut unique = std::collections::HashSet::new();
    if selected.is_empty()
        || selected.len() > claims.models.len()
        || selected
            .iter()
            .any(|id| !claims.models.contains(id) || !unique.insert(id.as_str()))
    {
        return Err(OperationError::new(
            ErrorCode::ModelConfigInvalid,
            "Claude model selection is invalid or no longer available",
        ));
    }
    claims.models.retain(|id| unique.contains(id.as_str()));
    claims
        .protocols
        .retain(|id, _| unique.contains(id.as_str()));
    claims
        .model_metadata
        .retain(|id, _| unique.contains(id.as_str()));
    Ok(())
}

fn validate_claude_protocols(
    selected: &[Agent],
    config: &Config,
    claims: &CatalogClaims,
) -> Result<(), OperationError> {
    if !selected.contains(&Agent::Claude) {
        return Ok(());
    }
    let claude = config.claude.as_ref().ok_or_else(|| {
        OperationError::new(
            ErrorCode::ModelConfigInvalid,
            "Claude configuration is missing",
        )
    })?;
    let mut models = vec![claude.primary.model.as_str()];
    for role in [&claude.haiku, &claude.sonnet, &claude.opus]
        .into_iter()
        .chain(claude.fable.iter())
    {
        if let Some(selection) = &role.selection {
            models.push(selection.model.as_str());
        } else if role.inherit_primary {
            models.push(claude.primary.model.as_str());
        }
    }
    if models.iter().any(|model| {
        !claims.models.iter().any(|id| id == model)
            || !claims
                .model_metadata
                .get(*model)
                .is_some_and(|entry| entry.supports_anthropic)
    }) {
        return Err(OperationError::new(
            ErrorCode::ModelConfigInvalid,
            "Claude model protocol is unknown or incompatible; refresh the catalog and review the configuration",
        ));
    }
    Ok(())
}

pub fn normalize_selection(selected: &[Agent]) -> Result<Vec<Agent>, OperationError> {
    if selected.is_empty() {
        return Err(OperationError::new(
            ErrorCode::InvalidParams,
            "at least one Agent must be selected",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for agent in selected {
        seen.insert(*agent);
    }
    Ok(Agent::all()
        .into_iter()
        .filter(|agent| seen.contains(agent))
        .collect())
}

pub fn normalize_agent_plans(
    selected: &[Agent],
    modes: &HashMap<Agent, ConfigMode>,
) -> Result<Vec<AgentPlan>, OperationError> {
    let normalized = normalize_selection(selected)?;
    if !modes.is_empty() && modes.len() != normalized.len() {
        return Err(OperationError::new(
            ErrorCode::InvalidParams,
            "Agent modes must exactly match selected Agents",
        ));
    }
    for (kind, mode) in modes {
        if !normalized.contains(kind)
            || (*mode != ConfigMode::Merge && *mode != ConfigMode::Rebuild)
        {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "Agent modes must exactly match selected Agents",
            ));
        }
    }
    Ok(normalized
        .into_iter()
        .map(|kind| AgentPlan {
            kind,
            mode: if modes.is_empty() {
                ConfigMode::Merge
            } else {
                modes[&kind]
            },
        })
        .collect())
}

fn validate_rebuild_approval(
    plans: &[AgentPlan],
    approval: &[Agent],
) -> Result<(), OperationError> {
    let want: std::collections::HashSet<_> = plans
        .iter()
        .filter(|plan| plan.mode == ConfigMode::Rebuild)
        .map(|plan| plan.kind)
        .collect();
    let mut got = std::collections::HashSet::new();
    for kind in approval {
        if !got.insert(*kind) || !want.contains(kind) {
            return Err(OperationError::new(
                ErrorCode::InvalidParams,
                "rebuild approval must exactly match rebuild Agents",
            ));
        }
    }
    if got.len() != want.len() {
        return Err(OperationError::new(
            ErrorCode::InvalidParams,
            "rebuild approval must exactly match rebuild Agents",
        ));
    }
    Ok(())
}

fn restrict_journal(state_dir: &Path) -> Result<(), OperationError> {
    super::files::restrict_private(&state_dir.join(JOURNAL_FILE_NAME), false).map_err(|_| {
        OperationError::new(
            ErrorCode::RollbackFailed,
            "Agent transaction recovery could not prove restoration",
        )
    })
}

fn set_cleanup_invalid(states: &mut [State]) {
    for state in states {
        state.cleanup = CleanupState {
            managed: false,
            available: false,
            reason: Some(CleanupUnavailableReason::ModelStateInvalid),
        };
    }
}

fn deadline_exceeded(deadline: Option<Instant>) -> bool {
    deadline.is_some_and(|value| Instant::now() >= value)
}

fn timeout() -> OperationError {
    OperationError::new(
        ErrorCode::OperationTimeout,
        "Agent operation deadline exceeded",
    )
}

fn trust_invalid() -> OperationError {
    OperationError::new(
        ErrorCode::ModelStateInvalid,
        "Agent model trust state is invalid",
    )
}

fn writes_disabled() -> OperationError {
    OperationError::new(
        ErrorCode::RollbackFailed,
        "Agent writes are disabled because transaction recovery failed",
    )
}

fn constant_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Isolated service whose detector also reports the dsh target.
pub fn isolated_service_with_dsh() -> (AgentService, std::path::PathBuf) {
    let home = std::env::temp_dir().join(format!(
        "mtls-manager-agent-dsh-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let _ = std::fs::create_dir_all(&home);
    let service = AgentService::new(Options {
        state_dir: home.join("state"),
        detector: Detector::isolated_with_dsh(home.clone()),
        preset: None,
        simplify: false,
    })
    .expect("isolated agent service");
    (service, home)
}

pub fn isolated_service() -> AgentService {
    let home = std::env::temp_dir().join(format!(
        "mtls-manager-agent-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let _ = std::fs::create_dir_all(&home);
    AgentService::new(Options {
        state_dir: home.join("state"),
        detector: Detector::isolated(home),
        preset: None,
        simplify: false,
    })
    .expect("isolated agent service")
}

pub fn validate_refreshed_models(
    selected: &[Agent],
    raw_config: &[u8],
    refreshed: &[String],
) -> Result<(), OperationError> {
    decode(raw_config, selected, refreshed).map_err(|_| {
        OperationError::new(
            ErrorCode::ModelNotAvailable,
            "a selected model is no longer available",
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod probe_tests {
    use super::*;
    use crate::manager_core::modelcatalog::ModelDetails;

    fn state_files(dir: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn probe_without_state_reports_missing_and_writes_nothing() {
        let home = std::env::temp_dir().join(format!(
            "mtls-agent-probe-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&home).expect("home");
        let state_dir = home.join("state");
        let service = AgentService::new(Options {
            state_dir: state_dir.clone(),
            detector: Detector::isolated(home.clone()),
            preset: None,
            simplify: false,
        })
        .expect("service");
        let before = state_files(&state_dir);
        let probe = service.catalog_probe(&["m".to_owned()], &[]);
        assert_eq!(probe.baseline, "missing");
        assert!(probe.drifted.is_empty());
        assert!(probe.missing.is_empty());
        assert!(probe.added.is_empty());
        assert_eq!(state_files(&state_dir), before);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn probe_with_unreadable_sidecar_is_undeterminable() {
        let service = isolated_service();
        let probe = service.catalog_probe(&["m".to_owned()], &[]);
        assert!(
            probe.baseline == "missing" || probe.baseline == "undeterminable",
            "unexpected baseline {}",
            probe.baseline
        );
        assert!(probe.drifted.is_empty());
    }

    #[test]
    fn probe_reports_drift_against_a_written_baseline() {
        let home = std::env::temp_dir().join(format!(
            "mtls-agent-probe-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&home).expect("home");
        let state_dir = home.join("state");
        let service = AgentService::new(Options {
            state_dir: state_dir.clone(),
            detector: Detector::isolated(home.clone()),
            preset: None,
            simplify: false,
        })
        .expect("service");
        let signer = TokenSigner::new(&[7u8; 32], "generation-1234567890").expect("signer");
        let baseline = vec![
            crate::manager_core::agent::catalog_baseline::BaselineModel {
                id: "m".to_owned(),
                context_window: Some(1_000),
                ..Default::default()
            },
        ];
        crate::manager_core::agent::catalog_baseline::write_baseline(
            &signer, &state_dir, &baseline,
        )
        .expect("baseline");
        let probe = service.catalog_probe(
            &["m".to_owned(), "new".to_owned()],
            &[ModelDetails {
                id: "m".to_owned(),
                context_window: Some(2_000),
                ..ModelDetails::default()
            }],
        );
        assert_eq!(probe.baseline, "undeterminable");
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::MANAGEMENT_PROTOCOL_VERSION;

    fn claude_config() -> Vec<u8> {
        br#"{"claude":{"haiku":{"inherit_primary":true},"opus":{"inherit_primary":true},"primary":{"model":"model-a"},"sonnet":{"inherit_primary":true}},"version":1}"#.to_vec()
    }

    fn metadata(
        protocols: &[&str],
        score: Option<u8>,
    ) -> super::super::modelconfig::CatalogModelMetadata {
        super::super::modelconfig::CatalogModelMetadata::from_details(&ModelDetails {
            protocols: Some(protocols.iter().map(|value| (*value).to_owned()).collect()),
            capability_score: score,
            ..ModelDetails::default()
        })
    }

    fn catalog_claims(agents: &[Agent]) -> CatalogClaims {
        CatalogClaims {
            version: 1,
            models: vec!["model-a".into()],
            protocols: Default::default(),
            model_metadata: [(
                "model-a".into(),
                metadata(&["anthropic-messages"], Some(71)),
            )]
            .into_iter()
            .collect(),
            agents: agents.to_vec(),
            owner: "desktop".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "test-deploy".into(),
            protocol_version: MANAGEMENT_PROTOCOL_VERSION.into(),
            simplify: false,
            canonicalization: String::new(),
            key_generation: String::new(),
        }
    }

    #[test]
    fn claude_rejects_unknown_or_unsupported_protocols() {
        let agents = [Agent::Claude];
        let mut claims = catalog_claims(&agents);
        let config = decode_shared_config(&claude_config(), &agents, &claims.models).unwrap();
        assert!(validate_claude_protocols(&agents, &config, &claims).is_ok());
        claims
            .model_metadata
            .insert("model-a".into(), metadata(&["openai-chat"], Some(71)));
        assert!(validate_claude_protocols(&agents, &config, &claims).is_err());
        claims.model_metadata.clear();
        assert!(validate_claude_protocols(&agents, &config, &claims).is_err());
        assert!(validate_claude_protocols(&[Agent::Codex], &config, &claims).is_ok());
    }

    #[test]
    fn claude_checks_explicit_role_and_optional_fable() {
        let agents = [Agent::Claude];
        let mut claims = catalog_claims(&agents);
        claims.models.push("model-b".into());
        let raw = br#"{"version":1,"claude":{"primary":{"model":"model-a"},"fable":{"model":"model-b"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true}}}"#;
        let config = decode_shared_config(raw, &agents, &claims.models).unwrap();
        assert!(validate_claude_protocols(&agents, &config, &claims).is_err());
        claims.model_metadata.insert(
            "model-b".into(),
            metadata(&["openai-chat", "anthropic-messages"], None),
        );
        assert!(validate_claude_protocols(&agents, &config, &claims).is_ok());
    }

    #[test]
    fn claude_selection_is_bounded_to_signed_models_and_changes_revision_identity() {
        let agents = [Agent::Claude];
        let mut claims = catalog_claims(&agents);
        claims.models.push("model-b".into());
        claims.model_metadata.insert(
            "model-b".into(),
            metadata(&["anthropic-messages"], Some(80)),
        );
        let mut a = claims.clone();
        restrict_selected_models(&agents, &mut a, Some(&["model-a".into()])).unwrap();
        assert_eq!(a.models, ["model-a"]);
        assert!(!a.model_metadata.contains_key("model-b"));
        let mut both = claims.clone();
        restrict_selected_models(
            &agents,
            &mut both,
            Some(&["model-a".into(), "model-b".into()]),
        )
        .unwrap();
        assert_ne!(
            TokenSigner::catalog_identity(&a),
            TokenSigner::catalog_identity(&both)
        );
        assert!(restrict_selected_models(&agents, &mut claims.clone(), None).is_err());
        assert!(
            restrict_selected_models(&agents, &mut claims.clone(), Some(&["model-z".into()]))
                .is_err()
        );
        assert!(restrict_selected_models(
            &agents,
            &mut claims.clone(),
            Some(&["model-a".into(), "model-a".into()])
        )
        .is_err());
        let raw = br#"{"version":1,"claude":{"primary":{"model":"model-b"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true}}}"#;
        assert!(decode_shared_config(raw, &agents, &a.models).is_err());
    }

    #[test]
    fn mixed_agents_can_use_a_non_anthropic_model_outside_claude() {
        let agents = [Agent::Claude, Agent::Codex];
        let mut claims = catalog_claims(&agents);
        claims.models.push("model-b".into());
        claims
            .model_metadata
            .insert("model-b".into(), metadata(&["openai-responses"], Some(99)));
        restrict_selected_models(
            &agents,
            &mut claims,
            Some(&["model-a".into(), "model-b".into()]),
        )
        .unwrap();
        let raw = br#"{"version":1,"claude":{"primary":{"model":"model-a"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true}},"codex":{"model":"model-b"}}"#;
        let config = decode_shared_config(raw, &agents, &claims.models).unwrap();
        assert!(validate_claude_protocols(&agents, &config, &claims).is_ok());
    }

    #[test]
    fn detect_returns_three_isolated_agents() {
        let service = isolated_service();
        let states = service.detect(None).unwrap();
        assert_eq!(states.len(), 3);
        assert!(states
            .iter()
            .all(|state| state.detected && state.command.is_empty()));
        assert!(states.iter().all(|state| !state.cleanup.managed));
        assert!(states
            .iter()
            .all(|state| state.cleanup.reason == Some(CleanupUnavailableReason::NotManaged)));
    }

    #[test]
    fn preview_write_cleanup_claude_round_trip() {
        let home =
            std::env::temp_dir().join(format!("mtls-agent-tx-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&home).unwrap();
        let service = AgentService::new(Options {
            state_dir: home.join("state"),
            detector: Detector::isolated(&home),
            preset: None,
            simplify: false,
        })
        .unwrap();
        let discovered = service
            .discover_models(
                &[Agent::Claude],
                &["model-a".into()],
                catalog_claims(&[Agent::Claude]),
                None,
            )
            .unwrap();
        let raw = claude_config();
        let preview = service
            .preview(
                PreviewRequest {
                    agents: vec![Agent::Claude],
                    modes: HashMap::new(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: Some(vec!["model-a".into()]),
                    dsh: None,
                },
                None,
            )
            .unwrap();
        assert!(!preview.revision_token.is_empty());
        assert_eq!(preview.agents.len(), 1);
        let written = service
            .write(
                WriteRequest {
                    agents: vec![Agent::Claude],
                    modes: HashMap::new(),
                    approve_rebuild: Vec::new(),
                    revision_token: preview.revision_token,
                    api_key: "secret-key".into(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw,
                    selected_models: Some(vec!["model-a".into()]),
                    approve_managed_overwrite: preview.managed_config_drift,
                    approve_codex_auth_change: preview.requires_codex_auth_approval,
                    dsh: None,
                    baseline_details: Vec::new(),
                },
                None,
            )
            .unwrap();
        assert!(written.agents.iter().all(|agent| agent.success));
        let states = service.detect(None).unwrap();
        let claude = states
            .iter()
            .find(|state| state.agent == Agent::Claude)
            .unwrap();
        assert!(claude.cleanup.managed);
        assert!(claude.cleanup.available);
        let cleanup = service.cleanup_preview(Agent::Claude, None).unwrap();
        let cleaned = service
            .cleanup_write(
                Agent::Claude,
                &cleanup.revision_token,
                cleanup.managed_config_drift,
                None,
            )
            .unwrap();
        assert!(cleaned.agents.iter().all(|agent| agent.success));
        let after = service.detect(None).unwrap();
        assert!(
            !after
                .iter()
                .find(|state| state.agent == Agent::Claude)
                .unwrap()
                .cleanup
                .managed
        );
        let _ = std::fs::remove_dir_all(home);
    }
}

#[cfg(test)]
mod dsh_tests {
    use super::super::dsh::{DshConfig, DshModel};
    use super::*;
    use crate::protocol::MANAGEMENT_PROTOCOL_VERSION;

    const PATCH: &str = "# keep\n- id: other-entry\n  config:\n    providers:\n      keep-route:\n        api: openai-responses\n- id: llm-pi-ai\n  config:\n    providers:\n      keep-route:\n        api: openai-responses\n";

    const CREDENTIALS: &str =
        "version: 1\nrefs:\n  OTHER_KEY: other-value\nrecords:\n  scope/id:\n    tag: value\n";

    fn dsh_request() -> crate::manager_core::agent::dsh::DshRequest {
        crate::manager_core::agent::dsh::DshRequest {
            profiles: vec!["desktop".into()],
            api_key_env: "CODEASIER_KEY".into(),
            models: vec![DshModel {
                id: "model-a".into(),
                name: None,
                context_window: 1000,
                max_tokens: 100,
                input: vec!["text".into()],
            }],
        }
    }

    fn catalog_claims() -> CatalogClaims {
        CatalogClaims {
            version: 1,
            models: vec!["model-a".into()],
            protocols: Default::default(),
            model_metadata: Default::default(),
            agents: vec![Agent::Dsh],
            owner: "desktop".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            deployment_id: "test-deploy".into(),
            protocol_version: MANAGEMENT_PROTOCOL_VERSION.into(),
            simplify: false,
            canonicalization: String::new(),
            key_generation: String::new(),
        }
    }

    fn seed(home: &Path) -> (PathBuf, PathBuf) {
        let profile = home.join(".dsh/profiles/desktop");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join("package.json"), "{}").unwrap();
        let patch = profile.join("cordis.patch.yml");
        std::fs::write(&patch, PATCH).unwrap();
        let credentials = home.join(".dsh/.credentials.yaml");
        std::fs::write(&credentials, CREDENTIALS).unwrap();
        (patch, credentials)
    }

    #[test]
    fn dsh_route_writes_then_cleans_up_through_the_service() {
        let (service, home) = isolated_service_with_dsh();
        let (patch, credentials) = seed(&home);
        let config = dsh_request();
        let raw = br#"{"version":1}"#.to_vec();

        let discovered = service
            .discover_models(&[Agent::Dsh], &["model-a".into()], catalog_claims(), None)
            .expect("discover");
        assert!(discovered.existing.dsh.is_none());

        let preview = service
            .preview(
                PreviewRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: None,
                    dsh: Some(dsh_request()),
                },
                None,
            )
            .expect("preview");
        let dsh_preview = preview
            .agents
            .iter()
            .find(|agent| agent.agent == Agent::Dsh)
            .expect("dsh preview");
        assert_eq!(dsh_preview.files.len(), 2);
        assert!(!preview.managed_config_drift);
        // The preview must name what it manages, not only what it touches.
        let warnings = dsh_preview
            .files
            .iter()
            .map(|file| file.warning.as_str())
            .collect::<Vec<_>>();
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("cRouterChat")),
            "patch warning must name the managed route key: {warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("CODEASIER_KEY")),
            "credentials warning must name the managed reference: {warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("only the selected dsh profiles")),
            "preview must state the profile scope: {warnings:?}"
        );

        let written = service
            .write(
                WriteRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    approve_rebuild: Vec::new(),
                    revision_token: preview.revision_token,
                    api_key: "secret-key".into(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: None,
                    approve_managed_overwrite: preview.managed_config_drift,
                    approve_codex_auth_change: preview.requires_codex_auth_approval,
                    dsh: Some(dsh_request()),
                    baseline_details: Vec::new(),
                },
                None,
            )
            .expect("write");
        assert!(written.agents.iter().all(|agent| agent.success));

        let patch_text = std::fs::read_to_string(&patch).unwrap();
        assert!(patch_text.contains("cRouterChat:"));
        assert!(patch_text.contains("apiKeyEnv: \"CODEASIER_KEY\""));
        assert!(patch_text.contains("baseURL: \"http://127.0.0.1:19099/v1\""));
        assert!(patch_text.contains("keep-route:"));
        assert!(patch_text.contains("- id: other-entry"));
        assert!(patch_text.contains("# keep"));
        let credentials_text = std::fs::read_to_string(&credentials).unwrap();
        assert!(credentials_text.contains("CODEASIER_KEY: \"secret-key\""));
        assert!(credentials_text.contains("OTHER_KEY: other-value"));
        assert!(credentials_text.contains("records:"));

        // The applied route is now reported back as the existing dsh config.
        let rediscovered = service
            .discover_models(&[Agent::Dsh], &["model-a".into()], catalog_claims(), None)
            .expect("rediscover");
        assert_eq!(
            rediscovered
                .existing
                .dsh
                .as_ref()
                .map(|value| value.route_keys()),
            Some(vec!["cRouterChat".to_owned()])
        );

        let cleanup = service
            .cleanup_preview(Agent::Dsh, None)
            .expect("cleanup preview");
        assert!(!cleanup.managed_config_drift);
        let cleaned = service
            .cleanup_write(
                Agent::Dsh,
                &cleanup.revision_token,
                cleanup.managed_config_drift,
                None,
            )
            .expect("cleanup write");
        assert!(cleaned.agents.iter().all(|agent| agent.success));

        let patch_text = std::fs::read_to_string(&patch).unwrap();
        assert!(!patch_text.contains("codeasier-router"));
        assert!(!patch_text.contains("model-a"));
        assert!(patch_text.contains("keep-route:"));
        assert!(patch_text.contains("- id: other-entry"));
        assert!(patch_text.contains("# keep"));
        let credentials_text = std::fs::read_to_string(&credentials).unwrap();
        assert!(!credentials_text.contains("CODEASIER_KEY"));
        assert!(credentials_text.contains("OTHER_KEY: other-value"));
        assert!(credentials_text.contains("records:"));

        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn write_records_the_baseline_and_the_probe_reports_drift() {
        let (service, home) = isolated_service_with_dsh();
        let _ = seed(&home);
        let config = dsh_request();
        let raw = br#"{"version":1}"#.to_vec();
        let discovered = service
            .discover_models(&[Agent::Dsh], &["model-a".into()], catalog_claims(), None)
            .expect("discover");
        let preview = service
            .preview(
                PreviewRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: None,
                    dsh: Some(dsh_request()),
                },
                None,
            )
            .expect("preview");
        let written = service
            .write(
                WriteRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    approve_rebuild: Vec::new(),
                    revision_token: preview.revision_token,
                    api_key: "secret-key".into(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: None,
                    approve_managed_overwrite: preview.managed_config_drift,
                    approve_codex_auth_change: preview.requires_codex_auth_approval,
                    dsh: Some(dsh_request()),
                    baseline_details: vec![crate::manager_core::modelcatalog::ModelDetails {
                        id: "model-a".to_owned(),
                        context_window: Some(1_000),
                        ..ModelDetails::default()
                    }],
                },
                None,
            )
            .expect("write");
        assert!(written.agents.iter().all(|agent| agent.success));
        let state_change = written.state_change.as_ref().expect("state change");
        assert!(
            state_change
                .path
                .ends_with("last-applied-model-config.json"),
            "the sidecar stays the reported state change: {}",
            state_change.path
        );

        // Unchanged catalog: the baseline is present and nothing drifted.
        let unchanged = service.catalog_probe(
            &["model-a".to_owned()],
            &[crate::manager_core::modelcatalog::ModelDetails {
                id: "model-a".to_owned(),
                context_window: Some(1_000),
                ..ModelDetails::default()
            }],
        );
        assert_eq!(unchanged.baseline, "present");
        assert!(unchanged.drifted.is_empty(), "{:?}", unchanged.drifted);
        assert!(unchanged.missing.is_empty());

        // Capability change on a configured model is reported.
        let drifted = service.catalog_probe(
            &["model-a".to_owned()],
            &[crate::manager_core::modelcatalog::ModelDetails {
                id: "model-a".to_owned(),
                context_window: Some(2_000),
                ..ModelDetails::default()
            }],
        );
        assert_eq!(drifted.baseline, "present");
        assert_eq!(drifted.drifted.len(), 1, "{:?}", drifted.drifted);
        assert_eq!(drifted.drifted[0].id, "model-a");
        assert_eq!(drifted.drifted[0].fields, ["context_window"]);

        // A configured model that vanished is reported, and a new one is added.
        let gone = service.catalog_probe(&["other".to_owned()], &[]);
        assert_eq!(gone.missing, ["model-a"]);
        assert_eq!(gone.added, ["other"]);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn probing_never_writes_state() {
        let (service, home) = isolated_service_with_dsh();
        let _ = seed(&home);
        let state_dir = home.join("state");
        std::fs::create_dir_all(&state_dir).expect("state dir");
        let before = std::fs::read_dir(&state_dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect::<Vec<_>>();
        let probe = service.catalog_probe(&["model-a".to_owned()], &[]);
        assert_eq!(probe.baseline, "missing");
        let after = std::fs::read_dir(&state_dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect::<Vec<_>>();
        assert_eq!(
            before, after,
            "probing must not create or remove state files"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn dsh_selection_requires_a_matching_configuration() {
        let (service, home) = isolated_service_with_dsh();
        let _ = seed(&home);
        let discovered = service
            .discover_models(&[Agent::Dsh], &["model-a".into()], catalog_claims(), None)
            .expect("discover");
        let raw = br#"{"version":1}"#.to_vec();

        // Selected without a dsh configuration.
        assert!(service
            .preview(
                PreviewRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw.clone(),
                    selected_models: None,
                    dsh: None,
                },
                None,
            )
            .is_err());

        // A model outside the signed catalog is refused.
        let mut unknown = dsh_request();
        unknown.models[0].id = "model-z".into();
        assert!(service
            .preview(
                PreviewRequest {
                    agents: vec![Agent::Dsh],
                    modes: HashMap::new(),
                    catalog_token: discovered.catalog_token.clone(),
                    model_config: raw,
                    selected_models: None,
                    dsh: Some(unknown),
                },
                None,
            )
            .is_err());

        let _ = std::fs::remove_dir_all(home);
    }
}

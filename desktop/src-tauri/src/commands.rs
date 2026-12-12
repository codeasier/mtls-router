use crate::{
    credential::{CredentialError, CredentialStore, MAX_KEY_BYTES},
    diagnostic_snapshot::DiagnosticStore,
    error::{CommandError, Result},
    lifecycle::{LifecycleState, OperationOutput, QuitAction},
    listen_override::{self, ListenConfig},
    manager::ManagerClient,
    model_config::{self, ModelConfig},
    scheduler::PollScheduler,
    types::{
        APIKeyUsage, AgentCleanupPreview, AgentDetect, AgentFragment, AgentPreview,
        AgentWriteResult, ComponentVersions, CredentialSummary, DesktopPaths, Diagnostics,
        ExternalRouterVersion, ManagerFailure, ManagerInfo, NativeLanguage, OccupantInspection,
        OccupantTerminationResult, PollSnapshot, RecoveryAction, RouterHealth, RouterLogs,
        RouterStatus, RouterVersion,
    },
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Mutex;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

pub struct AppState {
    pub manager: ManagerClient,
    pub scheduler: PollScheduler,
    pub paths: DesktopPaths,
    pub model_flows: Arc<Mutex<HashMap<String, ModelFlow>>>,
    pub pending_occupant: Arc<Mutex<Option<PendingOccupant>>>,
    pub credentials: Arc<CredentialStore>,
    pub lifecycle: Arc<LifecycleState>,
    pub diagnostics: DiagnosticStore,
    pub workbench: Arc<crate::image_workbench::Workbench>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetAgentDraftDirtyRequest {
    dirty: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolveAppQuitRequest {
    confirmed: bool,
}

#[tauri::command]
pub fn set_agent_draft_dirty(
    request: SetAgentDraftDirtyRequest,
    state: tauri::State<'_, AppState>,
) {
    state.lifecycle.set_draft_dirty(request.dirty);
}

#[tauri::command]
pub fn resolve_app_quit(
    request: ResolveAppQuitRequest,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) {
    crate::tray::resolve_quit(&app, &state.lifecycle, request.confirmed);
}

impl AppState {
    fn set_window_visibility(&self, visible: bool) {
        self.scheduler.set_visible(visible);
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ModelFlow {
    agents: Vec<String>,
    models: Vec<String>,
    catalog_token: String,
    modes: Option<HashMap<String, String>>,
    write_in_flight: bool,
}

pub(crate) struct PendingOccupant {
    confirmation_token: Zeroizing<String>,
    manager_session_epoch: u64,
    expires_at: DateTime<Utc>,
}

struct PendingFlow {
    flows: Arc<Mutex<HashMap<String, ModelFlow>>>,
    id: String,
    keep: bool,
}

impl Drop for PendingFlow {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        if let Ok(mut flows) = self.flows.try_lock() {
            flows.remove(&self.id);
            return;
        }
        let flows = self.flows.clone();
        let id = self.id.clone();
        tauri::async_runtime::spawn(async move {
            flows.lock().await.remove(&id);
        });
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentModelsRequest {
    pub agents: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentConfigRequest {
    pub agents: Vec<String>,
    pub flow_id: String,
    pub catalog_token: String,
    pub model_config: ModelConfig,
    #[serde(default)]
    pub selected_models: Option<Vec<String>>,
    pub modes: Option<HashMap<String, String>>,
    #[serde(default)]
    pub dsh: Option<crate::protocol::DshParams>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentWriteRequest {
    pub agents: Vec<String>,
    pub flow_id: String,
    pub catalog_token: String,
    pub model_config: ModelConfig,
    #[serde(default)]
    pub selected_models: Option<Vec<String>>,
    pub revision_token: String,
    pub approve_managed_overwrite: bool,
    pub approve_codex_auth_change: bool,
    pub approve_rebuild: Vec<String>,
    #[serde(default)]
    pub dsh: Option<crate::protocol::DshParams>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCleanupPreviewRequest {
    pub agent: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentCleanupWriteRequest {
    pub agent: String,
    pub revision_token: String,
    pub approve_managed_overwrite: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentModelsExisting {
    pub model_config: Value,
    pub unavailable_models: HashMap<String, Vec<String>>,
    pub drifted_agents: Vec<String>,
    /// Last applied dsh route; Rust-only, never part of the v1 document.
    #[serde(default)]
    pub dsh: Option<crate::protocol::DshParams>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ManagerModelsResult {
    models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_details: Option<Vec<crate::manager_core::ModelDetails>>,
    catalog_token: String,
    router_base_url: String,
    api_base_url: String,
    existing: AgentModelsExisting,
    preset: AgentModelsPreset,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentPresetUnavailable {
    code: ModelUnavailableCode,
    models: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
enum ModelUnavailableCode {
    #[serde(rename = "MODEL_NOT_AVAILABLE")]
    ModelNotAvailable,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentModelsPreset {
    pub model_config: Value,
    pub unavailable_agents: HashMap<String, AgentPresetUnavailable>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentModelsResult {
    pub flow_id: String,
    pub models: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_details: Option<Vec<crate::manager_core::ModelDetails>>,
    pub catalog_token: String,
    pub router_base_url: String,
    pub api_base_url: String,
    pub existing: AgentModelsExisting,
    pub preset: AgentModelsPreset,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AgentRenderResult {
    pub model_config: Value,
    pub fragments: Vec<AgentFragment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForceTerminateOccupantRequest {
    pub confirmation_token: String,
}

#[tauri::command]
pub async fn router_status(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<RouterStatus> {
    let value: RouterStatus = state.manager.call("router.status", json!({})).await?;
    state.scheduler.set_status(value.clone()).await;
    Ok(value)
}

#[tauri::command]
pub fn router_listen_config(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<ListenConfig> {
    listen_override::load_configured(std::path::Path::new(&state.paths.data_dir))
        .map_err(Into::into)
}

#[tauri::command]
pub async fn router_set_listen_override(
    port: u16,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<ListenConfig> {
    let listen_addr = listen_override::listen_from_port(port)?;
    // The factory address is a deliberate clear: store_override redirects it to
    // clear_override, so skip the reserved-port gate used for a new bind.
    if listen_addr != crate::manager_core::DEFAULT_LISTEN {
        require_listen_override_gate(&state.manager).await?;
    }
    persist_listen_override_and_restart(&app, &state, Some(&listen_addr)).map_err(Into::into)
}

#[tauri::command]
pub async fn router_clear_listen_override(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<ListenConfig> {
    persist_listen_override_and_restart(&app, &state, None).map_err(Into::into)
}

fn persist_listen_override_and_restart(
    app: &AppHandle,
    state: &AppState,
    listen_addr: Option<&str>,
) -> Result<ListenConfig> {
    let config = commit_listen_override(
        &state.lifecycle,
        Path::new(&state.paths.data_dir),
        listen_addr,
    )?;
    let _ = config;
    app.restart()
}

fn commit_listen_override(
    lifecycle: &LifecycleState,
    data_dir: &Path,
    listen_addr: Option<&str>,
) -> Result<ListenConfig> {
    let previous_dirty = lifecycle.draft_dirty();
    if !lifecycle.prepare_restart() {
        return Err(CommandError::new(
            "LISTEN_OVERRIDE_RESTART_BLOCKED",
            "the listen override was not saved because restart is blocked",
        ));
    }
    match match listen_addr {
        Some(addr) => listen_override::store_override(data_dir, addr),
        None => listen_override::clear_override(data_dir),
    } {
        Ok(config) => {
            crate::app_log::record(crate::app_log::Fields {
                level: "info",
                event: "settings.changed",
                component: "settings",
                outcome: "success",
                code: None,
                stage: Some("listen_override"),
                duration_ms: None,
                detail: &[(
                    "result",
                    if listen_addr.is_some() {
                        "set"
                    } else {
                        "clear"
                    },
                )],
                durable: true,
            });
            Ok(config)
        }
        Err(error) => {
            lifecycle.abort_prepared_restart(previous_dirty);
            Err(error)
        }
    }
}

pub(crate) async fn require_listen_override_gate(manager: &ManagerClient) -> Result<()> {
    let status: RouterStatus = manager.call("router.status", json!({})).await?;
    if !listen_override::is_reserved_listen_failure(&status) {
        return Err(CommandError::new(
            "LISTEN_OVERRIDE_UNAVAILABLE",
            "listen override is only available after a reserved-port listen failure",
        ));
    }
    match manager
        .call::<OccupantInspection>("router.inspect_occupant", json!({}))
        .await
    {
        Err(error) if error.code == "OCCUPANT_NOT_FOUND" => Ok(()),
        Ok(_) => Err(CommandError::new(
            "LISTEN_OVERRIDE_UNAVAILABLE",
            "listen override is not available while a port occupant exists",
        )),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub async fn router_start(
    owner: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<RouterStatus> {
    if owner != "desktop" {
        return Err(CommandError::invalid_params("owner must be desktop").into());
    }
    let output = run_lifecycle_command(
        &state.lifecycle,
        crate::orchestration::start(&state.manager, &state.scheduler),
    )
    .await?;
    resume_quit_after_operation(&app, output.quit_action);
    output.value.map_err(Into::into)
}

#[tauri::command]
pub async fn router_stop(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<RouterStatus> {
    let output = run_lifecycle_command(
        &state.lifecycle,
        crate::orchestration::stop(&state.manager, &state.scheduler),
    )
    .await?;
    resume_quit_after_operation(&app, output.quit_action);
    output.value.map_err(Into::into)
}

#[tauri::command]
pub async fn router_inspect_occupant(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<OccupantInspection> {
    let configured = listen_override::load_configured(Path::new(&state.paths.data_dir))?;
    inspect_occupant_command(
        &state.manager,
        &state.pending_occupant,
        &configured.listen_addr,
    )
    .await
    .map_err(Into::into)
}

async fn inspect_occupant_command(
    manager: &ManagerClient,
    pending_occupant: &Arc<Mutex<Option<PendingOccupant>>>,
    expected_listen: &str,
) -> Result<OccupantInspection> {
    let mut pending = pending_occupant.lock().await;
    pending.take();
    let (inspection, manager_session_epoch): (OccupantInspection, u64) = manager
        .call_with_session_epoch("router.inspect_occupant", json!({}))
        .await?;
    if inspection.listen_addr != expected_listen {
        return Err(CommandError::new(
            "INVALID_RESPONSE",
            "occupant inspection listen address must match the configured listener",
        ));
    }
    if inspection.recovery.action == RecoveryAction::ForceTerminate {
        let confirmation_token = inspection
            .confirmation_token
            .as_ref()
            .expect("strict forceable inspection has a token")
            .clone();
        *pending = Some(PendingOccupant {
            confirmation_token: Zeroizing::new(confirmation_token),
            manager_session_epoch,
            expires_at: DateTime::parse_from_rfc3339(
                inspection
                    .expires_at
                    .as_deref()
                    .expect("strict forceable inspection has an expiry"),
            )
            .expect("strict forceable inspection expiry is RFC3339")
            .with_timezone(&Utc),
        });
    }
    Ok(inspection)
}

#[tauri::command]
pub async fn router_force_terminate_occupant(
    request: ForceTerminateOccupantRequest,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<OccupantTerminationResult> {
    let output = run_lifecycle_command(
        &state.lifecycle,
        force_terminate_occupant_command(
            request,
            &state.manager,
            &state.scheduler,
            &state.pending_occupant,
        ),
    )
    .await?;
    resume_quit_after_operation(&app, output.quit_action);
    output.value.map_err(Into::into)
}

async fn run_lifecycle_command<F, T>(
    lifecycle: &LifecycleState,
    operation: F,
) -> Result<OperationOutput<Result<T>>>
where
    F: std::future::Future<Output = Result<T>>,
{
    lifecycle.run_operation(operation).await.ok_or_else(|| {
        CommandError::new(
            "OPERATION_IN_PROGRESS",
            "another Router lifecycle operation is in progress",
        )
    })
}

fn resume_quit_after_operation(app: &AppHandle, action: QuitAction) {
    if action == QuitAction::ExecuteQuit {
        crate::tray::execute_quit(app.clone());
    }
}

async fn force_terminate_occupant_command(
    request: ForceTerminateOccupantRequest,
    manager: &ManagerClient,
    scheduler: &PollScheduler,
    pending_occupant: &Arc<Mutex<Option<PendingOccupant>>>,
) -> Result<OccupantTerminationResult> {
    force_terminate_occupant_command_at(request, manager, scheduler, pending_occupant, Utc::now())
        .await
}

async fn force_terminate_occupant_command_at(
    mut request: ForceTerminateOccupantRequest,
    manager: &ManagerClient,
    scheduler: &PollScheduler,
    pending_occupant: &Arc<Mutex<Option<PendingOccupant>>>,
    now: DateTime<Utc>,
) -> Result<OccupantTerminationResult> {
    if request.confirmation_token.trim().is_empty() || request.confirmation_token.len() > 4096 {
        request.confirmation_token.zeroize();
        return Err(CommandError::invalid_params(
            "confirmation token is invalid",
        ));
    }
    let mut token = std::mem::take(&mut request.confirmation_token);
    let mut cached = pending_occupant.lock().await;
    if cached.as_ref().is_some_and(|pending| {
        pending.manager_session_epoch != manager.session_epoch() || now >= pending.expires_at
    }) {
        cached.take();
        token.zeroize();
        return Err(CommandError::invalid_params(
            "inspected occupant confirmation has expired",
        ));
    }
    if !cached
        .as_ref()
        .is_some_and(|pending| pending.confirmation_token.as_str() == token)
    {
        token.zeroize();
        return Err(CommandError::invalid_params(
            "confirmation token does not match the inspected occupant",
        ));
    }
    let pending = cached.take().expect("matching pending occupant exists");
    crate::orchestration::force_terminate_occupant(
        token,
        pending.manager_session_epoch,
        manager,
        scheduler,
    )
    .await
}

#[tauri::command]
pub async fn router_cancel_release_observation(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    state.scheduler.cancel_release_observation().await;
    Ok(())
}

#[tauri::command]
pub async fn router_health(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<RouterHealth> {
    let value: RouterHealth = state.manager.call("router.health", json!({})).await?;
    state.scheduler.set_health(value.clone()).await;
    Ok(value)
}

#[tauri::command]
pub async fn poll_snapshot(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<PollSnapshot> {
    Ok(state.scheduler.snapshot().await)
}

#[derive(serde::Serialize)]
pub struct AppLogPage {
    pub records: Vec<crate::app_log::AppLogRecord>,
}

#[tauri::command]
pub fn app_logs(limit: u16) -> crate::error::CommandResult<AppLogPage> {
    validate_log_limit(limit)?;
    Ok(AppLogPage {
        records: crate::app_log::recent(usize::from(limit)),
    })
}

#[tauri::command]
pub async fn router_logs(
    limit: u16,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<RouterLogs> {
    validate_log_limit(limit)?;
    state
        .manager
        .call("router.logs", json!({ "limit": limit }))
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn component_versions(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<ComponentVersions> {
    let manager: ManagerInfo = state.manager.call("manager.info", json!({})).await?;
    let external_router = external_router_version(&state.manager).await;
    Ok(ComponentVersions {
        version: manager.version,
        management_protocol: manager.management_protocol_version,
        external_router,
    })
}

/// The embedded router always carries the application version, so only a
/// reused router owned by someone else is worth reporting. Any read failure
/// simply omits the row; it never turns the version card into an error.
async fn external_router_version(manager: &ManagerClient) -> Option<ExternalRouterVersion> {
    let status: RouterStatus = manager.call("router.status", json!({})).await.ok()?;
    let owner = status
        .owner
        .clone()
        .filter(|owner| owner != "desktop" && status.available())?;
    let router: RouterVersion = manager.call("router.version", json!({})).await.ok()?;
    Some(ExternalRouterVersion {
        owner,
        version: router.version,
    })
}

const MAX_DIAGNOSTICS_SUMMARY_BYTES: usize = 16 * 1024;

fn append_manager_failure(summary: &mut String, failure: &ManagerFailure) {
    let line = format!(
        "manager recent_failure stage={} code={}\n",
        failure.stage, failure.code
    );
    if summary.contains(line.trim_end()) {
        return;
    }
    let separator = if summary.is_empty() || summary.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let reserved = separator.len() + line.len();
    let maximum_prefix = MAX_DIAGNOSTICS_SUMMARY_BYTES.saturating_sub(reserved);
    if summary.len() > maximum_prefix {
        let mut boundary = maximum_prefix;
        while boundary > 0 && !summary.is_char_boundary(boundary) {
            boundary -= 1;
        }
        summary.truncate(boundary);
    }
    summary.push_str(separator);
    summary.push_str(&line);
}

#[tauri::command]
pub async fn diagnostics_collect(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<Diagnostics> {
    match state
        .manager
        .call::<Diagnostics>("diagnostics.collect", json!({}))
        .await
    {
        Ok(mut diagnostics) => {
            if let Some(failure) = state.manager.last_diagnostic() {
                if diagnostics.manager_failure.is_none() {
                    diagnostics.manager_failure = Some(ManagerFailure {
                        stage: failure.stage,
                        code: failure.code,
                    });
                }
            }
            if let Some(failure) = &diagnostics.manager_failure {
                append_manager_failure(&mut diagnostics.summary, failure);
            }
            Ok(diagnostics)
        }
        Err(error) => {
            let failure = state.manager.last_diagnostic().or_else(|| {
                error
                    .stage
                    .as_ref()
                    .map(|stage| crate::manager_diagnostics::ManagerDiagnostic {
                        stage: stage.clone(),
                        code: error.code.clone(),
                    })
            });
            Ok(Diagnostics {
                summary: failure.as_ref().map_or_else(
                    || "manager unavailable".to_owned(),
                    |value| {
                        format!(
                            "manager bootstrap stage={} code={}",
                            value.stage, value.code
                        )
                    },
                ),
                router_state: None,
                manager_failure: failure.map(|value| ManagerFailure {
                    stage: value.stage,
                    code: value.code,
                }),
            })
        }
    }
}

#[tauri::command]
pub fn diagnostics_snapshot(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<serde_json::Value> {
    let snapshot = state.diagnostics.current();
    let mut value = serde_json::to_value(&snapshot)
        .map_err(|_| CommandError::new("SNAPSHOT_FAILED", "cannot encode diagnostic snapshot"))?;
    let obj = value
        .as_object_mut()
        .ok_or_else(|| CommandError::new("SNAPSHOT_FAILED", "cannot encode diagnostic snapshot"))?;
    obj.insert(
        "summary".into(),
        serde_json::Value::String(snapshot.summary()),
    );
    Ok(value)
}

#[tauri::command]
pub async fn export_support_bundle(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    let snapshot = state.diagnostics.current();
    let _ = snapshot.write_atomic(state.diagnostics.path());
    let log_directory = PathBuf::from(&state.paths.log_directory);
    let snapshot_for_thread = snapshot.clone();
    tokio::task::spawn_blocking(move || {
        crate::support_bundle::export_support_bundle(
            &snapshot_for_thread,
            &log_directory,
            &crate::support_bundle::NativeSaveDialog,
        )
        .map(|_| ())
    })
    .await
    .map_err(|_| CommandError::new("EXPORT_FAILED", "export task failed"))?
    .map_err(Into::into)
}

/// Matches `GITHUB_RELEASES_URL` in `desktop/src/releaseNotes.ts`.
pub const GITHUB_RELEASES_URL: &str = "https://github.com/codeasier/mtls-router/releases";

#[tauri::command]
pub fn open_github_releases(app: AppHandle) -> crate::error::CommandResult<()> {
    app.opener()
        .open_url(GITHUB_RELEASES_URL, None::<&str>)
        .map_err(|_| CommandError::new("OPEN_FAILED", "cannot open the release page"))
        .map_err(Into::into)
}

#[cfg(test)]
mod github_release_page {
    #[test]
    fn url_is_the_public_releases_page() {
        assert_eq!(
            super::GITHUB_RELEASES_URL,
            "https://github.com/codeasier/mtls-router/releases"
        );
    }
}

#[tauri::command]
pub fn open_log_location(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    let directory = PathBuf::from(&state.paths.log_directory);
    let location = if directory.is_dir() {
        directory
    } else {
        directory
            .parent()
            .map(PathBuf::from)
            .ok_or_else(|| CommandError::new("INVALID_PATH", "log location is unavailable"))?
    };
    app.opener()
        .open_path(location.to_string_lossy(), None::<&str>)
        .map_err(|_| CommandError::new("OPEN_FAILED", "cannot open the log location"))
        .map_err(Into::into)
}

fn note_agent(stage: &'static str, count: usize) {
    let count = count.to_string();
    crate::app_log::record(crate::app_log::Fields {
        level: "info",
        event: "agent.finished",
        component: "agent",
        outcome: "success",
        code: None,
        stage: Some(stage),
        duration_ms: None,
        detail: &[("result", stage), ("count", count.as_str())],
        durable: true,
    });
}

#[tauri::command]
pub async fn agent_detect(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentDetect> {
    let detected = agent_detect_command(&state.manager).await?;
    note_agent("detect", detected.agents.len());
    Ok(detected)
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogUpdate {
    pub baseline: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drifted: Vec<CatalogDrift>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogDrift {
    pub id: String,
    pub fields: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ManagerCatalogProbeResult {
    models: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_details: Option<Vec<crate::manager_core::ModelDetails>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    catalog_update: Option<CatalogUpdate>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentCatalogProbeResult {
    /// `ok` when the catalog was fetched, `unconfirmed` when it could not be.
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_details: Option<Vec<crate::manager_core::ModelDetails>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_update: Option<CatalogUpdate>,
}

impl AgentCatalogProbeResult {
    fn unconfirmed() -> Self {
        Self {
            status: "unconfirmed".to_owned(),
            models: None,
            model_details: None,
            catalog_update: None,
        }
    }
}

/// Read-only catalog probe: fetches `/v1/models` once, never registers a
/// write-capable model flow, and never writes state.
#[tauri::command]
pub async fn agent_catalog_probe(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentCatalogProbeResult> {
    let key = match state.credentials.use_().await {
        Ok(key) => key,
        Err(_) => return Ok(AgentCatalogProbeResult::unconfirmed()),
    };
    let params = json!({
        "owner": "desktop",
        "agents": ["claude", "opencode", "codex", "dsh"],
        "probe": true,
    });
    let result: ManagerCatalogProbeResult = match state
        .manager
        .call_with_key("agent.models", params, key)
        .await
    {
        Ok(result) => result,
        Err(_) => return Ok(AgentCatalogProbeResult::unconfirmed()),
    };
    if validate_catalog_probe(&result).is_err() {
        return Ok(AgentCatalogProbeResult::unconfirmed());
    }
    Ok(AgentCatalogProbeResult {
        status: "ok".to_owned(),
        models: Some(result.models),
        model_details: result.model_details,
        catalog_update: result.catalog_update,
    })
}

#[tauri::command]
pub async fn agent_models(
    request: AgentModelsRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentModelsResult> {
    agent_models_command(
        request,
        &state.manager,
        state.model_flows.clone(),
        &state.credentials,
    )
    .await
    .map_err(Into::into)
}

async fn agent_models_command(
    request: AgentModelsRequest,
    manager: &ManagerClient,
    model_flows: Arc<Mutex<HashMap<String, ModelFlow>>>,
    credentials: &CredentialStore,
) -> Result<AgentModelsResult> {
    validate_agents(&request.agents)?;
    let flow_id = Uuid::new_v4().to_string();
    model_flows.lock().await.insert(
        flow_id.clone(),
        ModelFlow {
            agents: request.agents.clone(),
            models: Vec::new(),
            catalog_token: String::new(),
            modes: None,
            write_in_flight: false,
        },
    );
    let mut pending = PendingFlow {
        flows: model_flows.clone(),
        id: flow_id.clone(),
        keep: false,
    };
    let params = json!({ "owner": "desktop", "agents": request.agents });
    let key = credentials.use_().await.map_err(CommandError::from)?;
    let result: ManagerModelsResult = manager.call_with_key("agent.models", params, key).await?;
    validate_models_result(&result, &request.agents)?;
    {
        let mut flows = model_flows.lock().await;
        let flow = flows.get_mut(&flow_id).ok_or_else(flow_expired)?;
        flow.models = result.models.clone();
        flow.catalog_token = result.catalog_token.clone();
    }
    pending.keep = true;
    Ok(AgentModelsResult {
        flow_id,
        models: result.models,
        model_details: result.model_details,
        catalog_token: result.catalog_token,
        router_base_url: result.router_base_url,
        api_base_url: result.api_base_url,
        existing: result.existing,
        preset: result.preset,
    })
}

#[tauri::command]
pub async fn agent_render(
    request: AgentConfigRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentRenderResult> {
    agent_render_command(request, &state.manager, &state.model_flows)
        .await
        .map_err(Into::into)
}

async fn agent_render_command(
    request: AgentConfigRequest,
    manager: &ManagerClient,
    model_flows: &Arc<Mutex<HashMap<String, ModelFlow>>>,
) -> Result<AgentRenderResult> {
    if request
        .modes
        .as_ref()
        .is_some_and(|modes| !modes.is_empty())
    {
        return Err(CommandError::invalid_params(
            "modes are supported only by Agent preview and write",
        ));
    }
    validate_config_request(&request, model_flows).await?;
    manager.call("agent.render", json!({ "agents": request.agents, "catalog_token": request.catalog_token, "model_config": request.model_config, "selected_models": request.selected_models, "dsh": request.dsh })).await
}

#[tauri::command]
pub async fn agent_preview(
    request: AgentConfigRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentPreview> {
    let count = request.agents.len();
    let preview = agent_preview_command(request, &state.manager, &state.model_flows).await?;
    note_agent("preview", count);
    Ok(preview)
}

async fn agent_preview_command(
    request: AgentConfigRequest,
    manager: &ManagerClient,
    model_flows: &Arc<Mutex<HashMap<String, ModelFlow>>>,
) -> Result<AgentPreview> {
    let modes = validate_agent_modes(&request.agents, request.modes.as_ref())?;
    validate_config_request(&request, model_flows).await?;
    let result = manager
        .call(
            "agent.preview",
            json!({
                "agents": request.agents,
                "modes": modes,
                "catalog_token": request.catalog_token,
                "model_config": request.model_config,
                "selected_models": request.selected_models,
                "dsh": request.dsh,
            }),
        )
        .await?;
    let mut flows = model_flows.lock().await;
    let flow = flows.get_mut(&request.flow_id).ok_or_else(flow_expired)?;
    if flow.write_in_flight
        || flow.agents != request.agents
        || flow.catalog_token != request.catalog_token
    {
        return Err(flow_expired());
    }
    flow.modes = Some(modes);
    Ok(result)
}

async fn agent_detect_command(manager: &ManagerClient) -> Result<AgentDetect> {
    manager.call("agent.detect", json!({})).await
}

#[tauri::command]
pub async fn agent_cleanup_preview(
    request: AgentCleanupPreviewRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentCleanupPreview> {
    agent_cleanup_preview_command(request, &state.manager)
        .await
        .map_err(Into::into)
}

async fn agent_cleanup_preview_command(
    request: AgentCleanupPreviewRequest,
    manager: &ManagerClient,
) -> Result<AgentCleanupPreview> {
    validate_cleanup_agent(&request.agent)?;
    let params = serde_json::to_value(request)
        .map_err(|_| CommandError::invalid_params("cleanup preview request is invalid"))?;
    manager.call("agent.cleanup.preview", params).await
}

#[tauri::command]
pub async fn agent_cleanup_write(
    request: AgentCleanupWriteRequest,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentWriteResult> {
    let output = run_lifecycle_command(
        &state.lifecycle,
        agent_cleanup_write_command(request, &state.manager),
    )
    .await?;
    resume_quit_after_operation(&app, output.quit_action);
    let written = output.value?;
    note_agent("cleanup", 1);
    Ok(written)
}

async fn agent_cleanup_write_command(
    request: AgentCleanupWriteRequest,
    manager: &ManagerClient,
) -> Result<AgentWriteResult> {
    validate_cleanup_agent(&request.agent)?;
    if request.revision_token.trim().is_empty() || request.revision_token.len() > 512 * 1024 {
        return Err(CommandError::invalid_params("revision token is invalid"));
    }
    let params = serde_json::to_value(request)
        .map_err(|_| CommandError::invalid_params("cleanup write request is invalid"))?;
    manager.call("agent.cleanup.write", params).await
}

#[tauri::command]
pub async fn agent_write(
    request: AgentWriteRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<AgentWriteResult> {
    let count = request.agents.len();
    let written = agent_write_command(
        request,
        &state.manager,
        &state.model_flows,
        &state.credentials,
    )
    .await?;
    note_agent("write", count);
    Ok(written)
}

async fn agent_write_command(
    request: AgentWriteRequest,
    manager: &ManagerClient,
    model_flows: &Arc<Mutex<HashMap<String, ModelFlow>>>,
    credentials: &CredentialStore,
) -> Result<AgentWriteResult> {
    validate_agents(&request.agents)?;
    if request.revision_token.trim().is_empty() || request.revision_token.len() > 512 * 1024 {
        return Err(CommandError::invalid_params("revision token is invalid"));
    }
    let model_config_value = serde_json::to_value(&request.model_config)
        .map_err(|_| CommandError::invalid_params("model config is invalid"))?;
    let expected_flow = {
        let flows = model_flows.lock().await;
        let flow = flows.get(&request.flow_id).ok_or_else(flow_expired)?;
        if flow.write_in_flight {
            return Err(flow_expired());
        }
        if flow.agents != request.agents || flow.catalog_token != request.catalog_token {
            return Err(flow_expired());
        }
        let modes = flow.modes.as_ref().ok_or_else(|| {
            CommandError::invalid_params("a successful Agent preview is required before write")
        })?;
        validate_rebuild_approval(&request.agents, modes, &request.approve_rebuild)?;
        model_config::validate(&request.model_config, &request.agents, &flow.models)?;
        flow.clone()
    };
    let current_key = credentials.use_().await.map_err(CommandError::from)?;
    if contains_exact_string(&model_config_value, &current_key) {
        return Err(CommandError::invalid_params(
            "model config contains a credential value",
        ));
    }
    let flow = {
        let mut flows = model_flows.lock().await;
        let current = flows.get_mut(&request.flow_id).ok_or_else(flow_expired)?;
        if current != &expected_flow {
            return Err(flow_expired());
        }
        current.write_in_flight = true;
        current.clone()
    };
    let params = json!({
        "agents": request.agents,
        "catalog_token": request.catalog_token,
        "model_config": request.model_config,
        "selected_models": request.selected_models,
        "revision_token": request.revision_token,
        "approve_managed_overwrite": request.approve_managed_overwrite,
        "approve_codex_auth_change": request.approve_codex_auth_change,
        "modes": flow.modes.as_ref().expect("validated bound preview modes"),
        "approve_rebuild": request.approve_rebuild,
        "dsh": request.dsh,
    });
    match manager
        .call_with_key("agent.write", params, current_key)
        .await
    {
        Err(error) if error.code == "PREVIEW_STALE" => {
            finish_model_flow_write(model_flows, &request.flow_id, &flow, true).await;
            Err(error)
        }
        result => {
            finish_model_flow_write(model_flows, &request.flow_id, &flow, false).await;
            result
        }
    }
}

async fn finish_model_flow_write(
    model_flows: &Arc<Mutex<HashMap<String, ModelFlow>>>,
    flow_id: &str,
    flow: &ModelFlow,
    preview_stale: bool,
) {
    let mut flows = model_flows.lock().await;
    if flows.get(flow_id) != Some(flow) {
        return;
    }
    if preview_stale {
        flows
            .get_mut(flow_id)
            .expect("flow checked above")
            .write_in_flight = false;
    } else {
        flows.remove(flow_id);
    }
}

#[tauri::command]
pub async fn agent_model_flow_destroy(
    flow_id: String,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    validate_flow_id(&flow_id)?;
    state.model_flows.lock().await.remove(&flow_id);
    Ok(())
}

#[tauri::command]
pub async fn agent_model_config_import(
    content: String,
    agents: Vec<String>,
    flow_id: String,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<ModelConfig> {
    validate_agents(&agents)?;
    let flows = state.model_flows.lock().await;
    let flow = flows.get(&flow_id).ok_or_else(flow_expired)?;
    if flow.write_in_flight || flow.agents != agents {
        return Err(flow_expired().into());
    }
    model_config::import_json(&content, &agents, &flow.models).map_err(Into::into)
}

#[tauri::command]
pub async fn agent_model_config_export(
    model_config: ModelConfig,
    agents: Vec<String>,
    flow_id: String,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<String> {
    validate_agents(&agents)?;
    let flows = state.model_flows.lock().await;
    let flow = flows.get(&flow_id).ok_or_else(flow_expired)?;
    if flow.write_in_flight || flow.agents != agents {
        return Err(flow_expired().into());
    }
    model_config::export_json(&model_config, &agents, &flow.models).map_err(Into::into)
}

#[tauri::command]
pub fn desktop_paths(state: tauri::State<'_, AppState>) -> DesktopPaths {
    state.paths.clone()
}

async fn get_credential_command(credentials: &CredentialStore) -> Result<CredentialSummary> {
    match credentials.read_summary().await {
        Ok(summary) => Ok(summary),
        Err(CredentialError::NotFound) => Ok(CredentialSummary::default()),
        Err(error) => Err(error.into()),
    }
}

#[tauri::command]
pub async fn get_credential(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<CredentialSummary> {
    get_credential_command(&state.credentials)
        .await
        .map_err(Into::into)
}

async fn save_credential_command(
    mut api_key: String,
    credentials: &CredentialStore,
) -> Result<CredentialSummary> {
    let trimmed = api_key.trim().to_owned();
    api_key.zeroize();
    if trimmed.is_empty() || trimmed.len() > MAX_KEY_BYTES {
        return Err(CommandError::credential_invalid());
    }
    credentials
        .write(Zeroizing::new(trimmed))
        .await
        .map_err(Into::into)
}

#[tauri::command]
pub async fn save_credential(
    api_key: String,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<CredentialSummary> {
    let summary = save_credential_command(api_key, &state.credentials).await?;
    crate::app_log::record(crate::app_log::Fields {
        level: "info",
        event: "credential.changed",
        component: "credential",
        outcome: "success",
        code: None,
        stage: Some("save"),
        duration_ms: None,
        detail: &[("result", "saved")],
        durable: true,
    });
    state.workbench.invalidate_catalogs();
    crate::image_workbench::ipc::refresh_after_credential_change(&state).await;
    Ok(summary)
}

async fn delete_credential_command(credentials: &CredentialStore) -> Result<CredentialSummary> {
    credentials.delete().await.map_err(CommandError::from)?;
    Ok(CredentialSummary::default())
}

#[tauri::command]
pub async fn delete_credential(
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<CredentialSummary> {
    let summary = delete_credential_command(&state.credentials).await?;
    crate::app_log::record(crate::app_log::Fields {
        level: "info",
        event: "credential.changed",
        component: "credential",
        outcome: "success",
        code: None,
        stage: Some("delete"),
        duration_ms: None,
        detail: &[("result", "deleted")],
        durable: true,
    });
    state.workbench.invalidate_catalogs();
    crate::image_workbench::ipc::refresh_after_credential_change(&state).await;
    Ok(summary)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct APIKeyUsageRequest {
    pub period: String,
}

fn normalize_usage_period(period: &str) -> Result<String> {
    match period {
        "1h" | "12h" | "24h" | "7d" | "30d" | "today" | "this_week" | "this_month" => {
            Ok(period.to_string())
        }
        _ => Err(CommandError::invalid_params("usage period is invalid")),
    }
}

async fn apikey_usage_command(
    request: APIKeyUsageRequest,
    manager: &ManagerClient,
    credentials: &CredentialStore,
) -> Result<APIKeyUsage> {
    let period = normalize_usage_period(&request.period)?;
    let key = credentials.use_().await.map_err(CommandError::from)?;
    let result: APIKeyUsage = manager
        .call_with_key(
            "apikey.usage",
            json!({ "owner": "desktop", "period": period }),
            key,
        )
        .await?;
    if result.period != period || !valid_usage_snapshot(&result) {
        return Err(CommandError::new(
            "USAGE_RESPONSE_INVALID",
            "usage response is invalid",
        ));
    }
    Ok(result)
}

fn valid_usage_snapshot(result: &APIKeyUsage) -> bool {
    result.summary.requests >= 0
        && result.summary.prompt_tokens >= 0
        && result.summary.completion_tokens >= 0
        && result.summary.cost.is_finite()
        && result.summary.cost >= 0.0
        && result.by_model.iter().all(|row| {
            !row.model.is_empty()
                && row.requests >= 0
                && row.prompt_tokens >= 0
                && row.completion_tokens >= 0
                && row.cost.is_finite()
                && row.cost >= 0.0
        })
        && (result.as_of.is_empty() || valid_rfc3339(&result.as_of))
        && result.quota.as_ref().map_or(true, |quota| {
            matches!(quota.unit.as_str(), "usd" | "tokens" | "requests")
                && quota.used.is_finite()
                && quota.used >= 0.0
                && quota
                    .limit
                    .map_or(true, |limit| limit.is_finite() && limit >= 0.0)
                && (quota.resets_at.is_empty() || valid_rfc3339(&quota.resets_at))
        })
        && result.quotas.len() <= 32
        && result.quotas.iter().all(|quota| {
            !quota.provider.is_empty()
                && matches!(quota.period.as_str(), "day" | "week" | "month")
                && quota.used.is_finite()
                && quota.used >= 0.0
                && quota.limit.is_finite()
                && quota.limit > 0.0
                && quota.unit == "usd"
                && valid_rfc3339(&quota.resets_at)
        })
}

fn valid_rfc3339(value: &str) -> bool {
    DateTime::parse_from_rfc3339(value).is_ok()
}

#[tauri::command]
pub async fn apikey_usage(
    request: APIKeyUsageRequest,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<APIKeyUsage> {
    let period = request.period.clone();
    let usage = apikey_usage_command(request, &state.manager, &state.credentials).await?;
    crate::app_log::record(crate::app_log::Fields {
        level: "info",
        event: "usage.fetched",
        component: "credential",
        outcome: "success",
        code: None,
        stage: Some("fetch"),
        duration_ms: None,
        detail: &[("period", period.as_str())],
        durable: false,
    });
    Ok(usage)
}

#[tauri::command]
pub async fn window_visibility(
    visible: bool,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    state.set_window_visibility(visible);
    Ok(())
}

#[tauri::command]
pub fn set_native_language(
    language: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> crate::error::CommandResult<()> {
    let language = NativeLanguage::parse(&language)
        .ok_or_else(|| CommandError::invalid_params("language must be zh-CN or en"))?;
    state.workbench.set_language(match language {
        NativeLanguage::En => "en",
        NativeLanguage::ZhCn => "zh-CN",
    });
    crate::tray::set_language(&app, language).map_err(|_| {
        CommandError::new(
            "NATIVE_UI_UPDATE_FAILED",
            "could not update native interface language",
        )
    })?;
    crate::app_log::record(crate::app_log::Fields {
        level: "info",
        event: "settings.changed",
        component: "settings",
        outcome: "success",
        code: None,
        stage: Some("language"),
        duration_ms: None,
        detail: &[(
            "language",
            match language {
                NativeLanguage::En => "en",
                NativeLanguage::ZhCn => "zh-CN",
            },
        )],
        durable: true,
    });
    Ok(())
}

pub fn validate_log_limit(limit: u16) -> Result<()> {
    if !(1..=200).contains(&limit) {
        return Err(CommandError::invalid_params(
            "log limit must be between 1 and 200",
        ));
    }
    Ok(())
}

pub fn validate_agents(agents: &[String]) -> Result<()> {
    if agents.is_empty() || agents.len() > 4 {
        return Err(CommandError::invalid_params(
            "one to four Agents must be selected",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    if agents.iter().any(|agent| {
        !matches!(agent.as_str(), "claude" | "opencode" | "codex" | "dsh") || !seen.insert(agent)
    }) {
        return Err(CommandError::invalid_params("Agent selection is invalid"));
    }
    Ok(())
}

fn validate_cleanup_agent(agent: &str) -> Result<()> {
    if matches!(agent, "claude" | "opencode" | "codex" | "dsh") {
        return Ok(());
    }
    Err(CommandError::invalid_params("Agent selection is invalid"))
}

fn validate_flow_id(flow_id: &str) -> Result<()> {
    match Uuid::parse_str(flow_id) {
        Ok(id) if id.get_version_num() == 4 => Ok(()),
        _ => Err(CommandError::invalid_params("model flow is invalid")),
    }
}

fn flow_expired() -> CommandError {
    CommandError::new(
        "MODEL_FLOW_EXPIRED",
        "enter the API key and discover models again",
    )
}

fn validate_catalog_probe(result: &ManagerCatalogProbeResult) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    if result.models.is_empty()
        || result.models.len() > model_config::MAX_REFERENCED_MODELS_PER_AGENT
        || result
            .models
            .iter()
            .any(|model| !model_config::valid_model_id(model) || !seen.insert(model))
    {
        return Err(CommandError::new(
            "INVALID_RESPONSE",
            "manager returned an invalid model catalog",
        ));
    }
    if let Some(details) = &result.model_details {
        let mut detail_ids = std::collections::HashSet::new();
        if details.len() > result.models.len()
            || details.iter().any(|detail| {
                !model_config::valid_model_id(&detail.id)
                    || !seen.contains(&detail.id)
                    || !detail_ids.insert(detail.id.as_str())
            })
        {
            return Err(CommandError::new(
                "INVALID_RESPONSE",
                "manager returned invalid model catalog details",
            ));
        }
    }
    if let Some(update) = &result.catalog_update {
        if !matches!(
            update.baseline.as_str(),
            "missing" | "undeterminable" | "present"
        ) {
            return Err(CommandError::new(
                "INVALID_RESPONSE",
                "manager returned an invalid catalog update state",
            ));
        }
    }
    Ok(())
}

fn validate_models_result(result: &ManagerModelsResult, requested_agents: &[String]) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    if result.models.is_empty()
        || result.models.len() > model_config::MAX_REFERENCED_MODELS_PER_AGENT
        || result.catalog_token.is_empty()
        || result.catalog_token.len() > 512 * 1024
        || result
            .models
            .iter()
            .any(|model| !model_config::valid_model_id(model) || !seen.insert(model))
    {
        return Err(CommandError::new(
            "INVALID_RESPONSE",
            "manager returned an invalid model catalog",
        ));
    }
    if let Some(details) = &result.model_details {
        let mut detail_ids = std::collections::HashSet::new();
        if details.len() > result.models.len()
            || details.iter().any(|detail| {
                !model_config::valid_model_id(&detail.id)
                    || !seen.contains(&detail.id)
                    || !detail_ids.insert(detail.id.as_str())
            })
        {
            return Err(CommandError::new(
                "INVALID_RESPONSE",
                "manager returned invalid model catalog details",
            ));
        }
    }
    validate_preset_result(&result.preset, &result.models, requested_agents)?;
    Ok(())
}

fn validate_preset_result(
    preset: &AgentModelsPreset,
    catalog: &[String],
    requested_agents: &[String],
) -> Result<()> {
    let invalid_response = || {
        CommandError::new(
            "INVALID_RESPONSE",
            "manager returned invalid model preset metadata",
        )
    };
    let object = preset
        .model_config
        .as_object()
        .ok_or_else(invalid_response)?;
    let allowed = ["version", "claude", "opencode", "codex"];
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(invalid_response());
    }
    let agents: Vec<String> = ["claude", "opencode", "codex"]
        .into_iter()
        .filter(|agent| object.contains_key(*agent))
        .map(str::to_owned)
        .collect();
    if agents.iter().any(|agent| !requested_agents.contains(agent)) {
        return Err(invalid_response());
    }
    if agents.is_empty() {
        if !object.is_empty() {
            return Err(invalid_response());
        }
    } else {
        let config: ModelConfig =
            serde_json::from_value(preset.model_config.clone()).map_err(|_| invalid_response())?;
        model_config::validate(&config, &agents, catalog).map_err(|_| invalid_response())?;
    }
    for (agent, unavailable) in &preset.unavailable_agents {
        if !requested_agents.contains(agent)
            || unavailable.models.is_empty()
            || unavailable.models.len() > model_config::MAX_REFERENCED_MODELS_PER_AGENT
            || agents.contains(agent)
        {
            return Err(invalid_response());
        }
        if unavailable
            .models
            .iter()
            .any(|model| !model_config::valid_model_id(model) || catalog.contains(model))
            || unavailable.models.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(invalid_response());
        }
    }
    Ok(())
}

async fn validate_config_request(
    request: &AgentConfigRequest,
    model_flows: &Arc<Mutex<HashMap<String, ModelFlow>>>,
) -> Result<()> {
    validate_agents(&request.agents)?;
    validate_flow_id(&request.flow_id)?;
    if request.catalog_token.is_empty() || request.catalog_token.len() > 512 * 1024 {
        return Err(CommandError::invalid_params("catalog token is invalid"));
    }
    let flows = model_flows.lock().await;
    let flow = flows.get(&request.flow_id).ok_or_else(flow_expired)?;
    if flow.write_in_flight
        || flow.agents != request.agents
        || flow.catalog_token != request.catalog_token
    {
        return Err(flow_expired());
    }
    model_config::validate(&request.model_config, &request.agents, &flow.models)
}

fn validate_agent_modes(
    agents: &[String],
    modes: Option<&HashMap<String, String>>,
) -> Result<HashMap<String, String>> {
    validate_agents(agents)?;
    let modes = modes.ok_or_else(|| CommandError::invalid_params("Agent modes are required"))?;
    if modes.len() != agents.len() {
        return Err(CommandError::invalid_params(
            "Agent modes must exactly match selected Agents",
        ));
    }
    let mut normalized = HashMap::with_capacity(agents.len());
    for agent in agents {
        let mode = modes.get(agent).ok_or_else(|| {
            CommandError::invalid_params("Agent modes must exactly match selected Agents")
        })?;
        if !matches!(mode.as_str(), "merge" | "rebuild") {
            return Err(CommandError::invalid_params(
                "Agent mode must be merge or rebuild",
            ));
        }
        normalized.insert(agent.clone(), mode.clone());
    }
    Ok(normalized)
}

fn validate_rebuild_approval(
    agents: &[String],
    modes: &HashMap<String, String>,
    approval: &[String],
) -> Result<()> {
    let mut approved = std::collections::HashSet::with_capacity(approval.len());
    if approval.iter().any(|agent| !approved.insert(agent)) {
        return Err(CommandError::invalid_params(
            "rebuild approval contains duplicate Agents",
        ));
    }
    let rebuild = agents
        .iter()
        .filter(|agent| modes.get(*agent).is_some_and(|mode| mode == "rebuild"))
        .collect::<std::collections::HashSet<_>>();
    if approved != rebuild {
        return Err(CommandError::invalid_params(
            "rebuild approval must exactly match previewed rebuild Agents",
        ));
    }
    Ok(())
}

fn contains_exact_string(value: &Value, secret: &str) -> bool {
    match value {
        Value::String(value) => value == secret,
        Value::Array(values) => values
            .iter()
            .any(|value| contains_exact_string(value, secret)),
        Value::Object(values) => values
            .values()
            .any(|value| contains_exact_string(value, secret)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::{TransportChild, TransportEvent, TransportFactory, TransportSession};
    use serde_json::Value;
    use std::{collections::VecDeque, sync::Mutex as StdMutex, time::Duration};
    use tokio::sync::mpsc;

    struct FakeChild {
        events: mpsc::Sender<TransportEvent>,
        requests: Arc<StdMutex<Vec<Value>>>,
        responses: Arc<StdMutex<VecDeque<Vec<u8>>>>,
    }

    impl TransportChild for FakeChild {
        fn write(&mut self, bytes: &[u8]) -> Result<()> {
            let request: Value = serde_json::from_slice(bytes).unwrap();
            self.requests.lock().unwrap().push(request.clone());
            let id = request["id"].clone();
            let method = request["method"].as_str().unwrap();
            let response = if method == "manager.info" {
                serde_json::to_vec(&json!({
                    "id": id,
                    "result": {
                        "version": env!("MTLS_MANAGER_VERSION"),
                        "commit": "test",
                        "build_date": "test",
                        "target": env!("MTLS_MANAGER_TARGET"),
                        "deployment_id": env!("MTLS_DEPLOYMENT_ID"),
                        "management_protocol_version": env!("MTLS_MANAGEMENT_PROTOCOL_VERSION")
                    }
                }))
                .unwrap()
            } else {
                self.responses
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| b"not-json".to_vec())
            };
            let events = self.events.clone();
            tauri::async_runtime::spawn(async move {
                let response = if response == b"delay" {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    b"not-json".to_vec()
                } else {
                    response
                };
                let _ = events.send(TransportEvent::Stdout(response)).await;
            });
            Ok(())
        }

        fn kill(self: Box<Self>) {}
    }

    struct FakeFactory {
        requests: Arc<StdMutex<Vec<Value>>>,
        responses: Arc<StdMutex<VecDeque<Vec<u8>>>>,
    }

    impl TransportFactory for FakeFactory {
        fn spawn(&self) -> Result<TransportSession> {
            let (events, receiver) = mpsc::channel(8);
            Ok(TransportSession {
                child: Box::new(FakeChild {
                    events,
                    requests: self.requests.clone(),
                    responses: self.responses.clone(),
                }),
                events: receiver,
            })
        }
    }

    fn fake_client(responses: Vec<Vec<u8>>) -> (ManagerClient, Arc<StdMutex<Vec<Value>>>) {
        let requests = Arc::new(StdMutex::new(Vec::new()));
        let factory = FakeFactory {
            requests: requests.clone(),
            responses: Arc::new(StdMutex::new(responses.into())),
        };
        (ManagerClient::new(Arc::new(factory)), requests)
    }

    struct CredentialTempDir(PathBuf);

    impl Drop for CredentialTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_credentials(name: &str) -> (CredentialTempDir, Arc<CredentialStore>) {
        let directory = std::env::temp_dir().join(format!(
            "mtls-router-command-credential-{name}-{}",
            Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let store = Arc::new(CredentialStore::new(directory.join("credentials.json")));
        (CredentialTempDir(directory), store)
    }

    async fn configured_credentials(
        name: &str,
        key: &str,
    ) -> (CredentialTempDir, Arc<CredentialStore>) {
        let (directory, store) = test_credentials(name);
        store.write(Zeroizing::new(key.to_owned())).await.unwrap();
        (directory, store)
    }

    fn mixed_model_config() -> ModelConfig {
        serde_json::from_value(json!({
            "version": 1,
            "claude": {
                "primary": {"model": "m1"},
                "haiku": {"inherit_primary": true},
                "sonnet": {"inherit_primary": true},
                "opus": {"inherit_primary": true}
            },
            "opencode": {"default_model": "m1", "models": {"m1": {}}}
        }))
        .unwrap()
    }

    fn mixed_flow(modes: Option<HashMap<String, String>>) -> ModelFlow {
        ModelFlow {
            agents: vec!["claude".into(), "opencode".into()],
            models: vec!["m1".into()],
            catalog_token: "catalog".into(),
            modes,
            write_in_flight: false,
        }
    }

    fn preview_response() -> Vec<u8> {
        serde_json::to_vec(&json!({"id":"desktop-1","result":{
            "revision_token":"revision",
            "model_config": serde_json::to_value(mixed_model_config()).unwrap(),
            "fragments":[],
            "files":[],
            "managed_config_drift":false,
            "drifted_agents":[],
            "managed_collisions":[],
            "requires_codex_auth_approval":false,
            "state_change":null,
            "state_backup":null
        }}))
        .unwrap()
    }

    fn write_request(flow_id: String, approval: Vec<String>) -> AgentWriteRequest {
        AgentWriteRequest {
            agents: vec!["claude".into(), "opencode".into()],
            flow_id,
            catalog_token: "catalog".into(),
            model_config: mixed_model_config(),
            selected_models: None,
            revision_token: "revision".into(),
            approve_managed_overwrite: false,
            approve_codex_auth_change: false,
            approve_rebuild: approval,
            dsh: None,
        }
    }

    #[test]
    fn command_arguments_are_restricted() {
        assert!(validate_log_limit(0).is_err());
        assert!(validate_log_limit(200).is_ok());
        assert!(validate_log_limit(201).is_err());
        assert!(validate_agents(&["claude".to_owned(), "codex".to_owned()]).is_ok());
        assert!(validate_agents(&["shell".to_owned()]).is_err());
        assert!(validate_agents(&["claude".to_owned(), "claude".to_owned()]).is_err());
        assert!(serde_json::from_value::<SetAgentDraftDirtyRequest>(json!({
            "dirty": true
        }))
        .is_ok());
        assert!(serde_json::from_value::<SetAgentDraftDirtyRequest>(json!({
            "dirty": true,
            "unknown": true
        }))
        .is_err());
        assert!(serde_json::from_value::<ResolveAppQuitRequest>(json!({
            "confirmed": false
        }))
        .is_ok());
        assert!(serde_json::from_value::<ResolveAppQuitRequest>(json!({
            "confirmed": false,
            "unknown": true
        }))
        .is_err());

        for (field, value) in [
            ("api_key", json!("must-not-be-accepted")),
            ("catalog_token", json!("must-not-be-accepted")),
            ("model_config", json!({})),
            ("flow_id", json!("must-not-be-accepted")),
        ] {
            let mut preview = json!({"agent": "opencode"});
            preview[field] = value.clone();
            assert!(serde_json::from_value::<AgentCleanupPreviewRequest>(preview).is_err());

            let mut write = json!({
                "agent": "opencode",
                "revision_token": "revision",
                "approve_managed_overwrite": false
            });
            write[field] = value;
            assert!(serde_json::from_value::<AgentCleanupWriteRequest>(write).is_err());
        }
    }

    #[test]
    fn cleanup_commands_send_exact_key_free_payloads_without_model_flows() {
        tauri::async_runtime::block_on(async {
            let preview_response = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "revision_token":"cleanup-revision",
                "agent":"opencode",
                "files":[],
                "removed_paths":["provider.mtls-router"],
                "managed_config_drift":false,
                "state_change":null,
                "state_backup":null
            }}))
            .unwrap();
            let write_response = serde_json::to_vec(&json!({"id":"desktop-2","result":{
                "transaction_id":"cleanup-transaction",
                "agents":[],
                "state_change":null,
                "state_backup":null
            }}))
            .unwrap();
            let (manager, requests) = fake_client(vec![preview_response, write_response]);

            agent_cleanup_preview_command(
                AgentCleanupPreviewRequest {
                    agent: "opencode".into(),
                },
                &manager,
            )
            .await
            .unwrap();
            agent_cleanup_write_command(
                AgentCleanupWriteRequest {
                    agent: "opencode".into(),
                    revision_token: "cleanup-revision".into(),
                    approve_managed_overwrite: false,
                },
                &manager,
            )
            .await
            .unwrap();

            let requests = requests.lock().unwrap();
            let cleanup = requests
                .iter()
                .filter(|request| {
                    request["method"]
                        .as_str()
                        .is_some_and(|method| method.starts_with("agent.cleanup."))
                })
                .collect::<Vec<_>>();
            assert_eq!(cleanup.len(), 2);
            assert_eq!(cleanup[0]["params"], json!({"agent":"opencode"}));
            assert_eq!(
                cleanup[1]["params"],
                json!({
                    "agent":"opencode",
                    "revision_token":"cleanup-revision",
                    "approve_managed_overwrite":false
                })
            );
            let payload = serde_json::to_string(&cleanup).unwrap();
            for forbidden in ["api_key", "catalog", "model", "flow"] {
                assert!(
                    !payload.contains(forbidden),
                    "cleanup payload contained {forbidden}"
                );
            }
        });
    }

    #[test]
    fn cleanup_write_lifecycle_gate_releases_after_success_and_failure() {
        tauri::async_runtime::block_on(async {
            for response in [
                serde_json::to_vec(&json!({"id":"desktop-1","result":{
                    "transaction_id":"cleanup-transaction", "agents":[],
                    "state_change":null, "state_backup":null
                }}))
                .unwrap(),
                serde_json::to_vec(&json!({"id":"desktop-1","error":{
                    "code":"PREVIEW_STALE", "message":"preview is stale"
                }}))
                .unwrap(),
            ] {
                let (manager, _) = fake_client(vec![response]);
                let lifecycle = LifecycleState::default();
                let output = run_lifecycle_command(
                    &lifecycle,
                    agent_cleanup_write_command(
                        AgentCleanupWriteRequest {
                            agent: "codex".into(),
                            revision_token: "cleanup-revision".into(),
                            approve_managed_overwrite: false,
                        },
                        &manager,
                    ),
                )
                .await
                .unwrap();
                assert!(matches!(output.value, Ok(_) | Err(_)));
                assert!(run_lifecycle_command(&lifecycle, async { Ok(()) })
                    .await
                    .is_ok());
            }
        });
    }

    #[test]
    fn credential_commands_round_trip_without_exposing_the_key() {
        tauri::async_runtime::block_on(async {
            let (_directory, credentials) = test_credentials("commands-round-trip");
            assert_eq!(
                get_credential_command(&credentials).await.unwrap(),
                CredentialSummary::default()
            );

            let saved = save_credential_command("  fixture-secret  ".into(), &credentials)
                .await
                .unwrap();
            assert!(saved.present);
            assert_eq!(saved.fingerprint.len(), 4);
            assert_eq!(get_credential_command(&credentials).await.unwrap(), saved);
            assert_eq!(credentials.use_().await.unwrap().as_str(), "fixture-secret");

            let deleted = delete_credential_command(&credentials).await.unwrap();
            assert_eq!(deleted, CredentialSummary::default());
            assert!(matches!(
                credentials.use_().await,
                Err(CredentialError::NotFound)
            ));
            assert_eq!(
                save_credential_command(String::new(), &credentials)
                    .await
                    .unwrap_err()
                    .code,
                "CREDENTIAL_INVALID"
            );
        });
    }

    #[test]
    fn credential_save_models_delete_models_round_trip() {
        tauri::async_runtime::block_on(async {
            let models_response = |id: &str| {
                serde_json::to_vec(&json!({"id": id, "result": {
                    "models": ["m1"],
                    "catalog_token": "catalog",
                    "router_base_url": "http://127.0.0.1:19099",
                    "api_base_url": "http://127.0.0.1:19099/v1",
                    "existing": {
                        "model_config": {},
                        "unavailable_models": {},
                        "drifted_agents": []
                    },
                    "preset": {"model_config": {}, "unavailable_agents": {}}
                }}))
                .unwrap()
            };
            let (manager, requests) = fake_client(vec![models_response("desktop-1")]);
            let (_directory, credentials) = test_credentials("full-round-trip");
            let flows = Arc::new(Mutex::new(HashMap::new()));

            save_credential_command("fixture-secret".into(), &credentials)
                .await
                .unwrap();
            let first = agent_models_command(
                AgentModelsRequest {
                    agents: vec!["claude".into()],
                },
                &manager,
                flows.clone(),
                &credentials,
            )
            .await
            .unwrap();
            flows.lock().await.remove(&first.flow_id);
            delete_credential_command(&credentials).await.unwrap();
            let error = agent_models_command(
                AgentModelsRequest {
                    agents: vec!["claude".into()],
                },
                &manager,
                flows.clone(),
                &credentials,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "CREDENTIAL_NOT_FOUND");
            tokio::task::yield_now().await;
            assert!(flows.lock().await.is_empty());

            let requests = requests.lock().unwrap();
            let model_requests = requests
                .iter()
                .filter(|request| request["method"] == "agent.models")
                .collect::<Vec<_>>();
            assert_eq!(model_requests.len(), 1);
            assert_eq!(model_requests[0]["params"]["api_key"], "fixture-secret");
        });
    }

    #[test]
    fn apikey_usage_uses_saved_key_without_exposing_it() {
        tauri::async_runtime::block_on(async {
            let usage_response = serde_json::to_vec(&json!({"id": "desktop-1", "result": {
                "period": "7d",
                "as_of": "2026-08-28T00:00:00Z",
                "summary": {
                    "requests": 4,
                    "prompt_tokens": 10,
                    "completion_tokens": 2,
                    "cost": 0.75
                },
                "quota": {
                    "used": 0.75,
                    "limit": 100.0,
                    "unit": "usd",
                    "resets_at": "2026-09-01T00:00:00Z"
                },
                "quotas": [{
                    "provider": "*",
                    "period": "week",
                    "used": 0.75,
                    "limit": 100.0,
                    "unit": "usd",
                    "resets_at": "2026-09-01T00:00:00Z"
                }],
                "by_model": [{
                    "model": "claude-sonnet",
                    "requests": 4,
                    "prompt_tokens": 10,
                    "completion_tokens": 2,
                    "cost": 0.75
                }]
            }}))
            .unwrap();
            let (manager, requests) = fake_client(vec![usage_response]);
            let (_directory, credentials) = test_credentials("usage-round-trip");

            let missing = apikey_usage_command(
                APIKeyUsageRequest {
                    period: "7d".into(),
                },
                &manager,
                &credentials,
            )
            .await
            .unwrap_err();
            assert_eq!(missing.code, "CREDENTIAL_NOT_FOUND");

            save_credential_command("fixture-secret".into(), &credentials)
                .await
                .unwrap();
            let snapshot = apikey_usage_command(
                APIKeyUsageRequest {
                    period: "7d".into(),
                },
                &manager,
                &credentials,
            )
            .await
            .unwrap();
            assert_eq!(snapshot.period, "7d");
            assert_eq!(snapshot.summary.requests, 4);
            assert_eq!(snapshot.quotas.len(), 1);
            assert_eq!(snapshot.quotas[0].provider, "*");
            assert_eq!(snapshot.quotas[0].period, "week");

            for invalid_period in ["week", "month", "1d"] {
                let invalid = apikey_usage_command(
                    APIKeyUsageRequest {
                        period: invalid_period.into(),
                    },
                    &manager,
                    &credentials,
                )
                .await
                .unwrap_err();
                assert_eq!(invalid.code, "INVALID_PARAMS");
            }

            let requests = requests.lock().unwrap();
            let usage_requests = requests
                .iter()
                .filter(|request| request["method"] == "apikey.usage")
                .collect::<Vec<_>>();
            assert_eq!(usage_requests.len(), 1);
            assert_eq!(usage_requests[0]["params"]["owner"], "desktop");
            assert_eq!(usage_requests[0]["params"]["period"], "7d");
            assert_eq!(usage_requests[0]["params"]["api_key"], "fixture-secret");
        });
    }

    fn usage_snapshot_result(period: &str) -> Value {
        json!({
            "period": period,
            "as_of": "2026-08-28T00:00:00Z",
            "summary": {
                "requests": 0,
                "prompt_tokens": 0,
                "completion_tokens": 0,
                "cost": 0.0
            },
            "quotas": [{
                "provider": "*",
                "period": "week",
                "used": 0.0,
                "limit": 1.0,
                "unit": "usd",
                "resets_at": "2026-09-01T00:00:00Z"
            }],
            "by_model": []
        })
    }

    fn usage_response(id: &str, period: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "id": id,
            "result": usage_snapshot_result(period)
        }))
        .unwrap()
    }

    #[test]
    fn apikey_usage_accepts_all_public_period_tokens() {
        tauri::async_runtime::block_on(async {
            const PERIODS: [&str; 8] = [
                "1h",
                "12h",
                "24h",
                "7d",
                "30d",
                "today",
                "this_week",
                "this_month",
            ];
            let (manager, requests) = fake_client(
                PERIODS
                    .iter()
                    .enumerate()
                    .map(|(index, period)| {
                        usage_response(&format!("desktop-{}", index + 1), period)
                    })
                    .collect(),
            );
            let (_directory, credentials) = test_credentials("usage-public-periods");
            save_credential_command("fixture-secret".into(), &credentials)
                .await
                .unwrap();

            for period in PERIODS {
                let snapshot = apikey_usage_command(
                    APIKeyUsageRequest {
                        period: period.into(),
                    },
                    &manager,
                    &credentials,
                )
                .await
                .unwrap();
                assert_eq!(snapshot.period, period);
            }

            let requests = requests.lock().unwrap();
            let usage_requests = requests
                .iter()
                .filter(|request| request["method"] == "apikey.usage")
                .collect::<Vec<_>>();
            assert_eq!(usage_requests.len(), PERIODS.len());
            for (request, period) in usage_requests.iter().zip(PERIODS) {
                assert_eq!(request["params"]["period"], period);
            }
        });
    }

    #[test]
    fn apikey_usage_rejects_non_rfc3339_timestamps() {
        tauri::async_runtime::block_on(async {
            let mut invalid_resets = usage_snapshot_result("7d");
            invalid_resets["quotas"][0]["resets_at"] = json!("tomorrow");
            let mut invalid_as_of = usage_snapshot_result("7d");
            invalid_as_of["as_of"] = json!("tomorrow");
            let (manager, _) = fake_client(vec![
                serde_json::to_vec(&json!({"id": "desktop-1", "result": invalid_resets})).unwrap(),
                serde_json::to_vec(&json!({"id": "desktop-2", "result": invalid_as_of})).unwrap(),
            ]);
            let (_directory, credentials) = test_credentials("usage-invalid-timestamps");
            save_credential_command("fixture-secret".into(), &credentials)
                .await
                .unwrap();

            for _ in 0..2 {
                let invalid = apikey_usage_command(
                    APIKeyUsageRequest {
                        period: "7d".into(),
                    },
                    &manager,
                    &credentials,
                )
                .await
                .unwrap_err();
                assert_eq!(invalid.code, "USAGE_RESPONSE_INVALID");
            }
        });
    }

    #[test]
    fn catalog_probe_results_are_strictly_bounded() {
        let ok = ManagerCatalogProbeResult {
            models: vec!["model-a".into()],
            model_details: Some(vec![crate::manager_core::ModelDetails {
                id: "model-a".into(),
                ..Default::default()
            }]),
            catalog_update: Some(CatalogUpdate {
                baseline: "present".into(),
                drifted: vec![CatalogDrift {
                    id: "model-a".into(),
                    fields: vec!["context_window".into()],
                }],
                missing: vec![],
                added: vec![],
            }),
        };
        assert!(validate_catalog_probe(&ok).is_ok());

        let empty = ManagerCatalogProbeResult {
            models: vec![],
            model_details: None,
            catalog_update: None,
        };
        assert!(validate_catalog_probe(&empty).is_err());

        let duplicate = ManagerCatalogProbeResult {
            models: vec!["model-a".into(), "model-a".into()],
            model_details: None,
            catalog_update: None,
        };
        assert!(validate_catalog_probe(&duplicate).is_err());

        let unknown_detail = ManagerCatalogProbeResult {
            models: vec!["model-a".into()],
            model_details: Some(vec![crate::manager_core::ModelDetails {
                id: "model-b".into(),
                ..Default::default()
            }]),
            catalog_update: None,
        };
        assert!(validate_catalog_probe(&unknown_detail).is_err());

        let bad_state = ManagerCatalogProbeResult {
            models: vec!["model-a".into()],
            model_details: None,
            catalog_update: Some(CatalogUpdate {
                baseline: "surprise".into(),
                drifted: vec![],
                missing: vec![],
                added: vec![],
            }),
        };
        assert!(validate_catalog_probe(&bad_state).is_err());
    }

    #[test]
    fn flow_ids_and_catalog_results_are_strictly_bounded() {
        assert!(validate_flow_id(&Uuid::new_v4().to_string()).is_ok());
        assert!(validate_flow_id("guessable").is_err());
        let result = ManagerModelsResult {
            models: vec!["model-a".into()],
            model_details: None,
            catalog_token: "token".into(),
            router_base_url: "http://127.0.0.1:19099".into(),
            api_base_url: "http://127.0.0.1:19099/v1".into(),
            existing: AgentModelsExisting {
                model_config: json!({}),
                dsh: None,
                unavailable_models: HashMap::new(),
                drifted_agents: vec![],
            },
            preset: AgentModelsPreset {
                model_config: json!({}),
                unavailable_agents: HashMap::new(),
            },
        };
        assert!(validate_models_result(&result, &["claude".into()]).is_ok());
        let with_details = ManagerModelsResult {
            model_details: Some(vec![crate::manager_core::ModelDetails {
                id: "model-a".into(),
                ..Default::default()
            }]),
            ..ManagerModelsResult {
                models: vec!["model-a".into()],
                model_details: None,
                catalog_token: "token".into(),
                router_base_url: "http://127.0.0.1:19099".into(),
                api_base_url: "http://127.0.0.1:19099/v1".into(),
                existing: AgentModelsExisting {
                    model_config: json!({}),
                    dsh: None,
                    unavailable_models: HashMap::new(),
                    drifted_agents: vec![],
                },
                preset: AgentModelsPreset {
                    model_config: json!({}),
                    unavailable_agents: HashMap::new(),
                },
            }
        };
        assert!(validate_models_result(&with_details, &["claude".into()]).is_ok());
        let unknown_detail = ManagerModelsResult {
            model_details: Some(vec![crate::manager_core::ModelDetails {
                id: "model-b".into(),
                ..Default::default()
            }]),
            ..with_details
        };
        assert!(validate_models_result(&unknown_detail, &["claude".into()]).is_err());
    }

    #[test]
    fn external_router_version_only_reports_reused_foreign_routers() {
        tauri::async_runtime::block_on(async {
            let external = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "state":"external_compatible","owner":"cli",
                "listen_addr":"http://127.0.0.1:19099","pid":515
            }}))
            .unwrap();
            let version = serde_json::to_vec(&json!({"id":"desktop-2","result":{
                "version":"0.4.1","deployment_id":"deploy","management_protocol_version":"4"
            }}))
            .unwrap();
            let (manager, requests) = fake_client(vec![external, version]);
            assert_eq!(
                external_router_version(&manager).await,
                Some(ExternalRouterVersion {
                    owner: "cli".into(),
                    version: "0.4.1".into(),
                })
            );
            let methods: Vec<String> = requests
                .lock()
                .unwrap()
                .iter()
                .map(|request| request["method"].as_str().unwrap().to_owned())
                .collect();
            assert_eq!(methods, ["manager.info", "router.status", "router.version"]);

            for status in [
                json!({"state":"desktop_owned","owner":"desktop","pid":7}),
                json!({"state":"degraded","owner":"desktop","pid":7}),
                json!({"state":"legacy_managed","owner":"desktop"}),
                json!({"state":"absent"}),
                json!({"state":"unknown_occupant"}),
                json!({"state":"stale","owner":"cli"}),
            ] {
                let response =
                    serde_json::to_vec(&json!({"id":"desktop-1","result":status.clone()})).unwrap();
                let (manager, requests) = fake_client(vec![response]);
                assert!(
                    external_router_version(&manager).await.is_none(),
                    "{status}"
                );
                assert!(
                    requests
                        .lock()
                        .unwrap()
                        .iter()
                        .all(|request| request["method"] != "router.version"),
                    "{status}: the embedded router version is never queried"
                );
            }
        });
    }

    #[test]
    fn concurrent_router_lifecycle_command_returns_stable_busy_error() {
        tauri::async_runtime::block_on(async {
            let lifecycle = LifecycleState::default();
            let output = lifecycle
                .run_operation(async {
                    run_lifecycle_command(&lifecycle, async { Ok::<_, CommandError>(()) })
                        .await
                        .unwrap_err()
                })
                .await
                .unwrap();

            assert_eq!(output.value.code, "OPERATION_IN_PROGRESS");
            let failure = run_lifecycle_command(&lifecycle, async {
                Err::<(), _>(CommandError::new("START_FAILED", "start failed"))
            })
            .await
            .unwrap();
            assert_eq!(failure.value.unwrap_err().code, "START_FAILED");
            assert!(run_lifecycle_command(&lifecycle, async { Ok(()) })
                .await
                .is_ok());
        });
    }

    #[test]
    fn window_visibility_is_not_a_model_flow_lifecycle_boundary() {
        tauri::async_runtime::block_on(async {
            let (manager, _) = fake_client(vec![]);
            let scheduler = PollScheduler::new(manager.clone());
            let (_credential_dir, credentials) = test_credentials("visibility");
            let flow_id = Uuid::new_v4().to_string();
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                ModelFlow {
                    agents: vec!["claude".into()],
                    models: vec!["m1".into()],
                    catalog_token: "catalog".into(),
                    modes: None,
                    write_in_flight: false,
                },
            )])));
            let state = AppState {
                manager,
                scheduler,
                paths: DesktopPaths {
                    data_dir: String::new(),
                    log_directory: String::new(),
                    credentials_path: String::new(),
                    can_prepare_for_uninstall: false,
                },
                model_flows: flows.clone(),
                pending_occupant: Default::default(),
                credentials,
                lifecycle: Default::default(),
                diagnostics: DiagnosticStore::new(
                    std::env::temp_dir().join(format!("last-diagnostics-{}.json", Uuid::new_v4())),
                ),
                workbench: Arc::new(
                    crate::image_workbench::Workbench::open(
                        crate::image_workbench::WorkbenchPaths::from_data_dir(
                            std::env::temp_dir().join(format!("wb-cmd-{}", Uuid::new_v4())),
                        ),
                    )
                    .expect("workbench"),
                ),
            };

            state.set_window_visibility(false);

            let flows = flows.lock().await;
            assert!(flows.contains_key(&flow_id));
        });
    }

    #[test]
    fn preset_result_shape_models_and_agent_keys_are_strict() {
        let valid: ManagerModelsResult = serde_json::from_value(json!({
            "models": ["m1"],
            "catalog_token": "token",
            "router_base_url": "http://127.0.0.1:19099",
            "api_base_url": "http://127.0.0.1:19099/v1",
            "existing": {"model_config": {}, "unavailable_models": {}, "drifted_agents": []},
            "preset": {
                "model_config": {"version":1,"claude":{"primary":{"model":"m1","context":"1m"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true}}},
                "unavailable_agents": {"codex":{"code":"MODEL_NOT_AVAILABLE","models":["missing"]}}
            }
        })).unwrap();
        assert!(validate_models_result(&valid, &["claude".into(), "codex".into()]).is_ok());

        for invalid in [
            json!({"model_config": {}, "unavailable_agents": {"shell":{"code":"MODEL_NOT_AVAILABLE","models":["missing"]}}}),
            json!({"model_config": {}, "unavailable_agents": {"codex":{"code":"OTHER","models":["missing"]}}}),
            json!({"model_config": {"version":1,"codex":{"model":"missing"}}, "unavailable_agents": {}}),
            json!({"model_config": {}, "unavailable_agents": {}, "secret":"canary"}),
        ] {
            let mut response = serde_json::to_value(&valid).unwrap();
            response["preset"] = invalid;
            match serde_json::from_value::<ManagerModelsResult>(response) {
                Ok(result) => assert!(validate_models_result(
                    &result,
                    &["claude".into(), "codex".into()]
                )
                .is_err()),
                Err(_) => {}
            }
        }
    }

    #[test]
    fn preset_unavailable_models_accept_boundary_and_reject_malformed_metadata() {
        let unavailable = (0..model_config::MAX_REFERENCED_MODELS_PER_AGENT)
            .map(|index| format!("missing-{index:04}"))
            .collect::<Vec<_>>();
        let response = |models: Vec<String>| {
            serde_json::from_value::<ManagerModelsResult>(json!({
                "models": ["available"],
                "catalog_token": "token",
                "router_base_url": "http://127.0.0.1:19099",
                "api_base_url": "http://127.0.0.1:19099/v1",
                "existing": {"model_config": {}, "unavailable_models": {}, "drifted_agents": []},
                "preset": {"model_config": {}, "unavailable_agents": {
                    "opencode": {"code": "MODEL_NOT_AVAILABLE", "models": models}
                }}
            }))
            .unwrap()
        };

        assert!(
            validate_models_result(&response(unavailable.clone()), &["opencode".into()]).is_ok()
        );
        for malformed in [
            {
                let mut values = unavailable.clone();
                values.push("missing-overflow".into());
                values
            },
            vec![" leading-space".into()],
            vec!["trailing-space\u{00a0}".into()],
            vec!["available".into()],
            vec!["duplicate".into(), "duplicate".into()],
            vec!["z".into(), "a".into()],
        ] {
            assert!(validate_models_result(&response(malformed), &["opencode".into()]).is_err());
        }

        let mut contradictory = response(vec!["missing".into()]);
        contradictory.preset.model_config = json!({
            "version": 1,
            "opencode": {"default_model": "available", "models": {"available": {}}}
        });
        assert!(validate_models_result(&contradictory, &["opencode".into()]).is_err());
    }

    #[test]
    fn preset_is_forwarded_without_entering_secret_flow() {
        tauri::async_runtime::block_on(async {
            let response = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "models":["m1"],"catalog_token":"catalog","router_base_url":"http://127.0.0.1:19099","api_base_url":"http://127.0.0.1:19099/v1",
                "existing":{"model_config":{},"unavailable_models":{},"drifted_agents":[]},
                "preset":{"model_config":{"version":1,"codex":{"model":"m1"}},"unavailable_agents":{}}
            }})).unwrap();
            let (manager, requests) = fake_client(vec![response]);
            let flows = Arc::new(Mutex::new(HashMap::new()));
            let (_credential_dir, credentials) =
                configured_credentials("preset", "flow-secret").await;
            let result = agent_models_command(
                AgentModelsRequest {
                    agents: vec!["codex".into()],
                },
                &manager,
                flows.clone(),
                &credentials,
            )
            .await
            .unwrap();
            assert_eq!(result.preset.model_config["codex"]["model"], "m1");
            let requests = requests.lock().unwrap();
            let request = requests
                .iter()
                .find(|request| request["method"] == "agent.models")
                .unwrap();
            assert_eq!(request["params"]["api_key"], "flow-secret");
            drop(requests);
            let flows = flows.lock().await;
            let flow = flows.get(&result.flow_id).unwrap();
            assert!(!format!("{:?}", flow.models).contains("preset"));
        });
    }

    #[test]
    fn defense_in_depth_detects_exact_secret_in_model_config() {
        let key = "command-boundary-secret-fixture";
        assert!(contains_exact_string(&json!({"nested": [key]}), key));
        assert!(!contains_exact_string(&json!({"nested": ["display"]}), key));
    }

    #[test]
    fn agent_preview_forwards_complete_normalized_modes_and_binds_after_success() {
        tauri::async_runtime::block_on(async {
            let (manager, requests) = fake_client(vec![preview_response()]);
            let flow_id = Uuid::new_v4().to_string();
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(None),
            )])));
            let mut caller_modes = HashMap::from([
                ("claude".into(), "rebuild".into()),
                ("opencode".into(), "merge".into()),
            ]);

            agent_preview_command(
                AgentConfigRequest {
                    agents: vec!["claude".into(), "opencode".into()],
                    flow_id: flow_id.clone(),
                    catalog_token: "catalog".into(),
                    model_config: mixed_model_config(),
                    selected_models: None,
                    modes: Some(caller_modes.clone()),
                    dsh: None,
                },
                &manager,
                &flows,
            )
            .await
            .unwrap();
            caller_modes.insert("claude".into(), "merge".into());

            let requests = requests.lock().unwrap();
            let request = requests
                .iter()
                .find(|request| request["method"] == "agent.preview")
                .unwrap();
            assert_eq!(request["params"]["modes"]["claude"], "rebuild");
            assert_eq!(request["params"]["modes"]["opencode"], "merge");
            assert!(request["params"].get("api_key").is_none());
            drop(requests);
            assert_eq!(
                flows.lock().await[&flow_id].modes,
                Some(HashMap::from([
                    ("claude".into(), "rebuild".into()),
                    ("opencode".into(), "merge".into())
                ]))
            );
        });
    }

    #[test]
    fn agent_preview_rejects_malformed_modes_without_mutating_bound_flow() {
        tauri::async_runtime::block_on(async {
            let (manager, requests) = fake_client(vec![]);
            let flow_id = Uuid::new_v4().to_string();
            let bound = HashMap::from([
                ("claude".into(), "merge".into()),
                ("opencode".into(), "merge".into()),
            ]);
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(Some(bound.clone())),
            )])));
            let malformed = [
                None,
                Some(HashMap::from([("claude".into(), "merge".into())])),
                Some(HashMap::from([
                    ("claude".into(), "merge".into()),
                    ("opencode".into(), "merge".into()),
                    ("codex".into(), "merge".into()),
                ])),
                Some(HashMap::from([
                    ("claude".into(), "replace".into()),
                    ("opencode".into(), "merge".into()),
                ])),
            ];

            for modes in malformed {
                let error = agent_preview_command(
                    AgentConfigRequest {
                        agents: vec!["claude".into(), "opencode".into()],
                        flow_id: flow_id.clone(),
                        catalog_token: "catalog".into(),
                        model_config: mixed_model_config(),
                        selected_models: None,
                        modes,
                        dsh: None,
                    },
                    &manager,
                    &flows,
                )
                .await
                .unwrap_err();
                assert_eq!(error.code, "INVALID_PARAMS");
            }
            assert!(requests
                .lock()
                .unwrap()
                .iter()
                .all(|request| request["method"] != "agent.preview"));
            assert_eq!(flows.lock().await[&flow_id].modes, Some(bound));
        });
    }

    #[test]
    fn agent_preview_manager_failure_does_not_replace_bound_modes() {
        tauri::async_runtime::block_on(async {
            let failed = serde_json::to_vec(&json!({"id":"desktop-1","error":{
                "code":"PREVIEW_FAILED", "message":"preview failed"
            }}))
            .unwrap();
            let (manager, _) = fake_client(vec![failed]);
            let flow_id = Uuid::new_v4().to_string();
            let bound = HashMap::from([
                ("claude".into(), "merge".into()),
                ("opencode".into(), "merge".into()),
            ]);
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(Some(bound.clone())),
            )])));

            let error = agent_preview_command(
                AgentConfigRequest {
                    agents: vec!["claude".into(), "opencode".into()],
                    flow_id: flow_id.clone(),
                    catalog_token: "catalog".into(),
                    model_config: mixed_model_config(),
                    selected_models: None,
                    modes: Some(HashMap::from([
                        ("claude".into(), "rebuild".into()),
                        ("opencode".into(), "merge".into()),
                    ])),
                    dsh: None,
                },
                &manager,
                &flows,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "PREVIEW_FAILED");
            assert_eq!(flows.lock().await[&flow_id].modes, Some(bound));
        });
    }

    #[test]
    fn agent_render_rejects_modes_and_write_request_rejects_caller_modes() {
        tauri::async_runtime::block_on(async {
            let (manager, requests) = fake_client(vec![]);
            let flow_id = Uuid::new_v4().to_string();
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(None),
            )])));
            let error = agent_render_command(
                AgentConfigRequest {
                    agents: vec!["claude".into(), "opencode".into()],
                    flow_id,
                    catalog_token: "catalog".into(),
                    model_config: mixed_model_config(),
                    selected_models: None,
                    modes: Some(HashMap::from([
                        ("claude".into(), "merge".into()),
                        ("opencode".into(), "merge".into()),
                    ])),
                    dsh: None,
                },
                &manager,
                &flows,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "INVALID_PARAMS");
            assert!(requests
                .lock()
                .unwrap()
                .iter()
                .all(|request| request["method"] != "agent.render"));
        });

        let request = json!({
            "agents":["claude", "opencode"],
            "flow_id":Uuid::new_v4().to_string(),
            "catalog_token":"catalog",
            "model_config":serde_json::to_value(mixed_model_config()).unwrap(),
            "revision_token":"revision",
            "approve_managed_overwrite":false,
            "approve_codex_auth_change":false,
            "approve_rebuild":["claude"],
            "modes":{"claude":"merge", "opencode":"merge"}
        });
        assert!(serde_json::from_value::<AgentWriteRequest>(request).is_err());
    }

    #[test]
    fn agent_write_forwards_only_bound_modes_and_exact_rebuild_approval() {
        tauri::async_runtime::block_on(async {
            let response = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "transaction_id":"transaction",
                "agents":[],
                "state_change":null,
                "state_backup":null
            }}))
            .unwrap();
            let (manager, requests) = fake_client(vec![response]);
            let (_credential_dir, credentials) =
                configured_credentials("write-forward", "flow-secret").await;
            let flow_id = Uuid::new_v4().to_string();
            let bound = HashMap::from([
                ("claude".into(), "rebuild".into()),
                ("opencode".into(), "merge".into()),
            ]);
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(Some(bound.clone())),
            )])));

            agent_write_command(
                write_request(flow_id.clone(), vec!["claude".into()]),
                &manager,
                &flows,
                &credentials,
            )
            .await
            .unwrap();

            let requests = requests.lock().unwrap();
            let request = requests
                .iter()
                .find(|request| request["method"] == "agent.write")
                .unwrap();
            assert_eq!(request["params"]["modes"], json!(bound));
            assert_eq!(request["params"]["approve_rebuild"], json!(["claude"]));
            assert_eq!(request["params"]["api_key"], "flow-secret");
            assert!(!flows.lock().await.contains_key(&flow_id));
        });
    }

    #[test]
    fn agent_write_rejects_malformed_or_non_exact_rebuild_approvals() {
        tauri::async_runtime::block_on(async {
            let (manager, requests) = fake_client(vec![]);
            let (_credential_dir, credentials) = test_credentials("write-invalid-approval");
            let flow_id = Uuid::new_v4().to_string();
            let bound = HashMap::from([
                ("claude".into(), "rebuild".into()),
                ("opencode".into(), "merge".into()),
            ]);
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(Some(bound.clone())),
            )])));

            for approval in [
                vec![],
                vec!["claude".into(), "claude".into()],
                vec!["opencode".into()],
                vec!["claude".into(), "opencode".into()],
            ] {
                let error = agent_write_command(
                    write_request(flow_id.clone(), approval),
                    &manager,
                    &flows,
                    &credentials,
                )
                .await
                .unwrap_err();
                assert_eq!(error.code, "INVALID_PARAMS");
            }
            assert!(requests
                .lock()
                .unwrap()
                .iter()
                .all(|request| request["method"] != "agent.write"));
            assert_eq!(flows.lock().await[&flow_id].modes, Some(bound));
        });
    }

    #[test]
    fn agent_write_preview_stale_retains_complete_bound_flow() {
        tauri::async_runtime::block_on(async {
            let stale = serde_json::to_vec(&json!({"id":"desktop-1","error":{
                "code":"PREVIEW_STALE", "message":"preview is stale"
            }}))
            .unwrap();
            let (manager, _) = fake_client(vec![stale]);
            let (_credential_dir, credentials) =
                configured_credentials("write-stale", "flow-secret").await;
            let flow_id = Uuid::new_v4().to_string();
            let bound = HashMap::from([
                ("claude".into(), "rebuild".into()),
                ("opencode".into(), "merge".into()),
            ]);
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                mixed_flow(Some(bound.clone())),
            )])));

            let error = agent_write_command(
                write_request(flow_id.clone(), vec!["claude".into()]),
                &manager,
                &flows,
                &credentials,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "PREVIEW_STALE");
            let flows = flows.lock().await;
            let flow = flows.get(&flow_id).unwrap();
            assert_eq!(flow.modes, Some(bound));
        });
    }

    #[test]
    fn discovery_destroys_secret_flow_on_malformed_and_schema_invalid_responses() {
        tauri::async_runtime::block_on(async {
            for response in [
                b"not-json".to_vec(),
                serde_json::to_vec(&json!({"id":"desktop-1","result":{"lines":[]}})).unwrap(),
            ] {
                let recovery_status =
                    serde_json::to_vec(&json!({"id":"desktop-2","result":{"state":"absent"}}))
                        .unwrap();
                let (manager, _) = fake_client(vec![response, recovery_status]);
                let flows = Arc::new(Mutex::new(HashMap::new()));
                let (_credential_dir, credentials) =
                    configured_credentials("discovery-malformed", "terminal-path-secret").await;
                let error = agent_models_command(
                    AgentModelsRequest {
                        agents: vec!["claude".into()],
                    },
                    &manager,
                    flows.clone(),
                    &credentials,
                )
                .await
                .unwrap_err();
                assert_eq!(error.code, "INVALID_RESPONSE");
                tokio::task::yield_now().await;
                assert!(flows.lock().await.is_empty());
            }
        });
    }

    #[test]
    fn cancelled_discovery_destroys_secret_flow() {
        tauri::async_runtime::block_on(async {
            let (manager, requests) = fake_client(vec![b"delay".to_vec()]);
            let flows = Arc::new(Mutex::new(HashMap::new()));
            let (_credential_dir, credentials) =
                configured_credentials("discovery-cancel", "cancelled-secret").await;
            let task_flows = flows.clone();
            let task_credentials = credentials.clone();
            let task = tauri::async_runtime::spawn(async move {
                agent_models_command(
                    AgentModelsRequest {
                        agents: vec!["claude".into()],
                    },
                    &manager,
                    task_flows,
                    &task_credentials,
                )
                .await
            });
            for _ in 0..100 {
                if requests
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|request| request["method"] == "agent.models")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            task.abort();
            let _ = task.await;
            for _ in 0..100 {
                if flows.lock().await.is_empty() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("cancelled discovery retained flow state");
        });
    }

    #[test]
    fn malformed_write_is_terminal_and_destroys_secret_flow() {
        tauri::async_runtime::block_on(async {
            let recovery_status =
                serde_json::to_vec(&json!({"id":"desktop-2","result":{"state":"absent"}})).unwrap();
            let (manager, _) = fake_client(vec![b"not-json".to_vec(), recovery_status]);
            let (_credential_dir, credentials) =
                configured_credentials("write-malformed", "write-secret").await;
            let flow_id = Uuid::new_v4().to_string();
            let flows = Arc::new(Mutex::new(HashMap::from([(
                flow_id.clone(),
                ModelFlow {
                    agents: vec!["claude".into()],
                    models: vec!["m1".into()],
                    catalog_token: "catalog".into(),
                    modes: Some(HashMap::from([("claude".into(), "merge".into())])),
                    write_in_flight: false,
                },
            )])));
            let error = agent_write_command(
                AgentWriteRequest {
                    agents: vec!["claude".into()],
                    flow_id,
                    catalog_token: "catalog".into(),
                    model_config: minimal_model_config(),
                    selected_models: None,
                    revision_token: "revision".into(),
                    approve_managed_overwrite: false,
                    approve_codex_auth_change: false,
                    approve_rebuild: vec![],
                    dsh: None,
                },
                &manager,
                &flows,
                &credentials,
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, "INVALID_RESPONSE");
            assert!(flows.lock().await.is_empty());
        });
    }

    #[test]
    fn stale_write_does_not_restore_a_flow_destroyed_while_in_flight() {
        tauri::async_runtime::block_on(async {
            let flow_id = Uuid::new_v4().to_string();
            let mut flow = mixed_flow(Some(HashMap::from([("claude".into(), "merge".into())])));
            flow.write_in_flight = true;
            let flows = Arc::new(Mutex::new(HashMap::from([(flow_id.clone(), flow.clone())])));

            flows.lock().await.remove(&flow_id);
            finish_model_flow_write(&flows, &flow_id, &flow, true).await;

            assert!(!flows.lock().await.contains_key(&flow_id));
        });
    }

    fn minimal_model_config() -> ModelConfig {
        serde_json::from_value(json!({"version":1,"claude":{"primary":{"model":"m1"},"haiku":{"inherit_primary":true},"sonnet":{"inherit_primary":true},"opus":{"inherit_primary":true}}})).unwrap()
    }

    fn forceable_inspection_response(id: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"id":id,"result":{
            "pid":4242,
            "verification_mode":"windows_pid_only",
            "listen_addr":"127.0.0.1:19099",
            "recovery":{"action":"force_terminate"},
            "confirmation_token":"opaque-token",
            "expires_at":"2099-07-25T00:00:30Z"
        }}))
        .unwrap()
    }

    fn termination_response(id: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"id":id,"result":{
            "termination":"process_terminated", "port_state":"released"
        }}))
        .unwrap()
    }

    #[test]
    fn force_termination_requires_and_consumes_the_inspected_token() {
        tauri::async_runtime::block_on(async {
            let (manager, writes) = fake_client(vec![
                forceable_inspection_response("desktop-1"),
                termination_response("desktop-2"),
            ]);
            let scheduler = PollScheduler::new(manager.clone());
            let pending = Arc::new(Mutex::new(None));
            let inspection =
                inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                    .await
                    .unwrap();
            let generation_before_force = scheduler.status_generation();

            let mismatch = force_terminate_occupant_command(
                ForceTerminateOccupantRequest {
                    confirmation_token: "wrong-token".to_owned(),
                },
                &manager,
                &scheduler,
                &pending,
            )
            .await
            .unwrap_err();
            assert_eq!(mismatch.code, "INVALID_PARAMS");

            let result = force_terminate_occupant_command(
                ForceTerminateOccupantRequest {
                    confirmation_token: inspection.confirmation_token.unwrap(),
                },
                &manager,
                &scheduler,
                &pending,
            )
            .await
            .unwrap();
            assert!(scheduler.status_generation() > generation_before_force);
            assert_eq!(
                result.termination,
                crate::types::OccupantTermination::ProcessTerminated
            );
            assert!(pending.lock().await.is_none());
            assert_eq!(scheduler.snapshot().await.release_observation, None);

            let replay = force_terminate_occupant_command(
                ForceTerminateOccupantRequest {
                    confirmation_token: "opaque-token".to_owned(),
                },
                &manager,
                &scheduler,
                &pending,
            )
            .await
            .unwrap_err();
            assert_eq!(replay.code, "INVALID_PARAMS");

            let writes = writes.lock().unwrap();
            let requests = writes
                .iter()
                .filter(|request| request["method"] == "router.force_terminate_occupant")
                .collect::<Vec<_>>();
            assert_eq!(requests.len(), 1);
            assert_eq!(
                requests[0]["params"],
                json!({ "confirmation_token": "opaque-token" })
            );
            assert!(requests[0]["params"].get("pid").is_none());
            assert!(writes
                .iter()
                .all(|request| request["method"] != "router.start"));
        });
    }

    #[test]
    fn blocked_or_failed_inspection_clears_pending_force_target() {
        tauri::async_runtime::block_on(async {
            let blocked = serde_json::to_vec(&json!({"id":"desktop-2","result":{
                "pid":9,
                "verification_mode":"windows_pid_only",
                "listen_addr":"127.0.0.1:19099",
                "recovery":{"action":"unavailable","reason":"identity_unavailable"}
            }}))
            .unwrap();
            let (manager, _) = fake_client(vec![
                forceable_inspection_response("desktop-1"),
                blocked,
                b"not-json".to_vec(),
            ]);
            let pending = Arc::new(Mutex::new(None));

            inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                .await
                .unwrap();
            assert!(pending.lock().await.is_some());
            inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                .await
                .unwrap();
            assert!(pending.lock().await.is_none());

            *pending.lock().await = Some(PendingOccupant {
                confirmation_token: Zeroizing::new("stale".into()),
                manager_session_epoch: manager.session_epoch(),
                expires_at: "2099-07-25T00:00:30Z".parse::<DateTime<Utc>>().unwrap(),
            });
            assert!(inspect_occupant_command(
                &manager,
                &pending,
                crate::manager_core::DEFAULT_LISTEN
            )
            .await
            .is_err());
            assert!(pending.lock().await.is_none());
        });
    }

    #[test]
    fn invalid_termination_result_consumes_target_without_beginning_observation() {
        tauri::async_runtime::block_on(async {
            let invalid = serde_json::to_vec(&json!({"id":"desktop-2","result":{
                "termination":"process_terminated", "port_state":"occupied"
            }}))
            .unwrap();
            let (manager, _) =
                fake_client(vec![forceable_inspection_response("desktop-1"), invalid]);
            let scheduler = PollScheduler::new(manager.clone());
            let pending = Arc::new(Mutex::new(None));
            inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                .await
                .unwrap();
            let generation_before_force = scheduler.status_generation();

            let error = force_terminate_occupant_command(
                ForceTerminateOccupantRequest {
                    confirmation_token: "opaque-token".into(),
                },
                &manager,
                &scheduler,
                &pending,
            )
            .await
            .unwrap_err();

            assert_eq!(error.code, "INVALID_RESPONSE");
            assert!(scheduler.status_generation() > generation_before_force);
            assert!(pending.lock().await.is_none());
            assert_eq!(scheduler.snapshot().await.release_observation, None);
        });
    }

    #[test]
    fn expired_or_stale_session_pending_target_is_consumed_locally() {
        tauri::async_runtime::block_on(async {
            for stale_epoch in [false, true] {
                let (manager, writes) =
                    fake_client(vec![forceable_inspection_response("desktop-1")]);
                let scheduler = PollScheduler::new(manager.clone());
                let pending = Arc::new(Mutex::new(None));
                inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                    .await
                    .unwrap();
                if stale_epoch {
                    manager.invalidate_session_for_test();
                }
                let now = if stale_epoch {
                    "2099-07-24T00:00:00Z"
                } else {
                    "2099-07-25T00:00:30Z"
                }
                .parse::<DateTime<Utc>>()
                .unwrap();

                let error = force_terminate_occupant_command_at(
                    ForceTerminateOccupantRequest {
                        confirmation_token: "opaque-token".into(),
                    },
                    &manager,
                    &scheduler,
                    &pending,
                    now,
                )
                .await
                .unwrap_err();

                assert_eq!(error.code, "INVALID_PARAMS");
                assert!(pending.lock().await.is_none());
                assert!(writes
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|request| request["method"] != "router.force_terminate_occupant"));
            }
        });
    }

    #[test]
    fn inprocess_manager_serves_existing_command_helpers() {
        tauri::async_runtime::block_on(async {
            let manager =
                ManagerClient::new(Arc::new(crate::manager_core::InProcessFactory::fixture()));
            let detect = agent_detect_command(&manager).await.unwrap();
            assert_eq!(detect.agents.len(), 3);
            assert!(detect.agents.iter().all(|agent| !agent.exists));

            let pending = Arc::new(Mutex::new(None));
            let occupant =
                inspect_occupant_command(&manager, &pending, crate::manager_core::DEFAULT_LISTEN)
                    .await
                    .unwrap_err();
            assert_eq!(occupant.code, "OCCUPANT_NOT_FOUND");
            assert!(pending.lock().await.is_none());

            let (_dir, credentials) =
                configured_credentials("inprocess-usage", "sk-fixture-not-logged").await;
            let usage = apikey_usage_command(
                APIKeyUsageRequest {
                    period: "7d".into(),
                },
                &manager,
                &credentials,
            )
            .await
            .unwrap_err();
            assert_eq!(usage.code, "USAGE_UNAVAILABLE");
            assert_eq!(usage.message, "usage is unavailable");
        });
    }

    fn start_failed_status(id: &str, refusal: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"id":id,"result":{
            "state":"start_failed",
            "owner":"desktop",
            "last_error":"stage=process_launch code=ROUTER_START_FAILED os_error=10013",
            "recent_logs":[format!("reason=listen_failed listen_refusal={refusal}")]
        }}))
        .unwrap()
    }

    fn occupant_not_found(id: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"id":id,"error":{
            "code":"OCCUPANT_NOT_FOUND",
            "message":"port occupant was not found"
        }}))
        .unwrap()
    }

    #[test]
    fn listen_override_gate_requires_reserved_failure_and_no_occupant() {
        tauri::async_runtime::block_on(async {
            let (manager, _) = fake_client(vec![
                start_failed_status("desktop-1", "access_denied"),
                occupant_not_found("desktop-2"),
            ]);
            require_listen_override_gate(&manager).await.unwrap();

            let (manager, _) =
                fake_client(vec![start_failed_status("desktop-1", "address_in_use")]);
            assert_eq!(
                require_listen_override_gate(&manager)
                    .await
                    .unwrap_err()
                    .code,
                "LISTEN_OVERRIDE_UNAVAILABLE"
            );

            let occupied = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "state":"unknown_occupant"
            }}))
            .unwrap();
            let (manager, _) = fake_client(vec![occupied]);
            assert_eq!(
                require_listen_override_gate(&manager)
                    .await
                    .unwrap_err()
                    .code,
                "LISTEN_OVERRIDE_UNAVAILABLE"
            );

            let (manager, _) = fake_client(vec![
                start_failed_status("desktop-1", "access_denied"),
                forceable_inspection_response("desktop-2"),
            ]);
            assert_eq!(
                require_listen_override_gate(&manager)
                    .await
                    .unwrap_err()
                    .code,
                "LISTEN_OVERRIDE_UNAVAILABLE"
            );

            let probe = serde_json::to_vec(&json!({"id":"desktop-1","result":{
                "state":"start_failed",
                "recent_logs":["reason=upstream_probe_failed"]
            }}))
            .unwrap();
            let (manager, _) = fake_client(vec![probe]);
            assert_eq!(
                require_listen_override_gate(&manager)
                    .await
                    .unwrap_err()
                    .code,
                "LISTEN_OVERRIDE_UNAVAILABLE"
            );
        });
    }

    #[test]
    fn commit_listen_override_prepares_restart_before_writing() {
        let dir =
            std::env::temp_dir().join(format!("mtls-listen-commit-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let lifecycle = LifecycleState::default();
        lifecycle.set_draft_dirty(true);

        let blocked = tauri::async_runtime::block_on(async {
            lifecycle
                .run_operation(async {
                    commit_listen_override(&lifecycle, &dir, Some("127.0.0.1:19100"))
                })
                .await
                .unwrap()
                .value
        });
        assert_eq!(blocked.unwrap_err().code, "LISTEN_OVERRIDE_RESTART_BLOCKED");
        assert!(!listen_override::override_path(&dir).exists());
        assert!(lifecycle.draft_dirty());

        let stored = commit_listen_override(&lifecycle, &dir, Some("127.0.0.1:19100")).unwrap();
        assert_eq!(stored.listen_addr, "127.0.0.1:19100");
        assert!(stored.overridden);
        assert!(lifecycle.is_exiting());
        assert_eq!(listen_override::load_configured(&dir).unwrap(), stored);
    }

    #[test]
    fn commit_listen_override_rolls_lifecycle_back_when_write_fails() {
        let dir = std::env::temp_dir().join(format!(
            "mtls-listen-commit-fail-{}",
            Uuid::new_v4().simple()
        ));
        std::fs::write(&dir, b"not-a-directory").unwrap();
        let lifecycle = LifecycleState::default();
        lifecycle.set_draft_dirty(true);

        assert_eq!(
            commit_listen_override(&lifecycle, &dir, Some("127.0.0.1:19100"))
                .unwrap_err()
                .code,
            "LISTEN_OVERRIDE_INVALID"
        );
        assert!(!lifecycle.is_exiting());
        assert!(lifecycle.draft_dirty());
        assert_eq!(
            lifecycle.request_quit(true),
            QuitAction::RequestConfirmation
        );
    }

    #[test]
    fn occupant_inspection_does_not_arm_token_when_listen_mismatches() {
        tauri::async_runtime::block_on(async {
            let (manager, _) = fake_client(vec![forceable_inspection_response("desktop-1")]);
            let pending = Arc::new(Mutex::new(None));
            let error = inspect_occupant_command(&manager, &pending, "127.0.0.1:19100")
                .await
                .unwrap_err();
            assert_eq!(error.code, "INVALID_RESPONSE");
            assert!(pending.lock().await.is_none());
        });
    }

    #[test]
    fn manager_failure_summary_is_bounded_and_included_once() {
        let failure = ManagerFailure {
            stage: "handshake".to_owned(),
            code: "MANAGER_INIT_FAILED".to_owned(),
        };
        let mut summary = "界".repeat(MAX_DIAGNOSTICS_SUMMARY_BYTES);
        append_manager_failure(&mut summary, &failure);
        assert!(summary.len() <= MAX_DIAGNOSTICS_SUMMARY_BYTES);
        assert!(summary.contains("manager recent_failure stage=handshake code=MANAGER_INIT_FAILED"));
        let once = summary.clone();
        append_manager_failure(&mut summary, &failure);
        assert_eq!(summary, once);
    }
}

mod app_log;
mod autostart;
mod commands;
mod credential;
mod diagnostic_snapshot;
mod error;
mod identity_commands;
mod image_workbench;
mod installation;
mod lifecycle;
mod listen_override;
mod manager;
mod manager_core;
mod manager_diagnostics;
mod model_config;
mod orchestration;
mod paths;
mod port_recovery;
mod protocol;
mod redaction;
mod router_core;
mod runtime;
mod scheduler;
mod support_bundle;
mod tray;
mod types;
mod updater;
#[cfg(windows)]
mod windows_security;

use commands::AppState;
use credential::{CredentialError, CredentialStore};
use manager::ManagerClient;
use manager_core::production_factory;
use scheduler::PollScheduler;
use std::sync::Arc;
use tauri::{Emitter, Manager, WindowEvent};

const POLL_SNAPSHOT_EVENT: &str = "router-poll-snapshot";

fn load_credentials(path: std::path::PathBuf) -> Arc<CredentialStore> {
    let credentials = Arc::new(CredentialStore::new(path));
    if let Err(CredentialError::InvalidFormat(_)) =
        tauri::async_runtime::block_on(credentials.read_summary())
    {
        eprintln!("CodeasierRouter: removing malformed credential file");
        let _ = tauri::async_runtime::block_on(credentials.delete());
    }
    credentials
}

/// Builds the in-process manager client for this desktop session. There is
/// no sidecar to resolve, hash, or spawn; the only startup failures are local
/// paths, installation metadata, and process identity.
fn embedded_manager(data_dir: &str) -> ManagerClient {
    let ownership = match installation::load_or_create(data_dir) {
        Ok(ownership) => ownership,
        Err(error) => return ManagerClient::failed(error),
    };
    match runtime::production_runtime(
        uuid::Uuid::new_v4().to_string(),
        &ownership,
        std::path::Path::new(data_dir),
    ) {
        Ok(runtime) => {
            let backend = runtime.backend.clone();
            ManagerClient::new(Arc::new(production_factory(runtime))).with_router_trust(move || {
                Some((backend.upstream_auth()?, backend.trusted_discovery()))
            })
        }
        Err(error) => ManagerClient::failed(error),
    }
}

/// Packaging check: the embedded manager must answer `manager.info` with the
/// identity this desktop build was compiled with. Uses a throwaway data
/// directory so no user state is touched.
pub fn verify_manager_handshake() -> Result<(), String> {
    let data_dir =
        std::env::temp_dir().join(format!("mtls-router-handshake-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&data_dir)
        .map_err(|_| "cannot create verification directory".to_owned())?;
    let result = (|| {
        let manager = embedded_manager(&data_dir.to_string_lossy());
        let info: types::ManagerInfo = tauri::async_runtime::block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(3),
                manager.call("manager.info", serde_json::json!({})),
            )
            .await
            .map_err(|_| "embedded manager handshake timed out".to_owned())?
            .map_err(|error| error.to_string())
        })?;
        manager::validate_handshake(&info).map_err(|error| error.to_string())
    })();
    let _ = std::fs::remove_dir_all(data_dir);
    result
}

fn build_app() -> tauri::Result<tauri::App<tauri::Wry>> {
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(autostart::plugin());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            app_log::record(app_log::Fields {
                level: "info",
                event: "app.instance_activated",
                component: "lifecycle",
                outcome: "success",
                code: None,
                stage: Some("single_instance"),
                duration_ms: None,
                detail: &[],
                durable: false,
            });
            tray::show_main_window(app);
        }));
    }

    builder
        .register_uri_scheme_protocol("image-asset", |ctx, request| {
            let state = ctx.app_handle().try_state::<AppState>();
            let Some(state) = state else {
                return image_workbench::not_found();
            };
            let uri = request.uri().to_string();
            match image_workbench::asset_id_from_uri(&uri) {
                Ok(id) => match state.workbench.store().read_asset(&id) {
                    Ok((meta, bytes)) => {
                        let mime = match meta.format.as_str() {
                            "jpg" | "jpeg" => "image/jpeg",
                            "webp" => "image/webp",
                            _ => "image/png",
                        };
                        image_workbench::serve_asset_response(mime, bytes)
                    }
                    Err(_) => image_workbench::not_found(),
                },
                Err(_) => image_workbench::not_found(),
            }
        })
        .setup(|app| {
            let paths = paths::resolve()?;
            app_log::install(std::path::Path::new(&paths.log_directory));
            app_log::record(app_log::Fields {
                level: "info",
                event: "app.starting",
                component: "lifecycle",
                outcome: "success",
                code: None,
                stage: Some("startup"),
                duration_ms: None,
                detail: &[],
                durable: true,
            });
            let credentials = load_credentials(std::path::PathBuf::from(&paths.credentials_path));
            let manager = embedded_manager(&paths.data_dir);
            if let Ok(auth) = runtime::auth_client(std::path::Path::new(&paths.data_dir)) {
                tauri::async_runtime::spawn(async move {
                    let (_hold, stop) = tokio::sync::watch::channel(false);
                    auth.run_maintenance(stop).await;
                });
            }
            let diagnostics = diagnostic_snapshot::DiagnosticStore::with_recorded_state(
                paths::last_diagnostics_path(&paths.data_dir),
                Some(paths::desktop_state_path(&paths.data_dir)),
            );
            let observer_app = app.handle().clone();
            let observer_diagnostics = diagnostics.clone();
            let observer_manager = manager.clone();
            let scheduler = PollScheduler::with_observer(manager.clone(), move |snapshot| {
                let failure = observer_manager.last_diagnostic();
                observer_diagnostics.capture_and_persist(
                    &snapshot,
                    failure
                        .as_ref()
                        .map(|value| (value.stage.as_str(), value.code.as_str())),
                );
                if snapshot.status.is_some() || snapshot.status_error.is_some() {
                    tray::update_poll_snapshot(&observer_app, &snapshot);
                }
                let _ = observer_app.emit(POLL_SNAPSHOT_EVENT, snapshot);
            });
            let lifecycle = Arc::new(lifecycle::LifecycleState::default());
            autostart::initialize_default(app);
            tray::setup(
                app,
                manager.clone(),
                scheduler.clone(),
                &paths.log_directory,
                lifecycle.clone(),
            )?;
            let workbench = std::sync::Arc::new(
                image_workbench::Workbench::open(image_workbench::WorkbenchPaths::from_data_dir(
                    &paths.data_dir,
                ))
                .map_err(|error| error.to_string())?,
            );
            app.manage(AppState {
                manager: manager.clone(),
                scheduler: scheduler.clone(),
                paths,
                model_flows: Default::default(),
                pending_occupant: Default::default(),
                credentials,
                lifecycle: lifecycle.clone(),
                diagnostics,
                workbench,
            });
            scheduler.start();
            app_log::record(app_log::Fields {
                level: "info",
                event: "app.ready",
                component: "lifecycle",
                outcome: "success",
                code: None,
                stage: Some("startup"),
                duration_ms: None,
                detail: &[],
                durable: true,
            });
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let Some(output) = lifecycle
                    .run_operation(orchestration::first_launch(&manager, &scheduler))
                    .await
                else {
                    return;
                };
                if let Ok(status) = output.value {
                    tray::update_status(&app_handle, &status.into());
                }
                if output.quit_action == lifecycle::QuitAction::ExecuteQuit {
                    tray::execute_quit(app_handle);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            tray::handle_window_event(window, event);
            match event {
                WindowEvent::Focused(true) => {
                    if window.label() == "main" {
                        app_log::record(app_log::Fields {
                            level: "info",
                            event: "app.window_shown",
                            component: "lifecycle",
                            outcome: "success",
                            code: None,
                            stage: Some("window"),
                            duration_ms: None,
                            detail: &[],
                            durable: false,
                        });
                    }
                    window.state::<AppState>().scheduler.set_visible(true);
                    if window.label() == "main" {
                        let _ = tray::emit_main_window_event(
                            window.app_handle(),
                            tray::MainWindowEvent::Focused,
                        );
                    }
                }
                WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                    if window.label() == "main" {
                        app_log::record(app_log::Fields {
                            level: "info",
                            event: "app.window_hidden",
                            component: "lifecycle",
                            outcome: "success",
                            code: None,
                            stage: Some("window"),
                            duration_ms: None,
                            detail: &[],
                            durable: false,
                        });
                    }
                    window.state::<AppState>().scheduler.set_visible(false);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            identity_commands::identity_status,
            identity_commands::identity_connect,
            identity_commands::identity_renew,
            identity_commands::identity_disconnect,
            commands::router_status,
            commands::router_listen_config,
            commands::router_set_listen_override,
            commands::router_clear_listen_override,
            commands::router_start,
            commands::router_stop,
            commands::router_inspect_occupant,
            commands::router_force_terminate_occupant,
            commands::router_cancel_release_observation,
            commands::router_health,
            commands::poll_snapshot,
            commands::router_logs,
            commands::app_logs,
            commands::component_versions,
            updater::update_check,
            updater::update_install,
            commands::diagnostics_collect,
            commands::diagnostics_snapshot,
            commands::export_support_bundle,
            commands::open_github_releases,
            commands::open_log_location,
            commands::agent_detect,
            commands::agent_models,
            commands::agent_catalog_probe,
            commands::agent_render,
            commands::agent_preview,
            commands::agent_write,
            commands::agent_cleanup_preview,
            commands::agent_cleanup_write,
            commands::agent_model_flow_destroy,
            commands::agent_model_config_import,
            commands::agent_model_config_export,
            commands::get_credential,
            commands::save_credential,
            commands::delete_credential,
            commands::apikey_usage,
            autostart::autostart_get,
            autostart::autostart_set_immediate,
            autostart::prepare_for_uninstall,
            commands::desktop_paths,
            commands::window_visibility,
            commands::set_native_language,
            commands::set_agent_draft_dirty,
            commands::resolve_app_quit,
            image_workbench::ipc::workbench_readiness,
            image_workbench::ipc::workbench_refresh_catalogs,
            image_workbench::ipc::workbench_list,
            image_workbench::ipc::workbench_create,
            image_workbench::ipc::workbench_select,
            image_workbench::ipc::workbench_delete,
            image_workbench::ipc::workbench_set_options,
            image_workbench::ipc::workbench_pick_reference,
            image_workbench::ipc::workbench_import_bytes,
            image_workbench::ipc::workbench_quote_asset,
            image_workbench::ipc::workbench_send,
            image_workbench::ipc::workbench_regenerate,
            image_workbench::ipc::workbench_cancel,
            image_workbench::ipc::workbench_save_asset,
            image_workbench::ipc::workbench_rebuild,
        ])
        .build(tauri::generate_context!())
}

pub fn verify_app_startup() -> Result<(), String> {
    build_app()
        .map(drop)
        .map_err(|error| format!("application initialization failed: {error}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    build_app()
        .expect("error while building CodeasierRouter desktop")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                app_log::flush();
                let lifecycle = &app.state::<AppState>().lifecycle;
                app.state::<AppState>().workbench.interrupt_on_exit();
                if tray::should_prevent_exit(lifecycle) {
                    api.prevent_exit();
                    tray::request_quit(app.clone());
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_uses_image_asset_and_drops_unused_asset_scheme() {
        let config = include_str!("../tauri.conf.json");
        assert!(config.contains("image-asset:"));
        assert!(config.contains("http://image-asset.localhost"));
        assert!(!config.contains("asset: http://asset.localhost"));
    }

    #[test]
    fn frontend_capability_has_no_arbitrary_shell_file_or_opener_permission() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        assert_eq!(
            capability["permissions"],
            serde_json::json!(["core:default"])
        );
        let text = capability.to_string();
        assert!(!text.contains("shell:"));
        assert!(!text.contains("opener:"));
        assert!(!text.contains("fs:"));
        assert!(!text.contains("http:"));
        assert!(!text.contains("dialog:"));
    }

    #[test]
    fn bundle_declares_no_external_binaries_and_no_shell_plugin() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert!(
            config["bundle"].get("externalBin").is_none(),
            "desktop bundles must not ship Go sidecars"
        );
        let shell_plugin = ["tauri-plugin", "-shell"].concat();
        assert!(!include_str!("../Cargo.toml").contains(&shell_plugin));
        let spawn_markers = [
            ["tauri_plugin", "_shell"].concat(),
            [".side", "car("].concat(),
            ["std::process::", "Command"].concat(),
        ];
        for (name, source) in [
            ("manager.rs", include_str!("manager.rs")),
            ("runtime.rs", include_str!("runtime.rs")),
            ("session.rs", include_str!("manager_core/session.rs")),
            ("embedded.rs", include_str!("manager_core/embedded.rs")),
        ] {
            for marker in &spawn_markers {
                assert!(!source.contains(marker), "{name} contains {marker}");
            }
        }
    }

    #[test]
    fn embedded_manager_handshake_needs_no_sidecar_binaries() {
        let exe_dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        for name in ["mtls-router-manager", "mtls-router"] {
            assert!(
                !exe_dir.join(name).exists() && !exe_dir.join(format!("{name}.exe")).exists(),
                "test binary directory must not contain a Go sidecar"
            );
        }
        verify_manager_handshake().expect("in-process handshake");
    }

    #[test]
    fn malformed_credential_file_is_removed_during_startup() {
        let directory = std::env::temp_dir().join(format!(
            "mtls-router-startup-credential-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("credentials.json");
        std::fs::write(&path, b"{not-json").unwrap();

        let credentials = load_credentials(path.clone());

        assert!(!path.exists());
        assert!(matches!(
            tauri::async_runtime::block_on(credentials.read_summary()),
            Err(CredentialError::NotFound)
        ));
        let _ = std::fs::remove_dir_all(directory);
    }
}

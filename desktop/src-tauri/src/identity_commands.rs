use crate::{
    commands::AppState,
    error::{CommandError, Result},
    runtime,
};
use router_auth::{AuthSummary, NativeClient};
use serde::Serialize;
use std::path::Path;
use tauri_plugin_opener::OpenerExt;

fn client(state: &AppState) -> Result<NativeClient> {
    runtime::auth_client(Path::new(&state.paths.data_dir))
}
fn error(value: router_auth::AuthError) -> CommandError {
    CommandError::new(value.code(), "authentication operation could not complete")
}

#[derive(Serialize)]
pub struct AuthorizationSummary {
    verification_uri: String,
    short_code: String,
    browser_opened: bool,
}

#[tauri::command]
pub async fn identity_status(state: tauri::State<'_, AppState>) -> Result<AuthSummary> {
    client(&state)?.summary().await.map_err(error)
}
#[tauri::command]
pub async fn identity_connect(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<AuthorizationSummary> {
    let started = client(&state)?
        .begin("desktop", "CodeasierRouter Desktop")
        .await
        .map_err(error)?;
    let verification_uri = started
        .verification_uri
        .ok_or_else(|| error(router_auth::AuthError::Conflict))?;
    let short_code = started
        .short_code
        .ok_or_else(|| error(router_auth::AuthError::Conflict))?;
    let browser_opened = app
        .opener()
        .open_url(&verification_uri, None::<&str>)
        .is_ok();
    Ok(AuthorizationSummary {
        verification_uri,
        short_code,
        browser_opened,
    })
}
#[tauri::command]
pub async fn identity_renew(state: tauri::State<'_, AppState>) -> Result<AuthSummary> {
    client(&state)?.maintain().await.map_err(error)
}
#[tauri::command]
pub async fn identity_disconnect(state: tauri::State<'_, AppState>) -> Result<AuthSummary> {
    client(&state)?.logout().await.map_err(error)
}

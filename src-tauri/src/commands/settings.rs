use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::settings::{AppSettings, UpdateSettingsInput};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, ErrorPayload> {
    let service = Arc::clone(&state.settings_service);
    tauri::async_runtime::spawn_blocking(move || service.get_settings())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn get_logical_today(state: State<'_, AppState>) -> Result<String, ErrorPayload> {
    let service = Arc::clone(&state.settings_service);
    tauri::async_runtime::spawn_blocking(move || {
        service
            .logical_today()
            .map(|date| date.format("%Y-%m-%d").to_string())
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateSettingsInput,
) -> Result<AppSettings, ErrorPayload> {
    let service = Arc::clone(&state.settings_service);

    let updated = tauri::async_runtime::spawn_blocking(move || service.update_settings(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Settings],
    }
    .emit(&app);

    Ok(updated)
}

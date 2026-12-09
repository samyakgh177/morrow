use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::settings::{AppSettings, UpdateSettingsInput, validate_hh_mm};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, ErrorPayload> {
    let service = Arc::clone(&state.settings_service);
    tauri::async_runtime::spawn_blocking(move || service.get_settings())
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
    let clock = Arc::clone(&state.clock);

    let updated = tauri::async_runtime::spawn_blocking(move || service.update_settings(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    if let (Ok(tz), Ok(day_start)) = (
        updated.timezone.parse(),
        validate_hh_mm(&updated.day_start_time),
    ) {
        clock.update_config(tz, day_start);
    }

    let _ = DataChanged {
        domains: vec![DataDomain::Settings],
    }
    .emit(&app);

    Ok(updated)
}

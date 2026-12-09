use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::backup::{BackupMetadata, RestorePreflight, RestoreResult};
use crate::domain::error::{AppError, ErrorPayload};

#[tauri::command]
pub async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupMetadata>, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    tauri::async_runtime::spawn_blocking(move || service.list_backups())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn create_manual_backup(
    state: State<'_, AppState>,
) -> Result<BackupMetadata, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    tauri::async_runtime::spawn_blocking(move || service.create_manual_backup())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn verify_backup(
    state: State<'_, AppState>,
    backup_id: String,
) -> Result<BackupMetadata, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    tauri::async_runtime::spawn_blocking(move || service.verify_backup(&backup_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn get_restore_preflight(
    state: State<'_, AppState>,
    backup_id: String,
) -> Result<RestorePreflight, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    tauri::async_runtime::spawn_blocking(move || service.get_restore_preflight(&backup_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    backup_id: String,
) -> Result<RestoreResult, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    let result = tauri::async_runtime::spawn_blocking(move || service.restore_backup(&backup_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: DataDomain::all(),
    }
    .emit(&app);

    Ok(result)
}

#[tauri::command]
pub async fn run_scheduled_backup_if_due(
    state: State<'_, AppState>,
) -> Result<Option<BackupMetadata>, ErrorPayload> {
    let service = Arc::clone(&state.backup_service);
    tauri::async_runtime::spawn_blocking(move || service.run_scheduled_backup_if_due())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

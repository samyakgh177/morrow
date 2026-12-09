use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::rollover::RolloverSummary;
use crate::domain::task::TaskExecution;

fn emit_tasks_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Tasks],
    }
    .emit(app);
}

#[tauri::command]
pub async fn run_rollover(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RolloverSummary, ErrorPayload> {
    let service = Arc::clone(&state.rollover_service);
    let summary = tauri::async_runtime::spawn_blocking(move || service.run_rollover())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    if !summary.carried_over.is_empty() {
        emit_tasks_changed(&app);
    }
    Ok(summary)
}

#[tauri::command]
pub async fn list_pending_rollover_tasks(
    state: State<'_, AppState>,
) -> Result<Vec<TaskExecution>, ErrorPayload> {
    let service = Arc::clone(&state.rollover_service);
    tauri::async_runtime::spawn_blocking(move || service.list_pending_rollover_tasks())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn confirm_task_rollover(
    app: AppHandle,
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> Result<Vec<TaskExecution>, ErrorPayload> {
    let service = Arc::clone(&state.rollover_service);
    let carried =
        tauri::async_runtime::spawn_blocking(move || service.confirm_task_rollover(task_ids))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;

    if !carried.is_empty() {
        emit_tasks_changed(&app);
    }
    Ok(carried)
}

#[tauri::command]
pub async fn dismiss_task_rollover(
    app: AppHandle,
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> Result<Vec<TaskExecution>, ErrorPayload> {
    let service = Arc::clone(&state.rollover_service);
    let dismissed =
        tauri::async_runtime::spawn_blocking(move || service.dismiss_task_rollover(task_ids))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;

    if !dismissed.is_empty() {
        emit_tasks_changed(&app);
    }
    Ok(dismissed)
}

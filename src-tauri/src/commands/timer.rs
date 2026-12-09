use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::time_log::{
    ActiveTimerView, CreateManualTimeLogInput, SwitchTimerOutcome, TaskTimeLog, TaskTimeSummary,
    TimerStartOutcome, UpdateManualTimeLogInput,
};

fn emit_timer_changed(app: &AppHandle, include_tasks: bool) {
    let mut domains = vec![DataDomain::Timer];
    if include_tasks {
        domains.push(DataDomain::Tasks);
    }
    let _ = DataChanged { domains }.emit(app);
}

#[tauri::command]
pub async fn start_timer(
    app: AppHandle,
    state: State<'_, AppState>,
    task_execution_id: String,
    note: Option<String>,
) -> Result<TimerStartOutcome, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    let outcome =
        tauri::async_runtime::spawn_blocking(move || service.start_timer(&task_execution_id, note))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, outcome.task_status_changed);
    Ok(outcome)
}

#[tauri::command]
pub async fn stop_active_timer(
    app: AppHandle,
    state: State<'_, AppState>,
    note: Option<String>,
) -> Result<TaskTimeLog, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    let stopped = tauri::async_runtime::spawn_blocking(move || service.stop_active_timer(note))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, false);
    Ok(stopped)
}

#[tauri::command]
pub async fn switch_timer(
    app: AppHandle,
    state: State<'_, AppState>,
    target_task_execution_id: String,
    note_for_stopped: Option<String>,
) -> Result<SwitchTimerOutcome, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        service.switch_timer(&target_task_execution_id, note_for_stopped)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, outcome.task_status_changed);
    Ok(outcome)
}

#[tauri::command]
pub async fn get_active_timer(
    state: State<'_, AppState>,
) -> Result<Option<ActiveTimerView>, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    tauri::async_runtime::spawn_blocking(move || service.get_active_timer())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn create_manual_time_log(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateManualTimeLogInput,
) -> Result<TaskTimeLog, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    let created =
        tauri::async_runtime::spawn_blocking(move || service.create_manual_time_log(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, false);
    Ok(created)
}

#[tauri::command]
pub async fn update_manual_time_log(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateManualTimeLogInput,
) -> Result<TaskTimeLog, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.update_manual_time_log(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, false);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_manual_time_log(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.delete_manual_time_log(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_timer_changed(&app, false);
    Ok(())
}

#[tauri::command]
pub async fn list_task_time_logs(
    state: State<'_, AppState>,
    task_execution_id: String,
) -> Result<Vec<TaskTimeLog>, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    tauri::async_runtime::spawn_blocking(move || service.list_task_time_logs(&task_execution_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn get_task_time_summary(
    state: State<'_, AppState>,
    task_execution_id: String,
) -> Result<TaskTimeSummary, ErrorPayload> {
    let service = Arc::clone(&state.timer_service);
    tauri::async_runtime::spawn_blocking(move || service.get_task_time_summary(&task_execution_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

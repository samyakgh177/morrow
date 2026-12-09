use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::recurrence::{
    CreateRecurringTaskInput, OccurrenceStatusOutcome, RecurrenceEvaluationResult,
    RecurringSeriesView, RecurringTaskStatus, UpdateRecurringOccurrenceInput,
    UpdateRecurringSeriesInput,
};
use crate::domain::task::{TaskExecution, TaskStatus};

fn emit_recurrence_changed(app: &AppHandle, include_tasks: bool, include_timer: bool) {
    let mut domains = vec![DataDomain::Recurrence];
    if include_tasks {
        domains.push(DataDomain::Tasks);
    }
    if include_timer {
        domains.push(DataDomain::Timer);
    }
    let _ = DataChanged { domains }.emit(app);
}

#[tauri::command]
pub async fn create_recurring_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateRecurringTaskInput,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let created =
        tauri::async_runtime::spawn_blocking(move || service.create_recurring_task(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, false);
    Ok(created)
}

#[tauri::command]
pub async fn get_recurring_series(
    state: State<'_, AppState>,
    recurring_task_id: String,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    tauri::async_runtime::spawn_blocking(move || service.get_recurring_series(&recurring_task_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_recurring_series(
    state: State<'_, AppState>,
    include_deleted: Option<bool>,
    status_filter: Option<RecurringTaskStatus>,
) -> Result<Vec<RecurringSeriesView>, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.list_recurring_series(include_deleted.unwrap_or(false), status_filter)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_occurrences_for_series(
    state: State<'_, AppState>,
    recurring_task_id: String,
    include_deleted: Option<bool>,
) -> Result<Vec<TaskExecution>, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.list_occurrences_for_series(&recurring_task_id, include_deleted.unwrap_or(false))
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn evaluate_recurrence(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RecurrenceEvaluationResult, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let result = tauri::async_runtime::spawn_blocking(move || service.evaluate_and_generate())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    let tasks_changed =
        result.generated_count > 0 || result.auto_missed_count > 0 || result.auto_skipped_count > 0;
    if tasks_changed || result.stopped_active_timer {
        emit_recurrence_changed(&app, tasks_changed, result.stopped_active_timer);
    }
    Ok(result)
}

#[tauri::command]
pub async fn pause_recurring_series(
    app: AppHandle,
    state: State<'_, AppState>,
    recurring_task_id: String,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.pause_series(&recurring_task_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, false, false);
    Ok(updated)
}

#[tauri::command]
pub async fn resume_recurring_series(
    app: AppHandle,
    state: State<'_, AppState>,
    recurring_task_id: String,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.resume_series(&recurring_task_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, false);
    Ok(updated)
}

#[tauri::command]
pub async fn end_recurring_series(
    app: AppHandle,
    state: State<'_, AppState>,
    recurring_task_id: String,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.end_series(&recurring_task_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, false, false);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_recurring_series(
    app: AppHandle,
    state: State<'_, AppState>,
    recurring_task_id: String,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    tauri::async_runtime::spawn_blocking(move || service.delete_series(&recurring_task_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, false, false);
    Ok(())
}

#[tauri::command]
pub async fn set_recurring_occurrence_status(
    app: AppHandle,
    state: State<'_, AppState>,
    occurrence_id: String,
    status: TaskStatus,
) -> Result<OccurrenceStatusOutcome, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        service.set_occurrence_status(&occurrence_id, status)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, outcome.stopped_active_timer);
    Ok(outcome)
}

#[tauri::command]
pub async fn update_recurring_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateRecurringOccurrenceInput,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.update_occurrence(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, false);
    Ok(updated)
}

#[tauri::command]
pub async fn update_recurring_series(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateRecurringSeriesInput,
) -> Result<RecurringSeriesView, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_series(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, false);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_recurring_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    occurrence_id: String,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let stopped_timer =
        tauri::async_runtime::spawn_blocking(move || service.delete_occurrence(&occurrence_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, stopped_timer);
    Ok(())
}

#[tauri::command]
pub async fn restore_recurring_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    occurrence_id: String,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.recurrence_service);
    let restored =
        tauri::async_runtime::spawn_blocking(move || service.restore_occurrence(&occurrence_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_recurrence_changed(&app, true, false);
    Ok(restored)
}

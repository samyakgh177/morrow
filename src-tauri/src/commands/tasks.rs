use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::task::{
    CreateTaskInput, RescheduleTaskInput, TaskEvent, TaskExecution, TaskFilter, TaskStatus,
    UpdateTaskInput,
};

fn emit_tasks_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Tasks],
    }
    .emit(app);
}

fn emit_tasks_and_optional_timer(app: &AppHandle, stopped_timer: bool) {
    let mut domains = vec![DataDomain::Tasks];
    if stopped_timer {
        domains.push(DataDomain::Timer);
    }
    let _ = DataChanged { domains }.emit(app);
}

#[tauri::command]
pub async fn create_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateTaskInput,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn get_task(
    state: State<'_, AppState>,
    id: String,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    tauri::async_runtime::spawn_blocking(move || service.get_task(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_tasks(
    state: State<'_, AppState>,
    filter: TaskFilter,
) -> Result<Vec<TaskExecution>, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    tauri::async_runtime::spawn_blocking(move || service.list_tasks(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_task_events(
    state: State<'_, AppState>,
    task_id: String,
) -> Result<Vec<TaskEvent>, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    tauri::async_runtime::spawn_blocking(move || service.list_task_events(&task_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateTaskInput,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn set_task_status(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    status: TaskStatus,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let (updated, stopped_timer) = tauri::async_runtime::spawn_blocking(move || {
        service.set_task_status_with_timer_info(&id, status)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_tasks_and_optional_timer(&app, stopped_timer);
    Ok(updated)
}

#[tauri::command]
pub async fn reschedule_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: RescheduleTaskInput,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.reschedule_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let stopped_timer =
        tauri::async_runtime::spawn_blocking(move || service.delete_task_with_timer_info(&id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_tasks_and_optional_timer(&app, stopped_timer);
    Ok(())
}

#[tauri::command]
pub async fn restore_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let restored = tauri::async_runtime::spawn_blocking(move || service.restore_task(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn duplicate_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    let copy = tauri::async_runtime::spawn_blocking(move || service.duplicate_task(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(copy)
}

#[tauri::command]
pub async fn reorder_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.task_service);
    tauri::async_runtime::spawn_blocking(move || service.reorder_tasks(task_ids))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_tasks_changed(&app);
    Ok(())
}

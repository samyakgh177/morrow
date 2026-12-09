use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::ActivityEvent;
use crate::domain::calendar::{
    CalendarEvent, CalendarRangeQuery, CreateCalendarEventInput, UpdateCalendarEventInput,
};
use crate::domain::error::{AppError, ErrorPayload};

fn emit_calendar_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Calendar],
    }
    .emit(app);
}

#[tauri::command]
pub async fn create_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateCalendarEventInput,
) -> Result<CalendarEvent, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    let created =
        tauri::async_runtime::spawn_blocking(move || service.create_calendar_event(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_calendar_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn get_calendar_event(
    state: State<'_, AppState>,
    id: String,
) -> Result<CalendarEvent, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    tauri::async_runtime::spawn_blocking(move || service.get_calendar_event(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_calendar_events_in_range(
    state: State<'_, AppState>,
    query: CalendarRangeQuery,
) -> Result<Vec<CalendarEvent>, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    tauri::async_runtime::spawn_blocking(move || service.list_calendar_events_in_range(query))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateCalendarEventInput,
) -> Result<CalendarEvent, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.update_calendar_event(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_calendar_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<CalendarEvent, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_calendar_event(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_calendar_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<CalendarEvent, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_calendar_event(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_calendar_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn list_calendar_event_activity(
    state: State<'_, AppState>,
    event_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.calendar_service);
    tauri::async_runtime::spawn_blocking(move || service.list_calendar_event_activity(&event_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

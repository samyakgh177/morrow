use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::ActivityEvent;
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::inbox::{
    ConvertInboxToNoteInput, ConvertInboxToTaskInput, CreateInboxItemInput, InboxFilter,
    InboxItem, InboxToNoteResult, InboxToTaskResult, UpdateInboxItemInput,
};

fn emit_inbox_changed(app: &AppHandle, extra: Option<DataDomain>) {
    let mut domains = vec![DataDomain::Inbox];
    if let Some(domain) = extra {
        domains.push(domain);
    }
    let _ = DataChanged { domains }.emit(app);
}

#[tauri::command]
pub async fn capture_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateInboxItemInput,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let saved = tauri::async_runtime::spawn_blocking(move || service.capture_inbox_item(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(saved)
}

#[tauri::command]
pub async fn get_inbox_item(
    state: State<'_, AppState>,
    id: String,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    tauri::async_runtime::spawn_blocking(move || service.get_inbox_item(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_inbox_items(
    state: State<'_, AppState>,
    filter: InboxFilter,
) -> Result<Vec<InboxItem>, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    tauri::async_runtime::spawn_blocking(move || service.list_inbox_items(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_inbox_activity(
    state: State<'_, AppState>,
    inbox_item_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    tauri::async_runtime::spawn_blocking(move || service.list_inbox_activity(&inbox_item_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateInboxItemInput,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_inbox_item(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(updated)
}

#[tauri::command]
pub async fn archive_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let archived = tauri::async_runtime::spawn_blocking(move || service.archive_inbox_item(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(archived)
}

#[tauri::command]
pub async fn unarchive_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let unarchived =
        tauri::async_runtime::spawn_blocking(move || service.unarchive_inbox_item(&id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(unarchived)
}

#[tauri::command]
pub async fn delete_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    tauri::async_runtime::spawn_blocking(move || service.delete_inbox_item(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(())
}

#[tauri::command]
pub async fn restore_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<InboxItem, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let restored = tauri::async_runtime::spawn_blocking(move || service.restore_inbox_item(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, None);
    Ok(restored)
}

#[tauri::command]
pub async fn convert_inbox_to_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ConvertInboxToTaskInput,
) -> Result<InboxToTaskResult, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let res = tauri::async_runtime::spawn_blocking(move || service.convert_inbox_to_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, Some(DataDomain::Tasks));
    Ok(res)
}

#[tauri::command]
pub async fn convert_inbox_to_note(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ConvertInboxToNoteInput,
) -> Result<InboxToNoteResult, ErrorPayload> {
    let service = Arc::clone(&state.inbox_service);
    let res = tauri::async_runtime::spawn_blocking(move || service.convert_inbox_to_note(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_inbox_changed(&app, Some(DataDomain::Notes));
    Ok(res)
}

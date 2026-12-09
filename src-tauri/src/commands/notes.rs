use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::ActivityEvent;
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::note::{CreateNoteInput, Note, NoteFilter, UpdateNoteInput};

fn emit_notes_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Notes],
    }
    .emit(app);
}

#[tauri::command]
pub async fn create_note(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateNoteInput,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_note(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn get_note(state: State<'_, AppState>, id: String) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    tauri::async_runtime::spawn_blocking(move || service.get_note(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_notes(
    state: State<'_, AppState>,
    filter: NoteFilter,
) -> Result<Vec<Note>, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    tauri::async_runtime::spawn_blocking(move || service.list_notes(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_note_activity(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    tauri::async_runtime::spawn_blocking(move || service.list_note_activity(&note_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_note(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateNoteInput,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_note(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn set_note_pinned(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    is_pinned: bool,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.set_note_pinned(&id, is_pinned))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn archive_note(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let archived = tauri::async_runtime::spawn_blocking(move || service.archive_note(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(archived)
}

#[tauri::command]
pub async fn unarchive_note(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let unarchived = tauri::async_runtime::spawn_blocking(move || service.unarchive_note(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(unarchived)
}

#[tauri::command]
pub async fn delete_note(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    tauri::async_runtime::spawn_blocking(move || service.delete_note(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn restore_note(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.note_service);
    let restored = tauri::async_runtime::spawn_blocking(move || service.restore_note(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_notes_changed(&app);
    Ok(restored)
}

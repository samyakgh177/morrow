use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::journal::{CreateReviewNoteInput, DailyReview, UpsertDailyReviewInput};
use crate::domain::note::Note;

#[tauri::command]
pub async fn get_daily_review(
    state: State<'_, AppState>,
    review_date: String,
) -> Result<Option<DailyReview>, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    tauri::async_runtime::spawn_blocking(move || service.get_daily_review(&review_date))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_daily_reviews(
    state: State<'_, AppState>,
    limit: i32,
    offset: i32,
) -> Result<Vec<DailyReview>, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    tauri::async_runtime::spawn_blocking(move || service.list_daily_reviews(limit, offset))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn upsert_daily_review(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpsertDailyReviewInput,
) -> Result<DailyReview, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    let saved = tauri::async_runtime::spawn_blocking(move || service.upsert_daily_review(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Journal, DataDomain::History],
    }
    .emit(&app);

    Ok(saved)
}

#[tauri::command]
pub async fn delete_daily_review(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<(), ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.delete_daily_review(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Journal, DataDomain::Notes, DataDomain::History],
    }
    .emit(&app);

    Ok(())
}

#[tauri::command]
pub async fn list_review_notes(
    state: State<'_, AppState>,
    review_id: String,
) -> Result<Vec<Note>, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    tauri::async_runtime::spawn_blocking(move || service.list_review_notes(&review_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn create_review_note(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateReviewNoteInput,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    let note = tauri::async_runtime::spawn_blocking(move || service.create_review_note(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Journal, DataDomain::Notes, DataDomain::History],
    }
    .emit(&app);

    Ok(note)
}

#[tauri::command]
pub async fn link_note_to_review(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    review_id: String,
    note_version: i32,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    let note = tauri::async_runtime::spawn_blocking(move || {
        service.link_note_to_review(&note_id, &review_id, note_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Journal, DataDomain::Notes],
    }
    .emit(&app);

    Ok(note)
}

#[tauri::command]
pub async fn unlink_note_from_review(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    note_version: i32,
) -> Result<Note, ErrorPayload> {
    let service = Arc::clone(&state.journal_service);
    let note = tauri::async_runtime::spawn_blocking(move || {
        service.unlink_note_from_review(&note_id, note_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Journal, DataDomain::Notes],
    }
    .emit(&app);

    Ok(note)
}

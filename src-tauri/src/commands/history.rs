use std::sync::Arc;

use tauri::State;

use crate::app_state::AppState;
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::history::{HistoryFilter, HistoryPageResult};

#[tauri::command]
pub async fn list_history_entries(
    state: State<'_, AppState>,
    filter: HistoryFilter,
) -> Result<HistoryPageResult, ErrorPayload> {
    let service = Arc::clone(&state.history_service);
    tauri::async_runtime::spawn_blocking(move || service.list_history_entries(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

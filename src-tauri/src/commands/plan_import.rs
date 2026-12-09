use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::plan::PlanWithCurriculum;
use crate::domain::plan_import::{ImportPlanInput, PlanImportFormat, PlanImportPreview};

#[tauri::command]
pub async fn preview_plan_import(
    state: State<'_, AppState>,
    format: PlanImportFormat,
    content: String,
    override_title: Option<String>,
) -> Result<PlanImportPreview, ErrorPayload> {
    let service = Arc::clone(&state.plan_import_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.preview_plan_import(format, &content, override_title.as_deref())
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn import_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ImportPlanInput,
) -> Result<PlanWithCurriculum, ErrorPayload> {
    let service = Arc::clone(&state.plan_import_service);
    let imported = tauri::async_runtime::spawn_blocking(move || service.import_plan(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let _ = DataChanged {
        domains: vec![DataDomain::Plans, DataDomain::History],
    }
    .emit(&app);

    Ok(imported)
}

#[tauri::command]
pub async fn export_plan_json(
    state: State<'_, AppState>,
    plan_id: String,
) -> Result<String, ErrorPayload> {
    let service = Arc::clone(&state.plan_import_service);
    tauri::async_runtime::spawn_blocking(move || service.export_plan_json(&plan_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn export_plan_csv(
    state: State<'_, AppState>,
    plan_id: String,
) -> Result<String, ErrorPayload> {
    let service = Arc::clone(&state.plan_import_service);
    tauri::async_runtime::spawn_blocking(move || service.export_plan_csv(&plan_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

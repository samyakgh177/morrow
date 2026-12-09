use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::ActivityEvent;
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::habit::{
    CreateHabitInput, DailyHabitSummary, Habit, HabitFilter, HabitLog, HabitLogFilter,
    HabitProgress, HabitWithProgress, LogHabitInput, UpdateHabitInput, UpdateHabitLogInput,
};

fn emit_habits_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Habits],
    }
    .emit(app);
}

#[tauri::command]
pub async fn create_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateHabitInput,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_habit(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn get_habit(state: State<'_, AppState>, id: String) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.get_habit(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_habits(
    state: State<'_, AppState>,
    filter: HabitFilter,
) -> Result<Vec<Habit>, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.list_habits(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateHabitInput,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_habit(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn pause_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.pause_habit(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn resume_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.resume_habit(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn archive_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.archive_habit(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let deleted =
        tauri::async_runtime::spawn_blocking(move || service.delete_habit(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Habit, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let restored =
        tauri::async_runtime::spawn_blocking(move || service.restore_habit(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn list_habit_activity(
    state: State<'_, AppState>,
    habit_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.list_habit_activity(&habit_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn log_habit(
    app: AppHandle,
    state: State<'_, AppState>,
    input: LogHabitInput,
) -> Result<HabitLog, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let logged = tauri::async_runtime::spawn_blocking(move || service.log_habit(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(logged)
}

#[tauri::command]
pub async fn list_habit_logs(
    state: State<'_, AppState>,
    filter: HabitLogFilter,
) -> Result<Vec<HabitLog>, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.list_habit_logs(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_habit_log(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateHabitLogInput,
) -> Result<HabitLog, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_habit_log(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_habit_log(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<HabitLog, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_habit_log(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_habit_log(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<HabitLog, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_habit_log(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_habits_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn get_habit_progress(
    state: State<'_, AppState>,
    habit_id: String,
) -> Result<HabitProgress, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.get_habit_progress(&habit_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_habits_with_progress(
    state: State<'_, AppState>,
    filter: HabitFilter,
) -> Result<Vec<HabitWithProgress>, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.list_habits_with_progress(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_habits_for_date(
    state: State<'_, AppState>,
    date: String,
) -> Result<Vec<DailyHabitSummary>, ErrorPayload> {
    let service = Arc::clone(&state.habit_service);
    tauri::async_runtime::spawn_blocking(move || service.list_habits_for_date(&date))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::organization::{
    Area, AreaFilter, CreateAreaInput, CreateGoalInput, CreateMilestoneInput, CreateProjectInput,
    Goal, GoalFilter, GoalWithDetails, Milestone, Project, ProjectFilter, ProjectWithDetails,
    UpdateAreaInput, UpdateGoalInput, UpdateMilestoneInput, UpdateProjectInput,
};

fn emit_domains(app: &AppHandle, domains: Vec<DataDomain>) {
    let _ = DataChanged { domains }.emit(app);
}

// --- Areas ---

#[tauri::command]
pub async fn create_area(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateAreaInput,
) -> Result<Area, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_area(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Areas]);
    Ok(created)
}

#[tauri::command]
pub async fn get_area(state: State<'_, AppState>, id: String) -> Result<Area, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.get_area(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_areas(
    state: State<'_, AppState>,
    filter: AreaFilter,
) -> Result<Vec<Area>, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.list_areas(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_area(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateAreaInput,
) -> Result<Area, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_area(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Areas]);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_area(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Area, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let deleted =
        tauri::async_runtime::spawn_blocking(move || service.delete_area(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Areas]);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_area(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Area, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let restored =
        tauri::async_runtime::spawn_blocking(move || service.restore_area(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Areas]);
    Ok(restored)
}

// --- Goals ---

#[tauri::command]
pub async fn create_goal(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateGoalInput,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_goal(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals]);
    Ok(created)
}

#[tauri::command]
pub async fn get_goal(
    state: State<'_, AppState>,
    id: String,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.get_goal(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_goals(
    state: State<'_, AppState>,
    filter: GoalFilter,
) -> Result<Vec<GoalWithDetails>, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.list_goals(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_goal(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateGoalInput,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_goal(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals]);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_goal(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Goal, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let deleted =
        tauri::async_runtime::spawn_blocking(move || service.delete_goal(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals, DataDomain::Projects]);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_goal(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let restored =
        tauri::async_runtime::spawn_blocking(move || service.restore_goal(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals, DataDomain::Projects]);
    Ok(restored)
}

// --- Milestones ---

#[tauri::command]
pub async fn create_milestone(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateMilestoneInput,
) -> Result<Milestone, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_milestone(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Milestones, DataDomain::Goals]);
    Ok(created)
}

#[tauri::command]
pub async fn list_milestones_for_goal(
    state: State<'_, AppState>,
    goal_id: String,
    include_deleted: Option<bool>,
) -> Result<Vec<Milestone>, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.list_milestones_for_goal(&goal_id, include_deleted.unwrap_or(false))
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_milestone(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateMilestoneInput,
) -> Result<Milestone, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_milestone(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Milestones, DataDomain::Goals]);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_milestone(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Milestone, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_milestone(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Milestones, DataDomain::Goals]);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_milestone(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Milestone, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_milestone(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Milestones, DataDomain::Goals]);
    Ok(restored)
}

// --- Projects & Goal-Project Links ---

#[tauri::command]
pub async fn create_project(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateProjectInput,
) -> Result<ProjectWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_project(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Projects]);
    Ok(created)
}

#[tauri::command]
pub async fn get_project(
    state: State<'_, AppState>,
    id: String,
) -> Result<ProjectWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.get_project(&id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_projects(
    state: State<'_, AppState>,
    filter: ProjectFilter,
) -> Result<Vec<ProjectWithDetails>, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || service.list_projects(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_project(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<ProjectWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_project(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Projects, DataDomain::Goals]);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_project(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Project, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let deleted =
        tauri::async_runtime::spawn_blocking(move || service.delete_project(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Projects, DataDomain::Goals]);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_project(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<ProjectWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_project(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Projects, DataDomain::Goals]);
    Ok(restored)
}

#[tauri::command]
pub async fn link_goal_project(
    app: AppHandle,
    state: State<'_, AppState>,
    goal_id: String,
    project_id: String,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.link_goal_project(&goal_id, &project_id))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals, DataDomain::Projects]);
    Ok(updated)
}

#[tauri::command]
pub async fn unlink_goal_project(
    app: AppHandle,
    state: State<'_, AppState>,
    goal_id: String,
    project_id: String,
) -> Result<GoalWithDetails, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    let updated = tauri::async_runtime::spawn_blocking(move || {
        service.unlink_goal_project(&goal_id, &project_id)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Goals, DataDomain::Projects]);
    Ok(updated)
}

#[tauri::command]
pub async fn list_organization_activity(
    state: State<'_, AppState>,
    entity_type: ActivityEntityType,
    entity_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.organization_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.list_organization_activity(entity_type, &entity_id)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

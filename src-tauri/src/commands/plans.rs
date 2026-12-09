use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::app_state::AppState;
use crate::commands::events::{DataChanged, DataDomain};
use crate::domain::activity::ActivityEvent;
use crate::domain::error::{AppError, ErrorPayload};
use crate::domain::plan::{
    ClosePlanDaySessionInput, CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput,
    CreatePlanTaskResourceInput, JumpToPlanDayInput, Plan, PlanDay, PlanDaySession, PlanEnrollment,
    PlanEnrollmentSummary, PlanFilter, PlanSessionDetail, PlanTask, PlanTaskResource,
    PlanWithCurriculum, ReorderPlanDaysInput, ReorderPlanTaskResourcesInput, ReorderPlanTasksInput,
    RevisitPlanDayInput, UpdatePlanDayInput, UpdatePlanInput, UpdatePlanTaskInput,
    UpdatePlanTaskResourceInput,
};
use crate::domain::task::{TaskExecution, TaskStatus};

fn emit_plans_changed(app: &AppHandle) {
    let _ = DataChanged {
        domains: vec![DataDomain::Plans],
    }
    .emit(app);
}

fn emit_domains(app: &AppHandle, domains: Vec<DataDomain>) {
    let _ = DataChanged { domains }.emit(app);
}

#[tauri::command]
pub async fn create_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreatePlanInput,
) -> Result<Plan, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_plan(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn get_plan_with_curriculum(
    state: State<'_, AppState>,
    plan_id: String,
    include_deleted: Option<bool>,
) -> Result<PlanWithCurriculum, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || {
        service.get_plan_with_curriculum(&plan_id, include_deleted.unwrap_or(false))
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_plans(
    state: State<'_, AppState>,
    filter: PlanFilter,
) -> Result<Vec<Plan>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.list_plans(filter))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn update_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdatePlanInput,
) -> Result<Plan, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_plan(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Plan, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let deleted =
        tauri::async_runtime::spawn_blocking(move || service.delete_plan(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<Plan, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let restored =
        tauri::async_runtime::spawn_blocking(move || service.restore_plan(&id, expected_version))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn create_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreatePlanDayInput,
) -> Result<PlanDay, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_plan_day(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn update_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdatePlanDayInput,
) -> Result<PlanDay, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_plan_day(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanDay, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_plan_day(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanDay, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_plan_day(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn reorder_plan_days(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ReorderPlanDaysInput,
) -> Result<Vec<PlanDay>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let reordered = tauri::async_runtime::spawn_blocking(move || service.reorder_plan_days(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(reordered)
}

#[tauri::command]
pub async fn create_plan_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreatePlanTaskInput,
) -> Result<PlanTask, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let created = tauri::async_runtime::spawn_blocking(move || service.create_plan_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn update_plan_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdatePlanTaskInput,
) -> Result<PlanTask, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let updated = tauri::async_runtime::spawn_blocking(move || service.update_plan_task(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_plan_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanTask, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_plan_task(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_plan_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanTask, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_plan_task(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn reorder_plan_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ReorderPlanTasksInput,
) -> Result<Vec<PlanTask>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let reordered = tauri::async_runtime::spawn_blocking(move || service.reorder_plan_tasks(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(reordered)
}

#[tauri::command]
pub async fn create_plan_task_resource(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreatePlanTaskResourceInput,
) -> Result<PlanTaskResource, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let created =
        tauri::async_runtime::spawn_blocking(move || service.create_plan_task_resource(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(created)
}

#[tauri::command]
pub async fn update_plan_task_resource(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdatePlanTaskResourceInput,
) -> Result<PlanTaskResource, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let updated =
        tauri::async_runtime::spawn_blocking(move || service.update_plan_task_resource(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(updated)
}

#[tauri::command]
pub async fn delete_plan_task_resource(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanTaskResource, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let deleted = tauri::async_runtime::spawn_blocking(move || {
        service.delete_plan_task_resource(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(deleted)
}

#[tauri::command]
pub async fn restore_plan_task_resource(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    expected_version: i32,
) -> Result<PlanTaskResource, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let restored = tauri::async_runtime::spawn_blocking(move || {
        service.restore_plan_task_resource(&id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(restored)
}

#[tauri::command]
pub async fn reorder_plan_task_resources(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ReorderPlanTaskResourcesInput,
) -> Result<Vec<PlanTaskResource>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let reordered =
        tauri::async_runtime::spawn_blocking(move || service.reorder_plan_task_resources(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(reordered)
}

#[tauri::command]
pub async fn list_plan_activity(
    state: State<'_, AppState>,
    plan_id: String,
) -> Result<Vec<ActivityEvent>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.list_plan_activity(&plan_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

// --- Phase 3: Enrollment & Execution Commands ---

#[tauri::command]
pub async fn enroll_in_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    plan_id: String,
) -> Result<PlanEnrollment, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let enrolled = tauri::async_runtime::spawn_blocking(move || service.enroll_in_plan(&plan_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(enrolled)
}

#[tauri::command]
pub async fn pause_enrollment(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanEnrollment, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let paused = tauri::async_runtime::spawn_blocking(move || {
        service.pause_enrollment(&enrollment_id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(paused)
}

#[tauri::command]
pub async fn resume_enrollment(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanEnrollment, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let resumed = tauri::async_runtime::spawn_blocking(move || {
        service.resume_enrollment(&enrollment_id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(resumed)
}

#[tauri::command]
pub async fn complete_enrollment(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanEnrollment, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let completed = tauri::async_runtime::spawn_blocking(move || {
        service.complete_enrollment(&enrollment_id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_plans_changed(&app);
    Ok(completed)
}

#[tauri::command]
pub async fn abandon_enrollment(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanEnrollment, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let (abandoned, session_closed, timer_stopped) =
        tauri::async_runtime::spawn_blocking(move || {
            service.abandon_enrollment(&enrollment_id, expected_version)
        })
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;

    let mut domains = vec![DataDomain::Plans];
    if session_closed {
        domains.push(DataDomain::Tasks);
    }
    if timer_stopped {
        domains.push(DataDomain::Timer);
    }
    emit_domains(&app, domains);
    Ok(abandoned)
}

#[tauri::command]
pub async fn start_plan_day_session(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let detail = tauri::async_runtime::spawn_blocking(move || {
        service.start_plan_day_session(&enrollment_id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Plans, DataDomain::Tasks]);
    Ok(detail)
}

#[tauri::command]
pub async fn jump_to_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    input: JumpToPlanDayInput,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let detail = tauri::async_runtime::spawn_blocking(move || service.jump_to_plan_day(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Plans, DataDomain::Tasks]);
    Ok(detail)
}

#[tauri::command]
pub async fn revisit_plan_day(
    app: AppHandle,
    state: State<'_, AppState>,
    input: RevisitPlanDayInput,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let detail = tauri::async_runtime::spawn_blocking(move || service.revisit_plan_day(input))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Plans, DataDomain::Tasks]);
    Ok(detail)
}

#[tauri::command]
pub async fn repeat_current_day(
    app: AppHandle,
    state: State<'_, AppState>,
    enrollment_id: String,
    expected_version: i32,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let detail = tauri::async_runtime::spawn_blocking(move || {
        service.repeat_current_day(&enrollment_id, expected_version)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;
    emit_domains(&app, vec![DataDomain::Plans, DataDomain::Tasks]);
    Ok(detail)
}

#[tauri::command]
pub async fn close_plan_day_session(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ClosePlanDaySessionInput,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let (detail, tasks_changed, timer_stopped) =
        tauri::async_runtime::spawn_blocking(move || service.close_plan_day_session(input))
            .await
            .map_err(|_| AppError::DbError(None).to_payload())?
            .map_err(|e| e.to_payload())?;

    let mut domains = vec![DataDomain::Plans];
    if tasks_changed {
        domains.push(DataDomain::Tasks);
    }
    if timer_stopped {
        domains.push(DataDomain::Timer);
    }
    emit_domains(&app, domains);
    Ok(detail)
}

#[tauri::command]
pub async fn list_active_plan_sessions(
    state: State<'_, AppState>,
) -> Result<Vec<PlanSessionDetail>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.list_active_plan_sessions())
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_plan_enrollments(
    state: State<'_, AppState>,
    plan_id: Option<String>,
) -> Result<Vec<PlanEnrollmentSummary>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.list_plan_enrollments(plan_id.as_deref()))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn list_enrollment_sessions(
    state: State<'_, AppState>,
    enrollment_id: String,
) -> Result<Vec<PlanDaySession>, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.list_enrollment_sessions(&enrollment_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn get_plan_session_detail(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<PlanSessionDetail, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    tauri::async_runtime::spawn_blocking(move || service.get_plan_session_detail(&session_id))
        .await
        .map_err(|_| AppError::DbError(None).to_payload())?
        .map_err(|e| e.to_payload())
}

#[tauri::command]
pub async fn set_plan_task_status(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    status: TaskStatus,
) -> Result<TaskExecution, ErrorPayload> {
    let service = Arc::clone(&state.plan_service);
    let (saved, timer_stopped) = tauri::async_runtime::spawn_blocking(move || {
        service.set_plan_task_status(&task_id, status)
    })
    .await
    .map_err(|_| AppError::DbError(None).to_payload())?
    .map_err(|e| e.to_payload())?;

    let mut domains = vec![DataDomain::Plans, DataDomain::Tasks];
    if timer_stopped {
        domains.push(DataDomain::Timer);
    }
    emit_domains(&app, domains);
    Ok(saved)
}

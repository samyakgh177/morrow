use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, Transaction};

use crate::application::organization_service::validate_relationship_targets;
use crate::application::timer_ops;
use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::{Clock, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::plan::{
    ClosePlanDaySessionInput, CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput,
    CreatePlanTaskResourceInput, EnrollmentStatus, JumpToPlanDayInput, Plan, PlanDay,
    PlanDaySession, PlanDayWithTasks, PlanEnrollment, PlanEnrollmentSummary, PlanExecutionResource,
    PlanFilter, PlanSessionDetail, PlanStatus, PlanTask, PlanTaskExecutionDetail, PlanTaskResource,
    PlanTaskWithResources, PlanWithCurriculum, ReorderPlanDaysInput, ReorderPlanTaskResourcesInput,
    ReorderPlanTasksInput, RevisitPlanDayInput, SessionKind, SessionStatus, UpdatePlanDayInput,
    UpdatePlanInput, UpdatePlanTaskInput, UpdatePlanTaskResourceInput,
};
use crate::domain::settings::RolloverPolicy;
use crate::domain::task::{
    TaskEvent, TaskEventType, TaskExecution, TaskSource, TaskStatus, normalize_optional_text,
    validate_manual_status_transition,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{
    activity_event_repo, plan_repo, settings_repo, task_event_repo,
};

/// Application service for structured learning plan templates, days, tasks, and resources.
pub struct PlanService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl PlanService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    fn record_plan_activity(
        &self,
        tx: &Transaction<'_>,
        plan_id: &str,
        event_type: &str,
        old_value: Option<String>,
        new_value: Option<String>,
        occurred_at: String,
    ) -> AppResult<()> {
        let settings = settings_repo::get(tx)?;
        activity_event_repo::insert(
            tx,
            &ActivityEvent {
                id: self.ids.next_id().to_string(),
                entity_type: ActivityEntityType::Plan.as_str().to_string(),
                entity_id: plan_id.to_string(),
                event_type: event_type.to_string(),
                old_value,
                new_value,
                occurred_at,
                device_id: settings.device_id,
            },
        )
    }

    pub fn create_plan(&self, input: CreatePlanInput) -> AppResult<Plan> {
        let plan_id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let plan = Plan::new(plan_id.clone(), input, now_iso.clone())?;
            validate_relationship_targets(
                tx,
                plan.area_id.as_deref(),
                plan.project_id.as_deref(),
                plan.goal_id.as_deref(),
            )?;
            let saved = plan_repo::insert_plan(tx, &plan)?;
            self.record_plan_activity(
                tx,
                &saved.id,
                "created",
                None,
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn get_plan_with_curriculum(
        &self,
        plan_id: &str,
        include_deleted: bool,
    ) -> AppResult<PlanWithCurriculum> {
        self.db.read(|conn| {
            let plan = plan_repo::get_plan(conn, plan_id, include_deleted)?;
            let days = plan_repo::list_plan_days(conn, &plan.id, include_deleted)?;
            let mut day_views = Vec::with_capacity(days.len());
            for day in days {
                let tasks = plan_repo::list_plan_tasks(conn, &day.id, include_deleted)?;
                let mut task_views = Vec::with_capacity(tasks.len());
                for task in tasks {
                    let resources = plan_repo::list_resources(conn, &task.id, include_deleted)?;
                    task_views.push(PlanTaskWithResources { task, resources });
                }
                day_views.push(PlanDayWithTasks {
                    day,
                    tasks: task_views,
                });
            }
            Ok(PlanWithCurriculum {
                plan,
                days: day_views,
            })
        })
    }

    pub fn list_plans(&self, filter: PlanFilter) -> AppResult<Vec<Plan>> {
        self.db.read(|conn| plan_repo::list_plans(conn, &filter))
    }

    pub fn update_plan(&self, input: UpdatePlanInput) -> AppResult<Plan> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan(tx, &input.id, true)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan '{}' version mismatch (expected {}, actual {})",
                    existing.id, input.expected_version, existing.version
                )));
            }
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if existing.area_id != updated.area_id {
                validate_relationship_targets(tx, updated.area_id.as_deref(), None, None)?;
            }
            if existing.project_id != updated.project_id {
                validate_relationship_targets(tx, None, updated.project_id.as_deref(), None)?;
            }
            if existing.goal_id != updated.goal_id {
                validate_relationship_targets(tx, None, None, updated.goal_id.as_deref())?;
            }
            let saved = plan_repo::update_plan(tx, existing.version, &updated)?;
            let event_type = if existing.status != saved.status {
                match saved.status {
                    PlanStatus::Archived => "archived",
                    PlanStatus::Ready => "marked_ready",
                    PlanStatus::Draft => "marked_draft",
                }
            } else {
                "updated"
            };
            self.record_plan_activity(
                tx,
                &saved.id,
                event_type,
                Some(existing.status.as_str().to_string()),
                Some(saved.status.as_str().to_string()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_plan(&self, id: &str, expected_version: i32) -> AppResult<Plan> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan '{id}' version mismatch"
                )));
            }
            if plan_repo::has_live_enrollment(tx, id)? {
                return Err(AppError::Validation(
                    "Cannot delete a plan with an active or paused enrollment; complete or abandon it first".into(),
                ));
            }
            let deleted = plan_repo::soft_delete_plan(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &deleted.id,
                "deleted",
                Some(existing.title),
                None,
                now_iso,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_plan(&self, id: &str, expected_version: i32) -> AppResult<Plan> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Plan is not deleted".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan '{id}' version mismatch"
                )));
            }
            let restored = plan_repo::restore_plan(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &restored.id,
                "restored",
                None,
                Some(restored.title.clone()),
                now_iso,
            )?;
            Ok(restored)
        })
    }

    pub fn create_plan_day(&self, input: CreatePlanDayInput) -> AppResult<PlanDay> {
        let day_id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let plan = plan_repo::get_plan(tx, &input.plan_id, false)?;
            let day_number = match input.day_number {
                Some(n) => n,
                None => plan_repo::next_day_number(tx, &plan.id)?,
            };
            let day = PlanDay::new(day_id.clone(), input, day_number, now_iso.clone())?;
            let saved = plan_repo::insert_plan_day(tx, &day)?;
            self.record_plan_activity(
                tx,
                &plan.id,
                "day_added",
                None,
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn update_plan_day(&self, input: UpdatePlanDayInput) -> AppResult<PlanDay> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_day(tx, &input.id, true)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan day '{}' version mismatch",
                    existing.id
                )));
            }
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            let saved = plan_repo::update_plan_day(tx, existing.version, &updated)?;
            self.record_plan_activity(
                tx,
                &saved.plan_id,
                "day_updated",
                Some(existing.title),
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_plan_day(&self, id: &str, expected_version: i32) -> AppResult<PlanDay> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_day(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan day '{id}' version mismatch"
                )));
            }
            if plan_repo::has_live_enrollment_on_day(tx, &existing.plan_id, existing.day_number)? {
                return Err(AppError::Validation(format!(
                    "Cannot delete Day {} because it is the current progression day of a live enrollment.",
                    existing.day_number
                )));
            }
            let deleted = plan_repo::soft_delete_plan_day(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &deleted.plan_id,
                "day_deleted",
                Some(existing.title),
                None,
                now_iso,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_plan_day(&self, id: &str, expected_version: i32) -> AppResult<PlanDay> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_day(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Plan day is not deleted".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan day '{id}' version mismatch"
                )));
            }
            let _ = plan_repo::get_plan(tx, &existing.plan_id, false)?;
            let restored = plan_repo::restore_plan_day(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &restored.plan_id,
                "day_restored",
                None,
                Some(restored.title.clone()),
                now_iso,
            )?;
            Ok(restored)
        })
    }

    pub fn reorder_plan_days(&self, input: ReorderPlanDaysInput) -> AppResult<Vec<PlanDay>> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let plan = plan_repo::get_plan(tx, &input.plan_id, false)?;
            let reordered =
                plan_repo::reorder_plan_days(tx, &plan.id, &input.ordered_day_ids, &now_iso)?;
            self.record_plan_activity(tx, &plan.id, "days_reordered", None, None, now_iso)?;
            Ok(reordered)
        })
    }

    pub fn create_plan_task(&self, input: CreatePlanTaskInput) -> AppResult<PlanTask> {
        let task_id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let day = plan_repo::get_plan_day(tx, &input.plan_day_id, false)?;
            let sort_order = match input.sort_order {
                Some(s) => s,
                None => plan_repo::next_task_sort_order(tx, &day.id)?,
            };
            let task = PlanTask::new(task_id.clone(), input, sort_order, now_iso.clone())?;
            let saved = plan_repo::insert_plan_task(tx, &task)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "task_added",
                None,
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn update_plan_task(&self, input: UpdatePlanTaskInput) -> AppResult<PlanTask> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_task(tx, &input.id, true)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task '{}' version mismatch",
                    existing.id
                )));
            }
            let day = plan_repo::get_plan_day(tx, &existing.plan_day_id, true)?;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            let saved = plan_repo::update_plan_task(tx, existing.version, &updated)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "task_updated",
                Some(existing.title),
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_plan_task(&self, id: &str, expected_version: i32) -> AppResult<PlanTask> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_task(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task '{id}' version mismatch"
                )));
            }
            let day = plan_repo::get_plan_day(tx, &existing.plan_day_id, true)?;
            let deleted = plan_repo::soft_delete_plan_task(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "task_deleted",
                Some(existing.title),
                None,
                now_iso,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_plan_task(&self, id: &str, expected_version: i32) -> AppResult<PlanTask> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_plan_task(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Plan task is not deleted".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task '{id}' version mismatch"
                )));
            }
            let day = plan_repo::get_plan_day(tx, &existing.plan_day_id, false)?;
            let restored = plan_repo::restore_plan_task(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "task_restored",
                None,
                Some(restored.title.clone()),
                now_iso,
            )?;
            Ok(restored)
        })
    }

    pub fn reorder_plan_tasks(&self, input: ReorderPlanTasksInput) -> AppResult<Vec<PlanTask>> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let day = plan_repo::get_plan_day(tx, &input.plan_day_id, false)?;
            let reordered =
                plan_repo::reorder_plan_tasks(tx, &day.id, &input.ordered_task_ids, &now_iso)?;
            self.record_plan_activity(tx, &day.plan_id, "tasks_reordered", None, None, now_iso)?;
            Ok(reordered)
        })
    }

    pub fn create_plan_task_resource(
        &self,
        input: CreatePlanTaskResourceInput,
    ) -> AppResult<PlanTaskResource> {
        let resource_id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let task = plan_repo::get_plan_task(tx, &input.plan_task_id, false)?;
            let day = plan_repo::get_plan_day(tx, &task.plan_day_id, false)?;
            let sort_order = match input.sort_order {
                Some(s) => s,
                None => plan_repo::next_resource_sort_order(tx, &task.id)?,
            };
            let res =
                PlanTaskResource::new(resource_id.clone(), input, sort_order, now_iso.clone())?;
            let saved = plan_repo::insert_resource(tx, &res)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "resource_added",
                None,
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn update_plan_task_resource(
        &self,
        input: UpdatePlanTaskResourceInput,
    ) -> AppResult<PlanTaskResource> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_resource(tx, &input.id, true)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task resource '{}' version mismatch",
                    existing.id
                )));
            }
            let task = plan_repo::get_plan_task(tx, &existing.plan_task_id, true)?;
            let day = plan_repo::get_plan_day(tx, &task.plan_day_id, true)?;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            let saved = plan_repo::update_resource(tx, existing.version, &updated)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "resource_updated",
                Some(existing.title),
                Some(saved.title.clone()),
                now_iso,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_plan_task_resource(
        &self,
        id: &str,
        expected_version: i32,
    ) -> AppResult<PlanTaskResource> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_resource(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task resource '{id}' version mismatch"
                )));
            }
            let task = plan_repo::get_plan_task(tx, &existing.plan_task_id, true)?;
            let day = plan_repo::get_plan_day(tx, &task.plan_day_id, true)?;
            let deleted = plan_repo::soft_delete_resource(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "resource_deleted",
                Some(existing.title),
                None,
                now_iso,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_plan_task_resource(
        &self,
        id: &str,
        expected_version: i32,
    ) -> AppResult<PlanTaskResource> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = plan_repo::get_resource(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Resource is not deleted".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan task resource '{id}' version mismatch"
                )));
            }
            let task = plan_repo::get_plan_task(tx, &existing.plan_task_id, false)?;
            let day = plan_repo::get_plan_day(tx, &task.plan_day_id, false)?;
            let restored = plan_repo::restore_resource(tx, id, expected_version, &now_iso)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "resource_restored",
                None,
                Some(restored.title.clone()),
                now_iso,
            )?;
            Ok(restored)
        })
    }

    pub fn reorder_plan_task_resources(
        &self,
        input: ReorderPlanTaskResourcesInput,
    ) -> AppResult<Vec<PlanTaskResource>> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let task = plan_repo::get_plan_task(tx, &input.plan_task_id, false)?;
            let day = plan_repo::get_plan_day(tx, &task.plan_day_id, false)?;
            let reordered =
                plan_repo::reorder_resources(tx, &task.id, &input.ordered_resource_ids, &now_iso)?;
            self.record_plan_activity(
                tx,
                &day.plan_id,
                "resources_reordered",
                None,
                None,
                now_iso,
            )?;
            Ok(reordered)
        })
    }

    pub fn list_plan_activity(&self, plan_id: &str) -> AppResult<Vec<ActivityEvent>> {
        self.db.read(|conn| {
            activity_event_repo::list_for_entity(conn, ActivityEntityType::Plan.as_str(), plan_id)
        })
    }

    // --- Phase 3: Enrollment & Execution Lifecycle ---

    #[allow(clippy::too_many_arguments)]
    fn record_activity(
        &self,
        tx: &Transaction<'_>,
        entity_type: ActivityEntityType,
        entity_id: &str,
        event_type: &str,
        old_value: Option<String>,
        new_value: Option<String>,
        occurred_at: String,
        device_id: String,
    ) -> AppResult<()> {
        activity_event_repo::insert(
            tx,
            &ActivityEvent {
                id: self.ids.next_id().to_string(),
                entity_type: entity_type.as_str().to_string(),
                entity_id: entity_id.to_string(),
                event_type: event_type.to_string(),
                old_value,
                new_value,
                occurred_at,
                device_id,
            },
        )
    }

    fn build_session_detail(
        conn: &Connection,
        session: PlanDaySession,
        enrollment: PlanEnrollment,
    ) -> AppResult<PlanSessionDetail> {
        let tasks = plan_repo::list_session_task_executions(conn, &session.id)?;
        let resources = plan_repo::list_execution_resources_for_session(conn, &session.id)?;
        let (totals, active_ids) = plan_repo::list_time_totals_for_session(conn, &session.id)?;

        let mut resources_by_task: HashMap<String, Vec<PlanExecutionResource>> = HashMap::new();
        for res in resources {
            resources_by_task
                .entry(res.task_execution_id.clone())
                .or_default()
                .push(res);
        }

        let task_details = tasks
            .into_iter()
            .map(|task| {
                let res = resources_by_task.remove(&task.id).unwrap_or_default();
                let total_time_seconds = totals.get(&task.id).copied().unwrap_or(0);
                let has_active_timer = active_ids.contains(&task.id);
                PlanTaskExecutionDetail {
                    task,
                    resources: res,
                    total_time_seconds,
                    has_active_timer,
                }
            })
            .collect();

        Ok(PlanSessionDetail {
            session,
            enrollment,
            tasks: task_details,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn open_session_in_tx(
        &self,
        tx: &Transaction<'_>,
        plan: &Plan,
        enrollment: &PlanEnrollment,
        day: &PlanDay,
        session_kind: SessionKind,
        activity_event_type: &str,
        now_iso: &str,
        logical_today: &str,
        device_id: &str,
    ) -> AppResult<PlanSessionDetail> {
        let session_id = self.ids.next_id().to_string();
        let session = PlanDaySession {
            id: session_id.clone(),
            plan_id: plan.id.clone(),
            enrollment_id: enrollment.id.clone(),
            plan_day_id: day.id.clone(),
            day_number: day.day_number,
            status: SessionStatus::Active,
            session_kind,
            opened_date: logical_today.to_string(),
            closed_at: None,
            notes: None,
            snapshot_plan_title: Some(plan.title.clone()),
            snapshot_day_title: Some(day.title.clone()),
            snapshot_phase_title: day.phase_title.clone(),
            snapshot_phase_order: Some(day.phase_order),
            created_at: now_iso.to_string(),
            updated_at: now_iso.to_string(),
            deleted_at: None,
            version: 1,
        };
        let saved_session = plan_repo::insert_session(tx, &session)?;

        let plan_tasks = plan_repo::list_plan_tasks(tx, &day.id, false)?;
        for pt in plan_tasks {
            let exec_id = self.ids.next_id().to_string();
            let exec = TaskExecution {
                id: exec_id.clone(),
                source: TaskSource::Plan,
                title: pt.title,
                description: pt.description,
                status: TaskStatus::Todo,
                priority: pt.priority,
                scheduled_date: Some(logical_today.to_string()),
                original_date: None,
                planned_start: pt.planned_start,
                planned_end: pt.planned_end,
                estimated_minutes: pt.estimated_minutes,
                notes: pt.notes,
                rollover_policy: RolloverPolicy::Never,
                sort_order: pt.sort_order,
                completed_at: None,
                cancelled_at: None,
                recurring_task_id: None,
                plan_task_id: Some(pt.id.clone()),
                plan_day_session_id: Some(saved_session.id.clone()),
                area_id: plan.area_id.clone(),
                project_id: plan.project_id.clone(),
                goal_id: plan.goal_id.clone(),
                snapshot_plan_name: Some(plan.title.clone()),
                snapshot_day_number: Some(day.day_number),
                snapshot_phase_title: day.phase_title.clone(),
                created_at: now_iso.to_string(),
                updated_at: now_iso.to_string(),
                deleted_at: None,
                version: 1,
            };
            plan_repo::insert_plan_task_execution(tx, &exec)?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: exec_id.clone(),
                    event_type: TaskEventType::Created,
                    old_value: None,
                    new_value: Some(exec.title),
                    occurred_at: now_iso.to_string(),
                    device_id: device_id.to_string(),
                },
            )?;

            let template_resources = plan_repo::list_resources(tx, &pt.id, false)?;
            for tr in template_resources {
                plan_repo::insert_execution_resource(
                    tx,
                    &PlanExecutionResource {
                        id: self.ids.next_id().to_string(),
                        task_execution_id: exec_id.clone(),
                        source_resource_id: Some(tr.id),
                        title: tr.title,
                        url: tr.url,
                        resource_type: tr.resource_type,
                        notes: tr.notes,
                        sort_order: tr.sort_order,
                        created_at: now_iso.to_string(),
                    },
                )?;
            }
        }

        self.record_activity(
            tx,
            ActivityEntityType::PlanDaySession,
            &saved_session.id,
            activity_event_type,
            None,
            Some(format!("Day {}", day.day_number)),
            now_iso.to_string(),
            device_id.to_string(),
        )?;

        Self::build_session_detail(tx, saved_session, enrollment.clone())
    }

    pub fn enroll_in_plan(&self, plan_id: &str) -> AppResult<PlanEnrollment> {
        let enrollment_id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let plan = plan_repo::get_plan(tx, plan_id, false)?;
            if plan.status != PlanStatus::Ready {
                return Err(AppError::Validation(
                    "Only ready plans can be enrolled".into(),
                ));
            }
            let first_day =
                plan_repo::find_first_active_day_number(tx, &plan.id)?.ok_or_else(|| {
                    AppError::Validation("Cannot enroll in a plan with no active days".into())
                })?;
            if plan_repo::has_live_enrollment(tx, &plan.id)? {
                return Err(AppError::Validation(
                    "An active or paused enrollment already exists for this plan".into(),
                ));
            }

            let enrollment = PlanEnrollment {
                id: enrollment_id.clone(),
                plan_id: plan.id.clone(),
                status: EnrollmentStatus::Active,
                current_day_number: first_day,
                started_at: now_iso.clone(),
                paused_at: None,
                completed_at: None,
                abandoned_at: None,
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
                deleted_at: None,
                version: 1,
            };
            let saved = plan_repo::insert_enrollment(tx, &enrollment)?;
            self.record_activity(
                tx,
                ActivityEntityType::PlanEnrollment,
                &saved.id,
                "enrolled",
                None,
                Some(plan.title),
                now_iso,
                settings.device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn pause_enrollment(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<PlanEnrollment> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let mut existing = plan_repo::get_enrollment(tx, enrollment_id)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if existing.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Only active enrollments can be paused".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &existing.id)?.is_some() {
                return Err(AppError::Validation(
                    "Close the active plan-day session before pausing the enrollment".into(),
                ));
            }
            existing.status = EnrollmentStatus::Paused;
            existing.paused_at = Some(now_iso.clone());
            existing.updated_at = now_iso.clone();
            existing.version += 1;

            let saved = plan_repo::update_enrollment(tx, expected_version, &existing)?;
            self.record_activity(
                tx,
                ActivityEntityType::PlanEnrollment,
                &saved.id,
                "paused",
                Some("active".into()),
                Some("paused".into()),
                now_iso,
                settings.device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn resume_enrollment(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<PlanEnrollment> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let mut existing = plan_repo::get_enrollment(tx, enrollment_id)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if existing.status != EnrollmentStatus::Paused {
                return Err(AppError::InvalidTransition(
                    "Only paused enrollments can be resumed".into(),
                ));
            }
            existing.status = EnrollmentStatus::Active;
            existing.paused_at = None;
            existing.updated_at = now_iso.clone();
            existing.version += 1;

            let saved = plan_repo::update_enrollment(tx, expected_version, &existing)?;
            self.record_activity(
                tx,
                ActivityEntityType::PlanEnrollment,
                &saved.id,
                "resumed",
                Some("paused".into()),
                Some("active".into()),
                now_iso,
                settings.device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn complete_enrollment(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<PlanEnrollment> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let mut existing = plan_repo::get_enrollment(tx, enrollment_id)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if existing.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Only active enrollments can be completed".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &existing.id)?.is_some() {
                return Err(AppError::Validation(
                    "Close the active plan-day session before completing the enrollment".into(),
                ));
            }
            existing.status = EnrollmentStatus::Completed;
            existing.completed_at = Some(now_iso.clone());
            existing.updated_at = now_iso.clone();
            existing.version += 1;

            let saved = plan_repo::update_enrollment(tx, expected_version, &existing)?;
            self.record_activity(
                tx,
                ActivityEntityType::PlanEnrollment,
                &saved.id,
                "completed",
                Some("active".into()),
                Some("completed".into()),
                now_iso,
                settings.device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn abandon_enrollment(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<(PlanEnrollment, bool, bool)> {
        self.db.transaction(|tx| {
            let now_utc: DateTime<Utc> = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let mut existing = plan_repo::get_enrollment(tx, enrollment_id)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if existing.status != EnrollmentStatus::Active
                && existing.status != EnrollmentStatus::Paused
            {
                return Err(AppError::InvalidTransition(
                    "Only active or paused enrollments can be abandoned".into(),
                ));
            }

            let mut session_closed = false;
            let mut timer_stopped = false;
            if let Some(mut active_session) =
                plan_repo::get_active_session_for_enrollment(tx, &existing.id)?
            {
                let tasks = plan_repo::list_session_task_executions(tx, &active_session.id)?;
                for task in tasks {
                    if matches!(task.status, TaskStatus::Todo | TaskStatus::InProgress)
                        && timer_ops::stop_timer_for_task_in_tx(
                            tx,
                            self.ids.as_ref(),
                            &task.id,
                            now_utc,
                            &settings.device_id,
                        )?
                        .is_some()
                    {
                        timer_stopped = true;
                    }
                }
                let prev_session_ver = active_session.version;
                active_session.status = SessionStatus::Closed;
                active_session.closed_at = Some(now_iso.clone());
                active_session.updated_at = now_iso.clone();
                active_session.version += 1;
                let closed = plan_repo::close_session(tx, prev_session_ver, &active_session)?;
                self.record_activity(
                    tx,
                    ActivityEntityType::PlanDaySession,
                    &closed.id,
                    "closed",
                    Some("abandoned_enrollment".into()),
                    Some("closed".into()),
                    now_iso.clone(),
                    settings.device_id.clone(),
                )?;
                session_closed = true;
            }

            let old_status = existing.status.as_str().to_string();
            existing.status = EnrollmentStatus::Abandoned;
            existing.abandoned_at = Some(now_iso.clone());
            existing.updated_at = now_iso.clone();
            existing.version += 1;

            let saved = plan_repo::update_enrollment(tx, expected_version, &existing)?;
            self.record_activity(
                tx,
                ActivityEntityType::PlanEnrollment,
                &saved.id,
                "abandoned",
                Some(old_status),
                Some("abandoned".into()),
                now_iso,
                settings.device_id,
            )?;
            Ok((saved, session_closed, timer_stopped))
        })
    }

    pub fn start_plan_day_session(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<PlanSessionDetail> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let logical_today = settings
                .clock_config()?
                .logical_day(now_utc)
                .to_string();

            let enrollment = plan_repo::get_enrollment(tx, enrollment_id)?;
            if enrollment.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if enrollment.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Sessions can only start for active enrollments".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &enrollment.id)?.is_some() {
                return Err(AppError::Validation(
                    "An active session already exists for this enrollment".into(),
                ));
            }
            if plan_repo::has_closed_progression_session_for_day(
                tx,
                &enrollment.id,
                enrollment.current_day_number,
            )? {
                return Err(AppError::Validation(
                    "Current day progression session was already closed; use repeat_current_day instead".into(),
                ));
            }

            let plan = plan_repo::get_plan(tx, &enrollment.plan_id, true)?;
            let day = plan_repo::get_plan_day_by_number(
                tx,
                &enrollment.plan_id,
                enrollment.current_day_number,
            )?;

            self.open_session_in_tx(
                tx,
                &plan,
                &enrollment,
                &day,
                SessionKind::Progression,
                "started",
                &now_iso,
                &logical_today,
                &settings.device_id,
            )
        })
    }

    pub fn jump_to_plan_day(&self, input: JumpToPlanDayInput) -> AppResult<PlanSessionDetail> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc).to_string();

            let mut enrollment = plan_repo::get_enrollment(tx, &input.enrollment_id)?;
            if enrollment.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{}' version mismatch",
                    input.enrollment_id
                )));
            }
            if enrollment.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Can only jump days on an active enrollment".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &enrollment.id)?.is_some() {
                return Err(AppError::Validation(
                    "Close the active session before jumping to another day".into(),
                ));
            }
            if input.target_day_number <= enrollment.current_day_number {
                return Err(AppError::Validation(
                    "Jump target day must be greater than the current day".into(),
                ));
            }

            let plan = plan_repo::get_plan(tx, &enrollment.plan_id, true)?;
            let day = plan_repo::get_plan_day_by_number(
                tx,
                &enrollment.plan_id,
                input.target_day_number,
            )?;

            let prev_ver = enrollment.version;
            enrollment.current_day_number = day.day_number;
            enrollment.updated_at = now_iso.clone();
            enrollment.version += 1;
            let updated_enrollment = plan_repo::update_enrollment(tx, prev_ver, &enrollment)?;

            self.open_session_in_tx(
                tx,
                &plan,
                &updated_enrollment,
                &day,
                SessionKind::Progression,
                "jumped_to",
                &now_iso,
                &logical_today,
                &settings.device_id,
            )
        })
    }

    pub fn revisit_plan_day(&self, input: RevisitPlanDayInput) -> AppResult<PlanSessionDetail> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc).to_string();

            let enrollment = plan_repo::get_enrollment(tx, &input.enrollment_id)?;
            if enrollment.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{}' version mismatch",
                    input.enrollment_id
                )));
            }
            if enrollment.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Can only revisit days on an active enrollment".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &enrollment.id)?.is_some() {
                return Err(AppError::Validation(
                    "Close the active session before revisiting another day".into(),
                ));
            }
            if input.target_day_number >= enrollment.current_day_number {
                return Err(AppError::Validation(
                    "Revisit target day must be earlier than the current day".into(),
                ));
            }

            let plan = plan_repo::get_plan(tx, &enrollment.plan_id, true)?;
            let day = plan_repo::get_plan_day_by_number(
                tx,
                &enrollment.plan_id,
                input.target_day_number,
            )?;

            self.open_session_in_tx(
                tx,
                &plan,
                &enrollment,
                &day,
                SessionKind::Revisit,
                "revisited",
                &now_iso,
                &logical_today,
                &settings.device_id,
            )
        })
    }

    pub fn repeat_current_day(
        &self,
        enrollment_id: &str,
        expected_version: i32,
    ) -> AppResult<PlanSessionDetail> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc).to_string();

            let enrollment = plan_repo::get_enrollment(tx, enrollment_id)?;
            if enrollment.version != expected_version {
                return Err(AppError::Validation(format!(
                    "Plan enrollment '{enrollment_id}' version mismatch"
                )));
            }
            if enrollment.status != EnrollmentStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Can only repeat days on an active enrollment".into(),
                ));
            }
            if plan_repo::get_active_session_for_enrollment(tx, &enrollment.id)?.is_some() {
                return Err(AppError::Validation(
                    "Close the active session before repeating the current day".into(),
                ));
            }
            if !plan_repo::has_any_closed_session_for_day(
                tx,
                &enrollment.id,
                enrollment.current_day_number,
            )? {
                return Err(AppError::Validation(
                    "Cannot repeat the current day before a session for it has been closed".into(),
                ));
            }

            let plan = plan_repo::get_plan(tx, &enrollment.plan_id, true)?;
            let day = plan_repo::get_plan_day_by_number(
                tx,
                &enrollment.plan_id,
                enrollment.current_day_number,
            )?;

            self.open_session_in_tx(
                tx,
                &plan,
                &enrollment,
                &day,
                SessionKind::Revisit,
                "repeated",
                &now_iso,
                &logical_today,
                &settings.device_id,
            )
        })
    }

    pub fn close_plan_day_session(
        &self,
        input: ClosePlanDaySessionInput,
    ) -> AppResult<(PlanSessionDetail, bool, bool)> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;

            let mut session = plan_repo::get_session(tx, &input.session_id)?;
            if session.version != input.expected_version {
                return Err(AppError::Validation(format!(
                    "Plan day session '{}' version mismatch",
                    input.session_id
                )));
            }
            if session.status != SessionStatus::Active {
                return Err(AppError::InvalidTransition(
                    "Plan day session is already closed".into(),
                ));
            }

            let tasks = plan_repo::list_session_task_executions(tx, &session.id)?;
            let mut tasks_changed = false;
            let mut timer_stopped = false;

            for task in tasks {
                if matches!(task.status, TaskStatus::Todo | TaskStatus::InProgress) {
                    if timer_ops::stop_timer_for_task_in_tx(
                        tx,
                        self.ids.as_ref(),
                        &task.id,
                        now_utc,
                        &settings.device_id,
                    )?
                    .is_some()
                    {
                        timer_stopped = true;
                    }
                    if input.cancel_unfinished {
                        let old_status = task.status.as_str().to_string();
                        plan_repo::update_plan_task_execution_status_in_tx(
                            tx,
                            &task.id,
                            task.version,
                            TaskStatus::Cancelled,
                            None,
                            Some(&now_iso),
                            &now_iso,
                        )?;
                        task_event_repo::insert(
                            tx,
                            &TaskEvent {
                                id: self.ids.next_id().to_string(),
                                task_execution_id: task.id,
                                event_type: TaskEventType::StatusChanged,
                                old_value: Some(old_status),
                                new_value: Some("cancelled".into()),
                                occurred_at: now_iso.clone(),
                                device_id: settings.device_id.clone(),
                            },
                        )?;
                        tasks_changed = true;
                    }
                }
            }

            let prev_session_ver = session.version;
            session.status = SessionStatus::Closed;
            session.closed_at = Some(now_iso.clone());
            if let Some(notes) = normalize_optional_text(input.notes) {
                session.notes = Some(notes);
            }
            session.updated_at = now_iso.clone();
            session.version += 1;

            let closed_session = plan_repo::close_session(tx, prev_session_ver, &session)?;

            let mut enrollment = plan_repo::get_enrollment(tx, &closed_session.enrollment_id)?;
            if closed_session.session_kind == SessionKind::Progression
                && let Some(next_day) = plan_repo::find_next_active_day_number(
                    tx,
                    &closed_session.plan_id,
                    closed_session.day_number,
                )?
            {
                let prev_enr_ver = enrollment.version;
                enrollment.current_day_number = next_day;
                enrollment.updated_at = now_iso.clone();
                enrollment.version += 1;
                enrollment = plan_repo::update_enrollment(tx, prev_enr_ver, &enrollment)?;
            }

            self.record_activity(
                tx,
                ActivityEntityType::PlanDaySession,
                &closed_session.id,
                "closed",
                Some("active".into()),
                Some("closed".into()),
                now_iso,
                settings.device_id,
            )?;

            let detail = Self::build_session_detail(tx, closed_session, enrollment)?;
            Ok((detail, tasks_changed, timer_stopped))
        })
    }

    pub fn list_active_plan_sessions(&self) -> AppResult<Vec<PlanSessionDetail>> {
        self.db.read(|conn| {
            let sessions = plan_repo::list_active_sessions(conn)?;
            let mut details = Vec::with_capacity(sessions.len());
            for session in sessions {
                let enrollment = plan_repo::get_enrollment(conn, &session.enrollment_id)?;
                details.push(Self::build_session_detail(conn, session, enrollment)?);
            }
            Ok(details)
        })
    }

    pub fn list_plan_enrollments(
        &self,
        plan_id: Option<&str>,
    ) -> AppResult<Vec<PlanEnrollmentSummary>> {
        self.db
            .read(|conn| plan_repo::list_enrollment_summaries(conn, plan_id))
    }

    pub fn list_enrollment_sessions(&self, enrollment_id: &str) -> AppResult<Vec<PlanDaySession>> {
        self.db
            .read(|conn| plan_repo::list_sessions_for_enrollment(conn, enrollment_id))
    }

    pub fn get_plan_session_detail(&self, session_id: &str) -> AppResult<PlanSessionDetail> {
        self.db.read(|conn| {
            let session = plan_repo::get_session(conn, session_id)?;
            let enrollment = plan_repo::get_enrollment(conn, &session.enrollment_id)?;
            Self::build_session_detail(conn, session, enrollment)
        })
    }

    pub fn set_plan_task_status(
        &self,
        task_id: &str,
        status: TaskStatus,
    ) -> AppResult<(TaskExecution, bool)> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;

            let existing = plan_repo::get_plan_task_execution(tx, task_id)?;
            if existing.source != TaskSource::Plan {
                return Err(AppError::Validation(
                    "Only plan task executions can be updated via set_plan_task_status".into(),
                ));
            }
            plan_repo::ensure_plan_task_session_active(tx, &existing)?;
            validate_manual_status_transition(existing.status, status)?;

            if existing.status == status {
                return Ok((existing, false));
            }

            let mut timer_stopped = false;
            if matches!(status, TaskStatus::Done | TaskStatus::Cancelled)
                && timer_ops::stop_timer_for_task_in_tx(
                    tx,
                    self.ids.as_ref(),
                    &existing.id,
                    now_utc,
                    &settings.device_id,
                )?
                .is_some()
            {
                timer_stopped = true;
            }

            let (completed_at, cancelled_at) = match status {
                TaskStatus::Done => (Some(now_iso.as_str()), None),
                TaskStatus::Cancelled => (None, Some(now_iso.as_str())),
                TaskStatus::Todo | TaskStatus::InProgress => (None, None),
                TaskStatus::Missed | TaskStatus::Skipped => {
                    return Err(AppError::InvalidTransition(
                        "Plan tasks cannot transition to missed or skipped".into(),
                    ));
                }
            };

            let saved = plan_repo::update_plan_task_execution_status_in_tx(
                tx,
                &existing.id,
                existing.version,
                status,
                completed_at,
                cancelled_at,
                &now_iso,
            )?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: saved.id.clone(),
                    event_type: TaskEventType::StatusChanged,
                    old_value: Some(existing.status.as_str().to_string()),
                    new_value: Some(saved.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok((saved, timer_stopped))
        })
    }
}

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::Serialize;

use crate::application::timer_ops;
use crate::domain::clock::{Clock, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::task::{
    CreateTaskInput, RescheduleTaskInput, TaskEvent, TaskEventType, TaskExecution, TaskFilter,
    TaskSource, TaskStatus, UpdateTaskInput, validate_optional_date,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{settings_repo, task_event_repo, task_repo};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleSnapshot<'a> {
    scheduled_date: &'a Option<String>,
    planned_start: &'a Option<String>,
    planned_end: &'a Option<String>,
}

/// Application service for manual task CRUD, transitions, rescheduling, and audit logging.
pub struct TaskService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl TaskService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn create_task(&self, input: CreateTaskInput) -> AppResult<TaskExecution> {
        let now_iso = self.clock.now_utc_iso();
        let task_id = self.ids.next_id().to_string();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let validated_date = validate_optional_date(input.scheduled_date.as_deref())?;
            let sort_order = match input.sort_order {
                Some(order) => order,
                None => task_repo::next_sort_order(tx, validated_date.as_deref())?,
            };

            let mut prepared_input = input;
            prepared_input.sort_order = Some(sort_order);

            let task = TaskExecution::new_manual(
                task_id,
                prepared_input,
                settings.default_priority,
                settings.default_rollover_policy,
                now_iso.clone(),
            )?;
            crate::application::organization_service::validate_relationship_targets(
                tx,
                task.area_id.as_deref(),
                task.project_id.as_deref(),
                task.goal_id.as_deref(),
            )?;

            let saved = task_repo::insert_manual(tx, &task)?;
            let new_json = serde_json::to_string(&saved).ok();
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: event_id,
                    task_execution_id: saved.id.clone(),
                    event_type: TaskEventType::Created,
                    old_value: None,
                    new_value: new_json,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn get_task(&self, id: &str) -> AppResult<TaskExecution> {
        self.db.read(|tx| task_repo::get(tx, id, false))
    }

    pub fn list_tasks(&self, mut filter: TaskFilter) -> AppResult<Vec<TaskExecution>> {
        filter.scheduled_date = validate_optional_date(filter.scheduled_date.as_deref())?;
        filter.scheduled_date_from = validate_optional_date(filter.scheduled_date_from.as_deref())?;
        filter.scheduled_date_to = validate_optional_date(filter.scheduled_date_to.as_deref())?;
        if let (Some(from), Some(to)) = (
            filter.scheduled_date_from.as_deref(),
            filter.scheduled_date_to.as_deref(),
        ) && to < from
        {
            return Err(AppError::Validation(
                "scheduled_date_to cannot be earlier than scheduled_date_from.".into(),
            ));
        }
        self.db.read(|tx| task_repo::list(tx, &filter))
    }

    pub fn list_task_events(&self, task_id: &str) -> AppResult<Vec<TaskEvent>> {
        self.db.read(|tx| {
            let _ = task_repo::get(tx, task_id, true)?;
            task_event_repo::list_for_task(tx, task_id)
        })
    }

    pub fn update_task(&self, input: UpdateTaskInput) -> AppResult<TaskExecution> {
        let now_iso = self.clock.now_utc_iso();
        let update_event_id = self.ids.next_id().to_string();
        let reschedule_event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, &input.id, true)?;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;

            let ordinary_changed = existing.title != updated.title
                || existing.description != updated.description
                || existing.priority != updated.priority
                || existing.estimated_minutes != updated.estimated_minutes
                || existing.notes != updated.notes
                || existing.rollover_policy != updated.rollover_policy
                || existing.area_id != updated.area_id
                || existing.project_id != updated.project_id
                || existing.goal_id != updated.goal_id;

            let scheduling_changed = existing.scheduled_date != updated.scheduled_date
                || existing.planned_start != updated.planned_start
                || existing.planned_end != updated.planned_end;

            if !ordinary_changed && !scheduling_changed {
                return Ok(existing);
            }

            crate::application::organization_service::validate_relationship_targets(
                tx,
                if updated.area_id != existing.area_id {
                    updated.area_id.as_deref()
                } else {
                    None
                },
                if updated.project_id != existing.project_id {
                    updated.project_id.as_deref()
                } else {
                    None
                },
                if updated.goal_id != existing.goal_id {
                    updated.goal_id.as_deref()
                } else {
                    None
                },
            )?;

            let saved = task_repo::update_manual(tx, &updated)?;

            if ordinary_changed {
                task_event_repo::insert(
                    tx,
                    &TaskEvent {
                        id: update_event_id,
                        task_execution_id: saved.id.clone(),
                        event_type: TaskEventType::Updated,
                        old_value: serde_json::to_string(&existing).ok(),
                        new_value: serde_json::to_string(&saved).ok(),
                        occurred_at: now_iso.clone(),
                        device_id: settings.device_id.clone(),
                    },
                )?;
            }

            if scheduling_changed {
                let old_sched = ScheduleSnapshot {
                    scheduled_date: &existing.scheduled_date,
                    planned_start: &existing.planned_start,
                    planned_end: &existing.planned_end,
                };
                let new_sched = ScheduleSnapshot {
                    scheduled_date: &saved.scheduled_date,
                    planned_start: &saved.planned_start,
                    planned_end: &saved.planned_end,
                };
                task_event_repo::insert(
                    tx,
                    &TaskEvent {
                        id: reschedule_event_id,
                        task_execution_id: saved.id.clone(),
                        event_type: TaskEventType::Rescheduled,
                        old_value: serde_json::to_string(&old_sched).ok(),
                        new_value: serde_json::to_string(&new_sched).ok(),
                        occurred_at: now_iso,
                        device_id: settings.device_id,
                    },
                )?;
            }

            Ok(saved)
        })
    }

    pub fn set_task_status(&self, id: &str, status: TaskStatus) -> AppResult<TaskExecution> {
        let (task, _) = self.set_task_status_with_timer_info(id, status)?;
        Ok(task)
    }

    /// Sets manual task status inside a single transaction, stopping any active timer on `Done`/`Cancelled`.
    pub fn set_task_status_with_timer_info(
        &self,
        id: &str,
        status: TaskStatus,
    ) -> AppResult<(TaskExecution, bool)> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, id, true)?;
            let updated = existing
                .clone()
                .apply_status_transition(status, now_iso.clone())?;
            let saved = task_repo::update_manual(tx, &updated)?;

            let stopped_timer = if matches!(status, TaskStatus::Done | TaskStatus::Cancelled) {
                timer_ops::stop_timer_for_task_in_tx(
                    tx,
                    self.ids.as_ref(),
                    &saved.id,
                    now_utc,
                    &settings.device_id,
                )?
                .is_some()
            } else {
                false
            };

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
            Ok((saved, stopped_timer))
        })
    }

    pub fn reschedule_task(&self, input: RescheduleTaskInput) -> AppResult<TaskExecution> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, &input.id, true)?;
            let updated = existing.clone().apply_reschedule(input, now_iso.clone())?;

            let scheduling_changed = existing.scheduled_date != updated.scheduled_date
                || existing.planned_start != updated.planned_start
                || existing.planned_end != updated.planned_end;

            if !scheduling_changed {
                return Ok(existing);
            }

            let saved = task_repo::update_manual(tx, &updated)?;

            let old_sched = ScheduleSnapshot {
                scheduled_date: &existing.scheduled_date,
                planned_start: &existing.planned_start,
                planned_end: &existing.planned_end,
            };
            let new_sched = ScheduleSnapshot {
                scheduled_date: &saved.scheduled_date,
                planned_start: &saved.planned_start,
                planned_end: &saved.planned_end,
            };

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: event_id,
                    task_execution_id: saved.id.clone(),
                    event_type: TaskEventType::Rescheduled,
                    old_value: serde_json::to_string(&old_sched).ok(),
                    new_value: serde_json::to_string(&new_sched).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn delete_task(&self, id: &str) -> AppResult<()> {
        let _ = self.delete_task_with_timer_info(id)?;
        Ok(())
    }

    /// Soft-deletes a manual task inside a single transaction, stopping any active timer on it first.
    pub fn delete_task_with_timer_info(&self, id: &str) -> AppResult<bool> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, id, true)?;
            existing.ensure_mutable_manual()?;

            let stopped_timer = timer_ops::stop_timer_for_task_in_tx(
                tx,
                self.ids.as_ref(),
                &existing.id,
                now_utc,
                &settings.device_id,
            )?
            .is_some();

            task_repo::soft_delete_manual(tx, id, existing.version, &now_iso)?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: existing.id,
                    event_type: TaskEventType::Deleted,
                    old_value: Some(existing.status.as_str().to_string()),
                    new_value: None,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(stopped_timer)
        })
    }

    pub fn restore_task(&self, id: &str) -> AppResult<TaskExecution> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, id, true)?;
            if existing.source != TaskSource::Manual {
                return Err(AppError::Validation(
                    "Only manual tasks can be restored by manual task operations.".into(),
                ));
            }
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Task is not deleted.".into()));
            }

            let restored = task_repo::restore_manual(tx, id, existing.version, &now_iso)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: event_id,
                    task_execution_id: restored.id.clone(),
                    event_type: TaskEventType::Restored,
                    old_value: None,
                    new_value: Some(restored.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(restored)
        })
    }

    pub fn duplicate_task(&self, id: &str) -> AppResult<TaskExecution> {
        let now_iso = self.clock.now_utc_iso();
        let new_task_id = self.ids.next_id().to_string();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, id, true)?;
            existing.ensure_mutable_manual()?;
            let sort_order = task_repo::next_sort_order(tx, existing.scheduled_date.as_deref())?;
            let duplicate =
                existing.duplicate_as_manual(new_task_id, sort_order, now_iso.clone())?;
            let saved = task_repo::insert_manual(tx, &duplicate)?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: event_id,
                    task_execution_id: saved.id.clone(),
                    event_type: TaskEventType::Created,
                    old_value: Some(existing.id),
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn reorder_tasks(&self, task_ids: Vec<String>) -> AppResult<()> {
        if task_ids.is_empty() {
            return Err(AppError::Validation(
                "Task order list cannot be empty.".into(),
            ));
        }

        let mut seen = HashSet::with_capacity(task_ids.len());
        for id in &task_ids {
            if !seen.insert(id) {
                return Err(AppError::Validation(
                    "Task order list contains duplicate IDs.".into(),
                ));
            }
        }

        let now_iso = self.clock.now_utc_iso();
        let mut event_ids: Vec<String> = Vec::with_capacity(task_ids.len());
        for _ in &task_ids {
            event_ids.push(self.ids.next_id().to_string());
        }

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let first = task_repo::get(tx, &task_ids[0], true)?;
            first.ensure_mutable_manual()?;

            let group_date = first.scheduled_date.as_deref();
            let group_tasks = task_repo::list_active_manual_for_schedule_group(tx, group_date)?;
            let group_by_id: HashMap<String, TaskExecution> = group_tasks
                .into_iter()
                .map(|task| (task.id.clone(), task))
                .collect();

            for id in &task_ids {
                if !group_by_id.contains_key(id) {
                    let other = task_repo::get(tx, id, true)?;
                    other.ensure_mutable_manual()?;
                    return Err(AppError::Validation(
                        "All reordered tasks must belong to the same schedule group.".into(),
                    ));
                }
            }

            if task_ids.len() != group_by_id.len() {
                return Err(AppError::Validation(
                    "Reorder request must include every active manual task in the schedule group."
                        .into(),
                ));
            }

            for (idx, id) in task_ids.iter().enumerate() {
                let existing = &group_by_id[id];
                let new_order = i32::try_from(idx)
                    .map_err(|_| AppError::Validation("Too many tasks to reorder.".into()))?;

                if existing.sort_order != new_order {
                    task_repo::update_sort_order_manual(
                        tx,
                        id,
                        new_order,
                        existing.version,
                        &now_iso,
                    )?;
                    task_event_repo::insert(
                        tx,
                        &TaskEvent {
                            id: event_ids[idx].clone(),
                            task_execution_id: existing.id.clone(),
                            event_type: TaskEventType::Updated,
                            old_value: Some(format!("sort_order:{}", existing.sort_order)),
                            new_value: Some(format!("sort_order:{new_order}")),
                            occurred_at: now_iso.clone(),
                            device_id: settings.device_id.clone(),
                        },
                    )?;
                }
            }
            Ok(())
        })
    }
}

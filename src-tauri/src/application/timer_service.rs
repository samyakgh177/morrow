use std::sync::Arc;

use chrono::DateTime;
use serde::Serialize;

use crate::application::timer_ops;
use crate::domain::clock::{Clock, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::task::{TaskEvent, TaskEventType};
use crate::domain::time_log::{
    ActiveTimerView, CreateManualTimeLogInput, SwitchTimerOutcome, TaskTimeLog, TaskTimeSummary,
    TimeLogEntryType, TimerStartOutcome, UpdateManualTimeLogInput, normalize_optional_note,
    validate_manual_interval,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{
    plan_repo, settings_repo, task_event_repo, task_repo, time_log_repo,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualTimeLoggedPayload<'a> {
    time_log_id: &'a str,
    start_at: &'a str,
    end_at: &'a str,
    duration_seconds: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualTimeAuditSnapshot<'a> {
    time_log_id: &'a str,
    start_at: &'a str,
    end_at: Option<&'a str>,
    duration_seconds: Option<i32>,
    note: Option<&'a str>,
}

/// Application service for focus timer lifecycle and manual time-entry management.
pub struct TimerService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl TimerService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn start_timer(
        &self,
        task_execution_id: &str,
        note: Option<String>,
    ) -> AppResult<TimerStartOutcome> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let settings = settings_repo::get(tx)?;
            timer_ops::start_timer_in_tx(
                tx,
                self.ids.as_ref(),
                task_execution_id,
                note,
                now_utc,
                &settings.device_id,
            )
        })
    }

    pub fn stop_active_timer(&self, note: Option<String>) -> AppResult<TaskTimeLog> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let settings = settings_repo::get(tx)?;
            timer_ops::stop_active_timer_in_tx(
                tx,
                self.ids.as_ref(),
                note,
                now_utc,
                &settings.device_id,
            )
        })
    }

    pub fn switch_timer(
        &self,
        target_task_execution_id: &str,
        note_for_stopped: Option<String>,
    ) -> AppResult<SwitchTimerOutcome> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let settings = settings_repo::get(tx)?;

            let stopped_log = if let Some(running) = time_log_repo::get_active(tx)? {
                if running.task_execution_id == target_task_execution_id {
                    return Err(AppError::Validation(
                        "Timer is already running on this task.".into(),
                    ));
                }
                Some(timer_ops::stop_active_timer_in_tx(
                    tx,
                    self.ids.as_ref(),
                    note_for_stopped,
                    now_utc,
                    &settings.device_id,
                )?)
            } else {
                None
            };

            let started = timer_ops::start_timer_in_tx(
                tx,
                self.ids.as_ref(),
                target_task_execution_id,
                None,
                now_utc,
                &settings.device_id,
            )?;

            Ok(SwitchTimerOutcome {
                stopped_log,
                active_timer: started.active_timer,
                task_status_changed: started.task_status_changed,
            })
        })
    }

    pub fn get_active_timer(&self) -> AppResult<Option<ActiveTimerView>> {
        self.db.read(|conn| {
            let Some(active) = time_log_repo::get_active(conn)? else {
                return Ok(None);
            };
            let task = task_repo::get(conn, &active.task_execution_id, false)?;
            let accumulated_closed_seconds =
                time_log_repo::sum_closed_seconds_for_task(conn, &task.id)?;
            let now_iso = format_utc_ms(self.clock.now_utc());

            Ok(Some(ActiveTimerView {
                time_log: active,
                task_title: task.title,
                task_source: task.source,
                task_status: task.status,
                server_now_utc: now_iso,
                accumulated_closed_seconds,
            }))
        })
    }

    pub fn create_manual_time_log(
        &self,
        input: CreateManualTimeLogInput,
    ) -> AppResult<TaskTimeLog> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_ms =
                DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);
            let now_iso = format_utc_ms(now_ms);
            let settings = settings_repo::get(tx)?;
            if settings.device_id.trim().is_empty() {
                return Err(AppError::Validation(
                    "Device ID is required for task audit events.".into(),
                ));
            }

            let task = task_repo::get(tx, &input.task_execution_id, false)?;
            task.ensure_timer_eligible()?;
            plan_repo::ensure_plan_task_session_active(tx, &task)?;

            let validated = validate_manual_interval(&input.start_at, &input.end_at, now_ms)?;
            if time_log_repo::has_overlap_for_closed_interval(
                tx,
                &validated.start_at_iso,
                &validated.end_at_iso,
                None,
            )? {
                return Err(AppError::TimeOverlap(
                    "Manual time entry overlaps an existing time log.".into(),
                ));
            }

            let log = TaskTimeLog {
                id: self.ids.next_id().to_string(),
                task_execution_id: task.id.clone(),
                entry_type: TimeLogEntryType::Manual,
                start_at: validated.start_at_iso.clone(),
                end_at: Some(validated.end_at_iso.clone()),
                duration_seconds: Some(validated.duration_seconds),
                note: normalize_optional_note(input.note),
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
                deleted_at: None,
                version: 1,
            };

            let saved = time_log_repo::insert(tx, &log)?;
            let payload = serde_json::to_string(&ManualTimeLoggedPayload {
                time_log_id: &saved.id,
                start_at: &saved.start_at,
                end_at: &validated.end_at_iso,
                duration_seconds: validated.duration_seconds,
            })
            .map_err(|_| {
                AppError::Validation("Failed to serialize manual_time_logged payload.".into())
            })?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: task.id,
                    event_type: TaskEventType::ManualTimeLogged,
                    old_value: None,
                    new_value: Some(payload),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(saved)
        })
    }

    pub fn update_manual_time_log(
        &self,
        input: UpdateManualTimeLogInput,
    ) -> AppResult<TaskTimeLog> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_ms =
                DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);
            let now_iso = format_utc_ms(now_ms);
            let settings = settings_repo::get(tx)?;
            if settings.device_id.trim().is_empty() {
                return Err(AppError::Validation(
                    "Device ID is required for task audit events.".into(),
                ));
            }

            let existing = time_log_repo::get(tx, &input.id)?;
            if existing.entry_type != TimeLogEntryType::Manual {
                return Err(AppError::Validation(
                    "Only manual time entries can be edited directly.".into(),
                ));
            }
            if existing.version != input.expected_version {
                return Err(AppError::Validation(
                    "Manual time entry was modified concurrently.".into(),
                ));
            }
            let task = task_repo::get(tx, &existing.task_execution_id, false)?;
            plan_repo::ensure_plan_task_session_active(tx, &task)?;

            let raw_start = input.start_at.unwrap_or_else(|| existing.start_at.clone());
            let raw_end = input
                .end_at
                .unwrap_or_else(|| existing.end_at.clone().unwrap_or_default());
            let validated = validate_manual_interval(&raw_start, &raw_end, now_ms)?;

            let updated_note = match input.note {
                Some(opt) => normalize_optional_note(opt),
                None => existing.note.clone(),
            };

            if time_log_repo::has_overlap_for_closed_interval(
                tx,
                &validated.start_at_iso,
                &validated.end_at_iso,
                Some(&existing.id),
            )? {
                return Err(AppError::TimeOverlap(
                    "Updated manual time entry overlaps an existing time log.".into(),
                ));
            }

            let saved = time_log_repo::update_manual(
                tx,
                &existing.id,
                input.expected_version,
                &validated,
                updated_note,
                &now_iso,
            )?;

            let old_snapshot = serde_json::to_string(&ManualTimeAuditSnapshot {
                time_log_id: &existing.id,
                start_at: &existing.start_at,
                end_at: existing.end_at.as_deref(),
                duration_seconds: existing.duration_seconds,
                note: existing.note.as_deref(),
            })
            .ok();
            let new_snapshot = serde_json::to_string(&ManualTimeAuditSnapshot {
                time_log_id: &saved.id,
                start_at: &saved.start_at,
                end_at: saved.end_at.as_deref(),
                duration_seconds: saved.duration_seconds,
                note: saved.note.as_deref(),
            })
            .ok();

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: saved.task_execution_id.clone(),
                    event_type: TaskEventType::ManualTimeUpdated,
                    old_value: old_snapshot,
                    new_value: new_snapshot,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(saved)
        })
    }

    pub fn delete_manual_time_log(&self, id: &str, expected_version: i32) -> AppResult<()> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            if settings.device_id.trim().is_empty() {
                return Err(AppError::Validation(
                    "Device ID is required for task audit events.".into(),
                ));
            }

            let existing = time_log_repo::get(tx, id)?;
            if existing.entry_type != TimeLogEntryType::Manual {
                return Err(AppError::Validation(
                    "Only manual time entries can be deleted.".into(),
                ));
            }
            let task = task_repo::get(tx, &existing.task_execution_id, false)?;
            plan_repo::ensure_plan_task_session_active(tx, &task)?;

            time_log_repo::soft_delete_manual(tx, id, expected_version, &now_iso)?;

            let old_snapshot = serde_json::to_string(&ManualTimeAuditSnapshot {
                time_log_id: &existing.id,
                start_at: &existing.start_at,
                end_at: existing.end_at.as_deref(),
                duration_seconds: existing.duration_seconds,
                note: existing.note.as_deref(),
            })
            .ok();

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: existing.task_execution_id,
                    event_type: TaskEventType::ManualTimeDeleted,
                    old_value: old_snapshot,
                    new_value: None,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(())
        })
    }

    pub fn list_task_time_logs(&self, task_execution_id: &str) -> AppResult<Vec<TaskTimeLog>> {
        self.db
            .read(|conn| time_log_repo::list_for_task(conn, task_execution_id))
    }

    pub fn get_task_time_summary(&self, task_execution_id: &str) -> AppResult<TaskTimeSummary> {
        self.db.read(|conn| {
            let _ = task_repo::get(conn, task_execution_id, false)?;
            let accumulated_closed_seconds =
                time_log_repo::sum_closed_seconds_for_task(conn, task_execution_id)?;
            let active_timer = time_log_repo::get_active_for_task(conn, task_execution_id)?;
            let logs = time_log_repo::list_for_task(conn, task_execution_id)?;

            Ok(TaskTimeSummary {
                task_execution_id: task_execution_id.to_string(),
                accumulated_closed_seconds,
                active_timer,
                logs,
            })
        })
    }
}

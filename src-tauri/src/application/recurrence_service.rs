use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use crate::application::timer_ops;
use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::{Clock, compute_logical_day, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::recurrence::{
    CreateRecurringTaskInput, DEFAULT_RECURRENCE_HORIZON_DAYS, MAX_CATCHUP_BATCH_SIZE,
    MAX_MISSED_BATCH_SIZE, OccurrenceStatusOutcome, RecurrenceEditScope,
    RecurrenceEvaluationResult, RecurrenceRule, RecurringSeriesView, RecurringTask,
    RecurringTaskStatus, RuleFieldsRef, UpdateRecurringOccurrenceInput, UpdateRecurringSeriesInput,
    expand_rule_range, normalize_weekdays, parse_date, validate_create_recurring_input,
    validate_recurring_status_transition, validate_rule_fields,
};
use crate::domain::settings::{MissedPolicy, RolloverPolicy};
use crate::domain::task::{
    TaskEvent, TaskEventType, TaskExecution, TaskSource, TaskStatus, normalize_optional_text,
    validate_optional_date, validate_optional_estimate, validate_optional_time,
    validate_planned_time_range, validate_title,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{
    activity_event_repo, recurrence_repo, settings_repo, task_event_repo, task_repo,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleSnapshot<'a> {
    scheduled_date: &'a Option<String>,
    planned_start: &'a Option<String>,
    planned_end: &'a Option<String>,
}

/// Application service for recurring task definitions, rules, bounded catch-up,
/// missed-policy evaluation, edit scopes, and occurrence lifecycle.
pub struct RecurrenceService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl RecurrenceService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn create_recurring_task(
        &self,
        input: CreateRecurringTaskInput,
    ) -> AppResult<RecurringSeriesView> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;

            let area_id = input.area_id.clone();
            let project_id = input.project_id.clone();
            let goal_id = input.goal_id.clone();

            let validated = validate_create_recurring_input(
                input,
                settings.default_priority,
                settings.default_missed_policy,
                &settings.timezone.to_string(),
            )?;

            let recurring_task_id = self.ids.next_id().to_string();
            let rule_id = self.ids.next_id().to_string();

            let def = RecurringTask {
                id: recurring_task_id.clone(),
                title: validated.title,
                description: validated.description,
                priority: validated.priority,
                planned_start: validated.planned_start,
                planned_end: validated.planned_end,
                estimated_minutes: validated.estimated_minutes,
                notes: validated.notes,
                area_id,
                project_id,
                goal_id,
                status: RecurringTaskStatus::Active,
                missed_policy: validated.missed_policy,
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
                deleted_at: None,
                version: 1,
            };

            let rule = RecurrenceRule {
                id: rule_id,
                recurring_task_id,
                frequency: validated.frequency,
                interval_value: validated.interval_value,
                weekdays: validated.weekdays,
                month_day: validated.month_day,
                month_last_day: validated.month_last_day,
                timezone: validated.timezone,
                start_date: validated.start_date,
                end_date: validated.end_date,
                max_occurrences: validated.max_occurrences,
                catchup_cursor_date: None,
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
                version: 1,
            };

            crate::application::organization_service::validate_relationship_targets(
                tx,
                def.area_id.as_deref(),
                def.project_id.as_deref(),
                def.goal_id.as_deref(),
            )?;

            let created = recurrence_repo::insert_definition_and_rule(tx, &def, &rule)?;
            let clock_cfg = settings.clock_config()?;
            let horizon_days =
                i64::from(settings.recurrence_horizon_days).max(DEFAULT_RECURRENCE_HORIZON_DAYS);
            let _ = self.generate_for_series_in_tx(
                tx,
                &created,
                now_utc,
                &now_iso,
                clock_cfg.day_start_time,
                horizon_days,
                &settings.device_id,
            )?;

            recurrence_repo::get_series(tx, &created.definition.id, false)
        })
    }

    pub fn get_recurring_series(&self, recurring_task_id: &str) -> AppResult<RecurringSeriesView> {
        self.db
            .read(|conn| recurrence_repo::get_series(conn, recurring_task_id, false))
    }

    pub fn list_recurring_series(
        &self,
        include_deleted: bool,
        status_filter: Option<RecurringTaskStatus>,
    ) -> AppResult<Vec<RecurringSeriesView>> {
        self.db
            .read(|conn| recurrence_repo::list_series(conn, include_deleted, status_filter))
    }

    pub fn list_occurrences_for_series(
        &self,
        recurring_task_id: &str,
        include_deleted: bool,
    ) -> AppResult<Vec<TaskExecution>> {
        self.db.read(|conn| {
            let _ = recurrence_repo::get_series(conn, recurring_task_id, include_deleted)?;
            recurrence_repo::list_occurrences_for_series(conn, recurring_task_id, include_deleted)
        })
    }

    /// Runs bounded historical catch-up, future rolling horizon generation, and bounded missed-policy evaluation.
    pub fn evaluate_and_generate(&self) -> AppResult<RecurrenceEvaluationResult> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let clock_cfg = settings.clock_config()?;
            let horizon_days =
                i64::from(settings.recurrence_horizon_days).max(DEFAULT_RECURRENCE_HORIZON_DAYS);

            let active_series =
                recurrence_repo::list_series(tx, false, Some(RecurringTaskStatus::Active))?;

            let mut generated_count: i32 = 0;
            let mut catchup_remaining = false;

            for series in &active_series {
                let (gen_count, has_more) = self.generate_for_series_in_tx(
                    tx,
                    series,
                    now_utc,
                    &now_iso,
                    clock_cfg.day_start_time,
                    horizon_days,
                    &settings.device_id,
                )?;
                generated_count += gen_count;
                if has_more {
                    catchup_remaining = true;
                }
            }

            let global_logical_today =
                compute_logical_day(now_utc, clock_cfg.timezone, clock_cfg.day_start_time)
                    .format("%Y-%m-%d")
                    .to_string();

            let missed_candidates = recurrence_repo::list_missed_transition_candidates(
                tx,
                &global_logical_today,
                MAX_MISSED_BATCH_SIZE,
            )?;

            let mut auto_missed_count: i32 = 0;
            let mut auto_skipped_count: i32 = 0;
            let mut stopped_active_timer = false;

            for (mut occ, policy) in missed_candidates {
                if timer_ops::stop_timer_for_task_in_tx(
                    tx,
                    self.ids.as_ref(),
                    &occ.id,
                    now_utc,
                    &settings.device_id,
                )?
                .is_some()
                {
                    stopped_active_timer = true;
                }

                let old_status = occ.status;
                let (next_status, event_type) = match policy {
                    MissedPolicy::KeepAsMissed => (TaskStatus::Missed, TaskEventType::Missed),
                    MissedPolicy::Skip => (TaskStatus::Skipped, TaskEventType::Skipped),
                    MissedPolicy::Ask => unreachable!("excluded by SQL filter"),
                };

                occ.status = next_status;
                occ.updated_at = now_iso.clone();
                let saved = recurrence_repo::update_recurring_occurrence(tx, &occ)?;

                task_event_repo::insert(
                    tx,
                    &TaskEvent {
                        id: self.ids.next_id().to_string(),
                        task_execution_id: saved.id,
                        event_type,
                        old_value: Some(old_status.as_str().to_string()),
                        new_value: Some(next_status.as_str().to_string()),
                        occurred_at: now_iso.clone(),
                        device_id: settings.device_id.clone(),
                    },
                )?;

                match policy {
                    MissedPolicy::KeepAsMissed => auto_missed_count += 1,
                    MissedPolicy::Skip => auto_skipped_count += 1,
                    MissedPolicy::Ask => {}
                }
            }

            let pending_missed_prompts = recurrence_repo::list_pending_ask_prompts(
                tx,
                &global_logical_today,
                MAX_MISSED_BATCH_SIZE,
            )?;

            Ok(RecurrenceEvaluationResult {
                generated_count,
                auto_missed_count,
                auto_skipped_count,
                catchup_remaining,
                pending_missed_prompts,
                stopped_active_timer,
            })
        })
    }

    pub fn pause_series(&self, recurring_task_id: &str) -> AppResult<RecurringSeriesView> {
        self.set_series_status(recurring_task_id, RecurringTaskStatus::Paused)
    }

    pub fn resume_series(&self, recurring_task_id: &str) -> AppResult<RecurringSeriesView> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let mut series = recurrence_repo::get_series(tx, recurring_task_id, false)?;
            series.definition.status = RecurringTaskStatus::Active;
            series.definition.updated_at = now_iso.clone();
            let updated_def = recurrence_repo::update_definition(tx, &series.definition)?;
            series.definition = updated_def;

            let clock_cfg = settings.clock_config()?;
            let horizon_days =
                i64::from(settings.recurrence_horizon_days).max(DEFAULT_RECURRENCE_HORIZON_DAYS);
            let _ = self.generate_for_series_in_tx(
                tx,
                &series,
                now_utc,
                &now_iso,
                clock_cfg.day_start_time,
                horizon_days,
                &settings.device_id,
            )?;

            recurrence_repo::get_series(tx, recurring_task_id, false)
        })
    }

    pub fn end_series(&self, recurring_task_id: &str) -> AppResult<RecurringSeriesView> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;

            let mut series = recurrence_repo::get_series(tx, recurring_task_id, false)?;
            if series.definition.status == RecurringTaskStatus::Ended {
                return Ok(series);
            }

            let old_status = series.definition.status.as_str().to_string();
            series.definition.status = RecurringTaskStatus::Ended;
            series.definition.updated_at = now_iso.clone();
            let updated_def = recurrence_repo::update_definition(tx, &series.definition)?;
            series.definition = updated_def;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: self.ids.next_id().to_string(),
                    entity_type: ActivityEntityType::RecurringTask.as_str().to_string(),
                    entity_id: series.definition.id.clone(),
                    event_type: "ended".to_string(),
                    old_value: Some(old_status),
                    new_value: Some(RecurringTaskStatus::Ended.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(series)
        })
    }

    pub fn delete_series(&self, recurring_task_id: &str) -> AppResult<()> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let logical_today = settings
                .clock_config()?
                .logical_day(now_utc)
                .format("%Y-%m-%d")
                .to_string();

            let existing = recurrence_repo::get_series(tx, recurring_task_id, true)?;
            if existing.definition.deleted_at.is_some() {
                return Ok(());
            }

            recurrence_repo::soft_delete_series(tx, recurring_task_id, &now_iso)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: self.ids.next_id().to_string(),
                    entity_type: ActivityEntityType::RecurringTask.as_str().to_string(),
                    entity_id: recurring_task_id.to_string(),
                    event_type: "deleted".to_string(),
                    old_value: Some(existing.definition.status.as_str().to_string()),
                    new_value: None,
                    occurred_at: now_iso.clone(),
                    device_id: settings.device_id.clone(),
                },
            )?;

            self.soft_delete_future_work_free_occurrences_by_origin_in_tx(
                tx,
                recurring_task_id,
                &logical_today,
                &now_iso,
                &settings.device_id,
            )?;
            Ok(())
        })
    }

    fn soft_delete_future_work_free_occurrences_by_origin_in_tx(
        &self,
        tx: &rusqlite::Transaction<'_>,
        recurring_task_id: &str,
        cutoff_date: &str,
        now_iso: &str,
        device_id: &str,
    ) -> AppResult<()> {
        let occurrences = recurrence_repo::list_future_work_free_todo_occurrences_by_origin(
            tx,
            recurring_task_id,
            cutoff_date,
        )?;
        for occ in occurrences {
            recurrence_repo::soft_delete_recurring_occurrence(
                tx,
                &occ.id,
                occ.version,
                now_iso,
            )?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: occ.id,
                    event_type: TaskEventType::Deleted,
                    old_value: Some(occ.status.as_str().to_string()),
                    new_value: None,
                    occurred_at: now_iso.to_string(),
                    device_id: device_id.to_string(),
                },
            )?;
        }
        Ok(())
    }

    fn set_series_status(
        &self,
        recurring_task_id: &str,
        next_status: RecurringTaskStatus,
    ) -> AppResult<RecurringSeriesView> {
        self.db.transaction(|tx| {
            let now_iso = format_utc_ms(self.clock.now_utc());
            let mut series = recurrence_repo::get_series(tx, recurring_task_id, false)?;
            series.definition.status = next_status;
            series.definition.updated_at = now_iso;
            let updated_def = recurrence_repo::update_definition(tx, &series.definition)?;
            series.definition = updated_def;
            Ok(series)
        })
    }

    pub fn set_occurrence_status(
        &self,
        occurrence_id: &str,
        next_status: TaskStatus,
    ) -> AppResult<OccurrenceStatusOutcome> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let mut occ = task_repo::get(tx, occurrence_id, false)?;

            if occ.source != TaskSource::Recurring {
                return Err(AppError::Validation(
                    "Only recurring task occurrences can be updated through RecurrenceService."
                        .into(),
                ));
            }

            validate_recurring_status_transition(occ.status, next_status)?;

            let stopped_active_timer = if matches!(
                next_status,
                TaskStatus::Done | TaskStatus::Cancelled | TaskStatus::Missed | TaskStatus::Skipped
            ) {
                timer_ops::stop_timer_for_task_in_tx(
                    tx,
                    self.ids.as_ref(),
                    &occ.id,
                    now_utc,
                    &settings.device_id,
                )?
                .is_some()
            } else {
                false
            };

            let old_status = occ.status;
            occ.status = next_status;
            match next_status {
                TaskStatus::Done => {
                    occ.completed_at = Some(now_iso.clone());
                    occ.cancelled_at = None;
                }
                TaskStatus::Cancelled => {
                    occ.cancelled_at = Some(now_iso.clone());
                    occ.completed_at = None;
                }
                TaskStatus::Todo | TaskStatus::InProgress | TaskStatus::Missed | TaskStatus::Skipped => {
                    occ.completed_at = None;
                    occ.cancelled_at = None;
                }
            }
            occ.updated_at = now_iso.clone();

            let saved = recurrence_repo::update_recurring_occurrence(tx, &occ)?;
            let event_type = match next_status {
                TaskStatus::Missed => TaskEventType::Missed,
                TaskStatus::Skipped => TaskEventType::Skipped,
                _ => TaskEventType::StatusChanged,
            };

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: saved.id.clone(),
                    event_type,
                    old_value: Some(old_status.as_str().to_string()),
                    new_value: Some(saved.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(OccurrenceStatusOutcome {
                occurrence: saved,
                stopped_active_timer,
            })
        })
    }

    pub fn delete_occurrence(&self, occurrence_id: &str) -> AppResult<bool> {
        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let occ = task_repo::get(tx, occurrence_id, false)?;
            if occ.source != TaskSource::Recurring {
                return Err(AppError::Validation(
                    "Only recurring task occurrences can be deleted here.".into(),
                ));
            }

            let stopped_timer = timer_ops::stop_timer_for_task_in_tx(
                tx,
                self.ids.as_ref(),
                &occ.id,
                now_utc,
                &settings.device_id,
            )?
            .is_some();

            recurrence_repo::soft_delete_recurring_occurrence(tx, &occ.id, occ.version, &now_iso)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: occ.id,
                    event_type: TaskEventType::Deleted,
                    old_value: Some(occ.status.as_str().to_string()),
                    new_value: None,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(stopped_timer)
        })
    }

    pub fn restore_occurrence(&self, occurrence_id: &str) -> AppResult<TaskExecution> {
        self.db.transaction(|tx| {
            let now_iso = format_utc_ms(self.clock.now_utc());
            let settings = settings_repo::get(tx)?;
            let restored = recurrence_repo::restore_recurring_occurrence(tx, occurrence_id, &now_iso)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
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

    /// `this_occurrence_only` edit: modifies a single recurring occurrence without altering its series or `original_date`.
    pub fn update_occurrence(
        &self,
        input: UpdateRecurringOccurrenceInput,
    ) -> AppResult<TaskExecution> {
        self.db.transaction(|tx| {
            let now_iso = format_utc_ms(self.clock.now_utc());
            let settings = settings_repo::get(tx)?;
            let existing = task_repo::get(tx, &input.occurrence_id, false)?;
            if existing.source != TaskSource::Recurring {
                return Err(AppError::Validation(
                    "Only recurring occurrences can be edited via update_occurrence.".into(),
                ));
            }

            let mut updated = existing.clone();
            if let Some(title) = input.title {
                updated.title = validate_title(&title)?;
            }
            if let Some(desc) = input.description {
                updated.description = normalize_optional_text(desc);
            }
            if let Some(priority) = input.priority {
                updated.priority = priority;
            }
            if let Some(date) = input.scheduled_date {
                updated.scheduled_date = validate_optional_date(Some(&date))?;
            }
            if let Some(ps) = input.planned_start {
                updated.planned_start = ps
                    .as_deref()
                    .map(|v| validate_optional_time(Some(v)))
                    .transpose()?
                    .flatten();
            }
            if let Some(pe) = input.planned_end {
                updated.planned_end = pe
                    .as_deref()
                    .map(|v| validate_optional_time(Some(v)))
                    .transpose()?
                    .flatten();
            }
            validate_planned_time_range(
                updated.planned_start.as_deref(),
                updated.planned_end.as_deref(),
            )?;
            if let Some(est) = input.estimated_minutes {
                validate_optional_estimate(est)?;
                updated.estimated_minutes = est;
            }
            if let Some(notes) = input.notes {
                updated.notes = normalize_optional_text(notes);
            }

            let scheduling_changed = existing.scheduled_date != updated.scheduled_date
                || existing.planned_start != updated.planned_start
                || existing.planned_end != updated.planned_end;
            let ordinary_changed = existing.title != updated.title
                || existing.description != updated.description
                || existing.priority != updated.priority
                || existing.estimated_minutes != updated.estimated_minutes
                || existing.notes != updated.notes;

            if !scheduling_changed && !ordinary_changed {
                return Ok(existing);
            }

            updated.updated_at = now_iso.clone();
            let saved = recurrence_repo::update_recurring_occurrence(tx, &updated)?;

            if ordinary_changed {
                task_event_repo::insert(
                    tx,
                    &TaskEvent {
                        id: self.ids.next_id().to_string(),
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
                        id: self.ids.next_id().to_string(),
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

    /// `this_and_future` and `entire_series_future_only` edits, preserving all occurrences
    /// before the anchor, all non-`todo` occurrences, and all `todo` occurrences with any `task_time_logs` row.
    pub fn update_series(&self, input: UpdateRecurringSeriesInput) -> AppResult<RecurringSeriesView> {
        if input.scope == RecurrenceEditScope::ThisOccurrenceOnly {
            return Err(AppError::Validation(
                "Use update_occurrence for this_occurrence_only edits.".into(),
            ));
        }

        self.db.transaction(|tx| {
            let now_utc = self.clock.now_utc();
            let now_iso = format_utc_ms(now_utc);
            let settings = settings_repo::get(tx)?;
            let series = recurrence_repo::get_series(tx, &input.recurring_task_id, false)?;

            let mut def = series.definition.clone();
            let mut rule = series.rule.clone();

            if let Some(title) = input.title {
                def.title = validate_title(&title)?;
            }
            if let Some(desc) = input.description {
                def.description = normalize_optional_text(desc);
            }
            if let Some(priority) = input.priority {
                def.priority = priority;
            }
            if let Some(ps) = input.planned_start {
                def.planned_start = ps
                    .as_deref()
                    .map(|v| validate_optional_time(Some(v)))
                    .transpose()?
                    .flatten();
            }
            if let Some(pe) = input.planned_end {
                def.planned_end = pe
                    .as_deref()
                    .map(|v| validate_optional_time(Some(v)))
                    .transpose()?
                    .flatten();
            }
            validate_planned_time_range(def.planned_start.as_deref(), def.planned_end.as_deref())?;
            if let Some(est) = input.estimated_minutes {
                validate_optional_estimate(est)?;
                def.estimated_minutes = est;
            }
            if let Some(notes) = input.notes {
                def.notes = normalize_optional_text(notes);
            }
            if let Some(mp) = input.missed_policy {
                def.missed_policy = mp;
            }
            if let Some(area_id) = input.area_id {
                def.area_id = normalize_optional_text(area_id);
            }
            if let Some(project_id) = input.project_id {
                def.project_id = normalize_optional_text(project_id);
            }
            if let Some(goal_id) = input.goal_id {
                def.goal_id = normalize_optional_text(goal_id);
            }
            crate::application::organization_service::validate_relationship_targets(
                tx,
                if def.area_id != series.definition.area_id {
                    def.area_id.as_deref()
                } else {
                    None
                },
                if def.project_id != series.definition.project_id {
                    def.project_id.as_deref()
                } else {
                    None
                },
                if def.goal_id != series.definition.goal_id {
                    def.goal_id.as_deref()
                } else {
                    None
                },
            )?;
            def.updated_at = now_iso.clone();

            if let Some(freq) = input.frequency {
                rule.frequency = freq;
            }
            if let Some(iv) = input.interval_value {
                rule.interval_value = iv;
            }
            if let Some(wd) = input.weekdays {
                rule.weekdays = normalize_weekdays(wd);
            }
            if let Some(md) = input.month_day {
                rule.month_day = md;
            }
            if let Some(mld) = input.month_last_day {
                rule.month_last_day = mld;
            }
            if let Some(tz) = input.timezone {
                rule.timezone = tz.trim().to_string();
            }
            if let Some(sd) = input.start_date {
                rule.start_date = sd;
            }
            if let Some(ed) = input.end_date {
                rule.end_date = ed;
            }
            if let Some(mo) = input.max_occurrences {
                rule.max_occurrences = mo;
            }

            let (_, _, rule_tz) = validate_rule_fields(&RuleFieldsRef {
                frequency: rule.frequency,
                interval_value: rule.interval_value,
                weekdays: &rule.weekdays,
                month_day: rule.month_day,
                month_last_day: rule.month_last_day,
                timezone: &rule.timezone,
                start_date: &rule.start_date,
                end_date: rule.end_date.as_deref(),
                max_occurrences: rule.max_occurrences,
            })?;

            let clock_cfg = settings.clock_config()?;
            let rule_logical_today =
                compute_logical_day(now_utc, rule_tz, clock_cfg.day_start_time);

            let effective_anchor = match input.scope {
                RecurrenceEditScope::ThisAndFuture => {
                    let raw = input.anchor_date.as_deref().ok_or_else(|| {
                        AppError::Validation(
                            "anchor_date is required for this_and_future edits.".into(),
                        )
                    })?;
                    parse_date(raw, "anchor_date")?
                }
                RecurrenceEditScope::EntireSeriesFutureOnly => rule_logical_today,
                RecurrenceEditScope::ThisOccurrenceOnly => unreachable!(),
            };

            // Monotonic cursor update: never reset to NULL and never move backwards.
            let boundary_cursor = effective_anchor - Duration::days(1);
            let next_cursor = match rule.catchup_cursor_date {
                Some(ref existing) => {
                    let existing_d = parse_date(existing, "catchup_cursor_date")?;
                    existing_d.max(boundary_cursor)
                }
                None => boundary_cursor,
            };
            rule.catchup_cursor_date = Some(next_cursor.format("%Y-%m-%d").to_string());
            rule.updated_at = now_iso.clone();

            let updated_def = recurrence_repo::update_definition(tx, &def)?;
            let updated_rule = recurrence_repo::update_rule(tx, &rule)?;
            let updated_series = RecurringSeriesView {
                definition: updated_def.clone(),
                rule: updated_rule.clone(),
            };

            let horizon_days =
                i64::from(settings.recurrence_horizon_days).max(DEFAULT_RECURRENCE_HORIZON_DAYS);
            let horizon_end = rule_logical_today + Duration::days(horizon_days - 1);
            let valid_dates: HashSet<String> = if horizon_end >= effective_anchor {
                expand_rule_range(&updated_rule, effective_anchor, horizon_end, None)?
                    .into_iter()
                    .map(|(d, _)| d.format("%Y-%m-%d").to_string())
                    .collect()
            } else {
                HashSet::new()
            };

            let effective_anchor_str = effective_anchor.format("%Y-%m-%d").to_string();
            let editable_occurrences = recurrence_repo::list_future_work_free_todo_occurrences(
                tx,
                &updated_def.id,
                &effective_anchor_str,
            )?;

            for occ in editable_occurrences {
                let origin = occ.original_date.as_deref().unwrap_or("");
                if valid_dates.contains(origin) {
                    let mut next_occ = occ.clone();
                    next_occ.title = updated_def.title.clone();
                    next_occ.description = updated_def.description.clone();
                    next_occ.priority = updated_def.priority;
                    next_occ.planned_start = updated_def.planned_start.clone();
                    next_occ.planned_end = updated_def.planned_end.clone();
                    next_occ.estimated_minutes = updated_def.estimated_minutes;
                    next_occ.notes = updated_def.notes.clone();
                    next_occ.area_id = updated_def.area_id.clone();
                    next_occ.project_id = updated_def.project_id.clone();
                    next_occ.goal_id = updated_def.goal_id.clone();
                    next_occ.updated_at = now_iso.clone();

                    let saved_occ = recurrence_repo::update_recurring_occurrence(tx, &next_occ)?;
                    task_event_repo::insert(
                        tx,
                        &TaskEvent {
                            id: self.ids.next_id().to_string(),
                            task_execution_id: saved_occ.id.clone(),
                            event_type: TaskEventType::Updated,
                            old_value: serde_json::to_string(&occ).ok(),
                            new_value: serde_json::to_string(&saved_occ).ok(),
                            occurred_at: now_iso.clone(),
                            device_id: settings.device_id.clone(),
                        },
                    )?;
                } else {
                    recurrence_repo::soft_delete_recurring_occurrence(
                        tx,
                        &occ.id,
                        occ.version,
                        &now_iso,
                    )?;
                    task_event_repo::insert(
                        tx,
                        &TaskEvent {
                            id: self.ids.next_id().to_string(),
                            task_execution_id: occ.id,
                            event_type: TaskEventType::Deleted,
                            old_value: Some(occ.status.as_str().to_string()),
                            new_value: None,
                            occurred_at: now_iso.clone(),
                            device_id: settings.device_id.clone(),
                        },
                    )?;
                }
            }

            if updated_def.status == RecurringTaskStatus::Active && horizon_end >= effective_anchor
            {
                let to_insert =
                    expand_rule_range(&updated_rule, effective_anchor, horizon_end, None)?;
                for (date, _) in to_insert {
                    let date_str = date.format("%Y-%m-%d").to_string();
                    self.insert_occurrence_and_event_in_tx(
                        tx,
                        &updated_def,
                        &date_str,
                        &now_iso,
                        &settings.device_id,
                    )?;
                }
            }

            Ok(updated_series)
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_for_series_in_tx(
        &self,
        tx: &rusqlite::Transaction<'_>,
        series: &RecurringSeriesView,
        now_utc: DateTime<Utc>,
        now_iso: &str,
        day_start_time: chrono::NaiveTime,
        horizon_days: i64,
        device_id: &str,
    ) -> AppResult<(i32, bool)> {
        if series.definition.status != RecurringTaskStatus::Active {
            return Ok((0, false));
        }

        let (start_date, end_date, rule_tz) = validate_rule_fields(&RuleFieldsRef {
            frequency: series.rule.frequency,
            interval_value: series.rule.interval_value,
            weekdays: &series.rule.weekdays,
            month_day: series.rule.month_day,
            month_last_day: series.rule.month_last_day,
            timezone: &series.rule.timezone,
            start_date: &series.rule.start_date,
            end_date: series.rule.end_date.as_deref(),
            max_occurrences: series.rule.max_occurrences,
        })?;

        let rule_logical_today = compute_logical_day(now_utc, rule_tz, day_start_time);
        let yesterday = rule_logical_today - Duration::days(1);

        let mut generated_count: i32 = 0;
        let mut catchup_remaining = false;

        // Phase A: Persisted, bounded historical catch-up.
        let scan_start = match series.rule.catchup_cursor_date {
            Some(ref cursor_str) => {
                let c = parse_date(cursor_str, "catchup_cursor_date")?;
                c.succ_opt().unwrap_or(c).max(start_date)
            }
            None => start_date,
        };
        let catchup_end = match end_date {
            Some(ed) => yesterday.min(ed),
            None => yesterday,
        };

        if scan_start <= catchup_end {
            let mut batch = expand_rule_range(
                &series.rule,
                scan_start,
                catchup_end,
                Some(MAX_CATCHUP_BATCH_SIZE + 1),
            )?;
            if batch.len() > MAX_CATCHUP_BATCH_SIZE {
                catchup_remaining = true;
                batch.truncate(MAX_CATCHUP_BATCH_SIZE);
            }

            for (date, _) in &batch {
                let date_str = date.format("%Y-%m-%d").to_string();
                if self.insert_occurrence_and_event_in_tx(
                    tx,
                    &series.definition,
                    &date_str,
                    now_iso,
                    device_id,
                )? {
                    generated_count += 1;
                }
            }

            let next_cursor_date = if catchup_remaining {
                batch.last().map(|(d, _)| *d).unwrap_or(catchup_end)
            } else {
                catchup_end
            };
            let cursor_str = next_cursor_date.format("%Y-%m-%d").to_string();
            recurrence_repo::update_catchup_cursor(tx, &series.rule.id, &cursor_str, now_iso)?;
        }

        // Phase B: Future rolling horizon [rule_logical_today, rule_logical_today + horizon_days - 1].
        let horizon_end = rule_logical_today + Duration::days(horizon_days - 1);
        let future_dates =
            expand_rule_range(&series.rule, rule_logical_today, horizon_end, None)?;
        for (date, _) in future_dates {
            let date_str = date.format("%Y-%m-%d").to_string();
            if self.insert_occurrence_and_event_in_tx(
                tx,
                &series.definition,
                &date_str,
                now_iso,
                device_id,
            )? {
                generated_count += 1;
            }
        }

        Ok((generated_count, catchup_remaining))
    }

    fn insert_occurrence_and_event_in_tx(
        &self,
        tx: &rusqlite::Transaction<'_>,
        def: &RecurringTask,
        date_str: &str,
        now_iso: &str,
        device_id: &str,
    ) -> AppResult<bool> {
        let occ = TaskExecution {
            id: self.ids.next_id().to_string(),
            source: TaskSource::Recurring,
            title: def.title.clone(),
            description: def.description.clone(),
            status: TaskStatus::Todo,
            priority: def.priority,
            scheduled_date: Some(date_str.to_string()),
            original_date: Some(date_str.to_string()),
            planned_start: def.planned_start.clone(),
            planned_end: def.planned_end.clone(),
            estimated_minutes: def.estimated_minutes,
            notes: def.notes.clone(),
            rollover_policy: RolloverPolicy::Never,
            sort_order: 0,
            completed_at: None,
            cancelled_at: None,
            recurring_task_id: Some(def.id.clone()),
            plan_task_id: None,
            plan_day_session_id: None,
            area_id: def.area_id.clone(),
            project_id: def.project_id.clone(),
            goal_id: def.goal_id.clone(),
            snapshot_plan_name: None,
            snapshot_day_number: None,
            snapshot_phase_title: None,
            created_at: now_iso.to_string(),
            updated_at: now_iso.to_string(),
            deleted_at: None,
            version: 1,
        };

        if let Some(inserted) = recurrence_repo::insert_occurrence_if_absent(tx, &occ)? {
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: self.ids.next_id().to_string(),
                    task_execution_id: inserted.id,
                    event_type: TaskEventType::Created,
                    old_value: None,
                    new_value: serde_json::to_string(&occ).ok(),
                    occurred_at: now_iso.to_string(),
                    device_id: device_id.to_string(),
                },
            )?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

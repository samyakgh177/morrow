use std::sync::Arc;

use chrono::NaiveDate;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::calendar::validate_local_date;
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::habit::{
    CreateHabitInput, DailyHabitSummary, Habit, HabitFilter, HabitLog, HabitLogFilter,
    HabitLogStatus, HabitProgress, HabitStatus, HabitTrackingType, HabitWithProgress,
    LogHabitInput, UpdateHabitInput, UpdateHabitLogInput, build_daily_habit_summary,
    evaluate_habit_progress,
};
use crate::domain::id::IdGenerator;
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, habit_repo, settings_repo};

/// Application service for habit CRUD, lifecycle transitions, logging, and atomic activity history.
pub struct HabitService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl HabitService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn create_habit(&self, input: CreateHabitInput) -> AppResult<Habit> {
        let habit_id = self.ids.next_id().to_string();
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let habit = Habit::new(habit_id, input, now_iso.clone())?;
            let saved = habit_repo::insert_habit(tx, &habit)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::Habit.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "created".into(),
                    old_value: None,
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn get_habit(&self, id: &str) -> AppResult<Habit> {
        self.db.read(|tx| habit_repo::get_habit(tx, id, false))
    }

    pub fn list_habits(&self, filter: HabitFilter) -> AppResult<Vec<Habit>> {
        self.db.read(|tx| habit_repo::list_habits(tx, &filter))
    }

    pub fn update_habit(&self, input: UpdateHabitInput) -> AppResult<Habit> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = habit_repo::get_habit(tx, &input.id, true)?;
            let expected_version = input.expected_version;

            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit was modified concurrently.".into(),
                ));
            }

            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Ok(existing);
            }

            let saved = habit_repo::update_habit(tx, &updated, expected_version)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::Habit.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "updated".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn pause_habit(&self, id: &str, expected_version: i32) -> AppResult<Habit> {
        self.transition_habit_status(id, expected_version, HabitStatus::Paused, "paused")
    }

    pub fn resume_habit(&self, id: &str, expected_version: i32) -> AppResult<Habit> {
        self.transition_habit_status(id, expected_version, HabitStatus::Active, "resumed")
    }

    pub fn archive_habit(&self, id: &str, expected_version: i32) -> AppResult<Habit> {
        self.transition_habit_status(id, expected_version, HabitStatus::Archived, "archived")
    }

    fn transition_habit_status(
        &self,
        id: &str,
        expected_version: i32,
        next_status: HabitStatus,
        event_type: &str,
    ) -> AppResult<Habit> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = habit_repo::get_habit(tx, id, true)?;

            if existing.deleted_at.is_some() {
                return Err(AppError::Validation(
                    "Deleted habits must be restored before changing status.".into(),
                ));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit was modified concurrently.".into(),
                ));
            }

            match (existing.status, next_status) {
                (HabitStatus::Active, HabitStatus::Paused)
                | (HabitStatus::Paused, HabitStatus::Active)
                | (HabitStatus::Archived, HabitStatus::Active)
                | (HabitStatus::Active, HabitStatus::Archived)
                | (HabitStatus::Paused, HabitStatus::Archived) => {}
                _ => {
                    return Err(AppError::InvalidTransition(format!(
                        "Cannot transition habit from {} to {}.",
                        existing.status.as_str(),
                        next_status.as_str()
                    )));
                }
            }

            let mut next = existing.clone();
            next.status = next_status;
            next.updated_at = now_iso.clone();

            let saved = habit_repo::update_habit(tx, &next, expected_version)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::Habit.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: event_type.into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn delete_habit(&self, id: &str, expected_version: i32) -> AppResult<Habit> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = habit_repo::get_habit(tx, id, true)?;

            if existing.deleted_at.is_some() {
                return Err(AppError::Validation("Habit is already deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit was modified concurrently.".into(),
                ));
            }

            let deleted = habit_repo::soft_delete_habit(tx, id, expected_version, &now_iso)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::Habit.as_str().to_string(),
                    entity_id: deleted.id.clone(),
                    event_type: "deleted".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&deleted).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_habit(&self, id: &str, expected_version: i32) -> AppResult<Habit> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = habit_repo::get_habit(tx, id, true)?;

            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Habit is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit was modified concurrently.".into(),
                ));
            }

            let restored = habit_repo::restore_habit(tx, id, expected_version, &now_iso)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::Habit.as_str().to_string(),
                    entity_id: restored.id.clone(),
                    event_type: "restored".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&restored).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(restored)
        })
    }

    pub fn list_habit_activity(&self, habit_id: &str) -> AppResult<Vec<ActivityEvent>> {
        self.db.read(|tx| {
            let _ = habit_repo::get_habit(tx, habit_id, true)?;
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::Habit.as_str(),
                habit_id,
            )
        })
    }

    pub fn log_habit(&self, input: LogHabitInput) -> AppResult<HabitLog> {
        let log_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let habit = habit_repo::get_habit(tx, &input.habit_id, true)?;
            let new_log = HabitLog::new(log_id, &habit, input, now_iso)?;

            let existing_logs =
                habit_repo::list_active_logs_for_habit_date(tx, &habit.id, &new_log.log_date)?;
            ensure_no_active_log_conflict(&habit, new_log.status, &existing_logs)?;

            habit_repo::insert_habit_log(tx, &new_log)
        })
    }

    pub fn restore_habit_log(&self, id: &str, expected_version: i32) -> AppResult<HabitLog> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = habit_repo::get_habit_log(tx, id, true)?;

            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Habit log is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit log was modified concurrently.".into(),
                ));
            }

            let habit = habit_repo::get_habit(tx, &existing.habit_id, true)?;
            if habit.deleted_at.is_some() {
                return Err(AppError::Validation(
                    "Cannot restore a log for a deleted habit.".into(),
                ));
            }

            let active_logs =
                habit_repo::list_active_logs_for_habit_date(tx, &habit.id, &existing.log_date)?;
            ensure_no_active_log_conflict(&habit, existing.status, &active_logs)?;

            habit_repo::restore_habit_log(tx, id, expected_version, &now_iso)
        })
    }

    pub fn list_habit_logs(&self, mut filter: HabitLogFilter) -> AppResult<Vec<HabitLog>> {
        if let Some(ref f) = filter.date_from {
            filter.date_from = Some(validate_local_date(f, "date_from")?);
        }
        if let Some(ref t) = filter.date_to {
            filter.date_to = Some(validate_local_date(t, "date_to")?);
        }
        if let (Some(f), Some(t)) = (filter.date_from.as_deref(), filter.date_to.as_deref())
            && t < f
        {
            return Err(AppError::Validation(
                "date_to cannot be earlier than date_from.".into(),
            ));
        }

        self.db.read(|tx| {
            let _ = habit_repo::get_habit(tx, &filter.habit_id, true)?;
            habit_repo::list_habit_logs(tx, &filter)
        })
    }

    pub fn update_habit_log(&self, input: UpdateHabitLogInput) -> AppResult<HabitLog> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = habit_repo::get_habit_log(tx, &input.id, true)?;
            let expected_version = input.expected_version;

            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit log was modified concurrently.".into(),
                ));
            }

            let habit = habit_repo::get_habit(tx, &existing.habit_id, true)?;
            let updated = existing.clone().apply_update(&habit, input, now_iso)?;
            if !existing.has_domain_changes(&updated) {
                return Ok(existing);
            }

            habit_repo::update_habit_log(tx, &updated, expected_version)
        })
    }

    pub fn delete_habit_log(&self, id: &str, expected_version: i32) -> AppResult<HabitLog> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let existing = habit_repo::get_habit_log(tx, id, true)?;

            if existing.deleted_at.is_some() {
                return Err(AppError::Validation(
                    "Habit log is already deleted.".into(),
                ));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Habit log was modified concurrently.".into(),
                ));
            }

            habit_repo::soft_delete_habit_log(tx, id, expected_version, &now_iso)
        })
    }

    pub fn get_habit_progress(&self, habit_id: &str) -> AppResult<HabitProgress> {
        self.db.read(|tx| {
            let now_utc = self.clock.now_utc();
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let habit = habit_repo::get_habit(tx, habit_id, false)?;
            let logs = habit_repo::list_habit_logs(
                tx,
                &HabitLogFilter {
                    habit_id: habit.id.clone(),
                    ..Default::default()
                },
            )?;
            evaluate_habit_progress(&habit, &logs, logical_today, settings.week_starts_on)
        })
    }

    pub fn list_habits_with_progress(
        &self,
        filter: HabitFilter,
    ) -> AppResult<Vec<HabitWithProgress>> {
        self.db.read(|tx| {
            let now_utc = self.clock.now_utc();
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let habits = habit_repo::list_habits(tx, &filter)?;
            let mut out = Vec::with_capacity(habits.len());
            for habit in habits {
                let logs = habit_repo::list_habit_logs(
                    tx,
                    &HabitLogFilter {
                        habit_id: habit.id.clone(),
                        ..Default::default()
                    },
                )?;
                let progress =
                    evaluate_habit_progress(&habit, &logs, logical_today, settings.week_starts_on)?;
                out.push(HabitWithProgress { habit, progress });
            }
            Ok(out)
        })
    }

    pub fn list_habits_for_date(&self, date: &str) -> AppResult<Vec<DailyHabitSummary>> {
        let target_date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| AppError::Validation("date must be in YYYY-MM-DD format.".into()))?;
        let date_str = target_date.format("%Y-%m-%d").to_string();

        self.db.read(|tx| {
            let settings = settings_repo::get(tx)?;
            let habits = habit_repo::list_habits(
                tx,
                &HabitFilter {
                    status: Some(HabitStatus::Active),
                    include_deleted: Some(false),
                },
            )?;
            let mut out = Vec::new();
            for habit in habits {
                if habit.start_date > date_str
                    || habit.end_date.as_deref().is_some_and(|e| e < date_str.as_str())
                {
                    continue;
                }
                let logs = habit_repo::list_habit_logs(
                    tx,
                    &HabitLogFilter {
                        habit_id: habit.id.clone(),
                        ..Default::default()
                    },
                )?;
                out.push(build_daily_habit_summary(
                    &habit,
                    &logs,
                    target_date,
                    settings.week_starts_on,
                )?);
            }
            Ok(out)
        })
    }
}

fn ensure_no_active_log_conflict(
    habit: &Habit,
    incoming_status: HabitLogStatus,
    active_logs: &[HabitLog],
) -> AppResult<()> {
    match incoming_status {
        HabitLogStatus::Completed => {
            if active_logs
                .iter()
                .any(|l| l.status != HabitLogStatus::Completed)
            {
                return Err(AppError::Validation(
                    "Cannot log or restore a completion on a date marked as skipped or rest. Delete the existing log first."
                        .into(),
                ));
            }
            if habit.tracking_type == HabitTrackingType::Boolean && !active_logs.is_empty() {
                return Err(AppError::Validation(
                    "Boolean habit already has a completed log for this date.".into(),
                ));
            }
        }
        HabitLogStatus::Skipped | HabitLogStatus::Rest => {
            if !active_logs.is_empty() {
                return Err(AppError::Validation(
                    "Cannot record or restore skipped or rest when logs already exist for this date. Delete the existing log first."
                        .into(),
                ));
            }
        }
    }
    Ok(())
}

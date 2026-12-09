use std::sync::Arc;

use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::calendar::{
    CalendarEvent, CalendarRangeQuery, CreateCalendarEventInput, UpdateCalendarEventInput,
    validate_local_date,
};
use crate::domain::clock::{Clock, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, calendar_repo, settings_repo};

/// Resolves local `YYYY-MM-DD 00:00:00` in `tz` to a UTC instant, handling DST folds and gaps.
fn local_midnight_to_utc(
    date: NaiveDate,
    tz: Tz,
    prefer_latest_on_fold: bool,
) -> AppResult<DateTime<Utc>> {
    let mut candidate = date.and_time(NaiveTime::MIN);
    for _ in 0..=180 {
        match tz.from_local_datetime(&candidate) {
            LocalResult::Single(dt) => return Ok(dt.with_timezone(&Utc)),
            LocalResult::Ambiguous(earliest, latest) => {
                let chosen = if prefer_latest_on_fold {
                    latest
                } else {
                    earliest
                };
                return Ok(chosen.with_timezone(&Utc));
            }
            LocalResult::None => {
                candidate += Duration::minutes(1);
            }
        }
    }
    Err(AppError::Validation(format!(
        "Failed to resolve local midnight for {date} in timezone {tz}."
    )))
}

/// Application service for standalone calendar events and atomic activity history.
pub struct CalendarService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl CalendarService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn create_calendar_event(
        &self,
        input: CreateCalendarEventInput,
    ) -> AppResult<CalendarEvent> {
        let event_id = self.ids.next_id().to_string();
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let event = CalendarEvent::new(event_id, input, now_iso.clone())?;
            let saved = calendar_repo::insert(tx, &event)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::CalendarEvent.as_str().to_string(),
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

    pub fn get_calendar_event(&self, id: &str) -> AppResult<CalendarEvent> {
        self.db.read(|tx| calendar_repo::get(tx, id, false))
    }

    pub fn list_calendar_events_in_range(
        &self,
        query: CalendarRangeQuery,
    ) -> AppResult<Vec<CalendarEvent>> {
        let start_str = validate_local_date(&query.range_start_date, "range_start_date")?;
        let end_str = validate_local_date(&query.range_end_date, "range_end_date")?;
        let start_date = NaiveDate::parse_from_str(&start_str, "%Y-%m-%d")
            .map_err(|_| AppError::Validation("Invalid range_start_date.".into()))?;
        let end_date = NaiveDate::parse_from_str(&end_str, "%Y-%m-%d")
            .map_err(|_| AppError::Validation("Invalid range_end_date.".into()))?;
        if end_date < start_date {
            return Err(AppError::Validation(
                "range_end_date cannot be earlier than range_start_date.".into(),
            ));
        }
        let end_exclusive_date = end_date.succ_opt().ok_or_else(|| {
            AppError::Validation("range_end_date is out of supported range.".into())
        })?;

        let include_deleted = query.include_deleted.unwrap_or(false);

        self.db.read(|tx| {
            let settings = settings_repo::get(tx)?;
            let tz: Tz = settings.timezone.parse().map_err(|_| {
                AppError::Validation(format!(
                    "Invalid configured timezone '{}'.",
                    settings.timezone
                ))
            })?;
            let range_start_utc = local_midnight_to_utc(start_date, tz, false)?;
            let range_end_utc = local_midnight_to_utc(end_exclusive_date, tz, true)?;

            calendar_repo::list_in_range(
                tx,
                &start_str,
                &end_str,
                &format_utc_ms(range_start_utc),
                &format_utc_ms(range_end_utc),
                include_deleted,
            )
        })
    }

    pub fn update_calendar_event(
        &self,
        input: UpdateCalendarEventInput,
    ) -> AppResult<CalendarEvent> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = calendar_repo::get(tx, &input.id, true)?;
            let expected_version = input.expected_version;

            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Calendar event was modified concurrently.".into(),
                ));
            }

            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Ok(existing);
            }

            let saved = calendar_repo::update(tx, &updated, expected_version)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::CalendarEvent.as_str().to_string(),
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

    pub fn delete_calendar_event(
        &self,
        id: &str,
        expected_version: i32,
    ) -> AppResult<CalendarEvent> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = calendar_repo::get(tx, id, true)?;

            if existing.deleted_at.is_some() {
                return Err(AppError::Validation(
                    "Calendar event is already deleted.".into(),
                ));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Calendar event was modified concurrently.".into(),
                ));
            }

            let deleted = calendar_repo::soft_delete(tx, id, expected_version, &now_iso)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::CalendarEvent.as_str().to_string(),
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

    pub fn restore_calendar_event(
        &self,
        id: &str,
        expected_version: i32,
    ) -> AppResult<CalendarEvent> {
        let activity_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let settings = settings_repo::get(tx)?;
            let existing = calendar_repo::get(tx, id, true)?;

            if existing.deleted_at.is_none() {
                return Err(AppError::Validation(
                    "Calendar event is not deleted.".into(),
                ));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Calendar event was modified concurrently.".into(),
                ));
            }

            let restored = calendar_repo::restore(tx, id, expected_version, &now_iso)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: activity_id,
                    entity_type: ActivityEntityType::CalendarEvent.as_str().to_string(),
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

    pub fn list_calendar_event_activity(&self, event_id: &str) -> AppResult<Vec<ActivityEvent>> {
        self.db.read(|tx| {
            let _ = calendar_repo::get(tx, event_id, true)?;
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::CalendarEvent.as_str(),
                event_id,
            )
        })
    }
}

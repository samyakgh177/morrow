use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::clock::parse_and_normalize_utc;
use crate::domain::error::{AppError, AppResult};
use crate::domain::task::deserialize_patch_field;

/// Standalone calendar event entity mapped to `calendar_events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub all_day: bool,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub location: Option<String>,
    pub color: Option<String>,
    pub reminder_minutes: Option<i32>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Input for creating a standalone calendar event (either timed or inclusive all-day).
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateCalendarEventInput {
    pub title: String,
    pub description: Option<String>,
    pub all_day: bool,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub location: Option<String>,
    pub color: Option<String>,
    pub reminder_minutes: Option<i32>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
}

/// Input for updating an existing calendar event.
/// `all_day` is intentionally absent: event type cannot change after creation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCalendarEventInput {
    pub id: String,
    pub expected_version: i32,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub location: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub color: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub reminder_minutes: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub goal_id: Option<Option<String>>,
}

/// Query parameters for listing calendar events overlapping an inclusive local date range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRangeQuery {
    pub range_start_date: String,
    pub range_end_date: String,
    pub include_deleted: Option<bool>,
}

fn validate_event_title(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Event title cannot be empty.".into()));
    }
    Ok(trimmed.to_string())
}

fn normalize_optional_text(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn validate_reminder_minutes(minutes: Option<i32>) -> AppResult<()> {
    if let Some(m) = minutes
        && m < 0
    {
        return Err(AppError::Validation(
            "Reminder minutes cannot be negative.".into(),
        ));
    }
    Ok(())
}

pub fn validate_local_date(raw: &str, field: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").map_err(|_| {
        AppError::Validation(format!("Invalid {field} '{raw}'. Expected YYYY-MM-DD."))
    })?;
    Ok(trimmed.to_string())
}

fn validate_all_day_dates(start_raw: &str, end_raw: &str) -> AppResult<(String, String)> {
    let start_str = validate_local_date(start_raw, "start_date")?;
    let end_str = validate_local_date(end_raw, "end_date")?;
    let start = NaiveDate::parse_from_str(&start_str, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Invalid start_date.".into()))?;
    let end = NaiveDate::parse_from_str(&end_str, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Invalid end_date.".into()))?;
    if end < start {
        return Err(AppError::Validation(
            "All-day event end_date cannot be earlier than start_date.".into(),
        ));
    }
    Ok((start_str, end_str))
}

fn validate_timed_bounds(start_raw: &str, end_raw: &str) -> AppResult<(String, String)> {
    let (start_dt, start_iso) = parse_and_normalize_utc(start_raw)?;
    let (end_dt, end_iso) = parse_and_normalize_utc(end_raw)?;
    if end_dt < start_dt {
        return Err(AppError::Validation(
            "Timed event end_at cannot be earlier than start_at.".into(),
        ));
    }
    Ok((start_iso, end_iso))
}

impl CalendarEvent {
    /// Builds and validates a new standalone `CalendarEvent`.
    pub fn new(
        id: String,
        input: CreateCalendarEventInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        let title = validate_event_title(&input.title)?;
        validate_reminder_minutes(input.reminder_minutes)?;

        let (start_at, end_at, start_date, end_date) = if input.all_day {
            if input.start_at.is_some() || input.end_at.is_some() {
                return Err(AppError::Validation(
                    "All-day events cannot specify start_at or end_at.".into(),
                ));
            }
            let raw_start = input
                .start_date
                .as_deref()
                .ok_or_else(|| AppError::Validation("All-day event requires start_date.".into()))?;
            let raw_end = input.end_date.as_deref().unwrap_or(raw_start);
            let (s_date, e_date) = validate_all_day_dates(raw_start, raw_end)?;
            (None, None, Some(s_date), Some(e_date))
        } else {
            if input.start_date.is_some() || input.end_date.is_some() {
                return Err(AppError::Validation(
                    "Timed events cannot specify start_date or end_date.".into(),
                ));
            }
            let raw_start = input
                .start_at
                .as_deref()
                .ok_or_else(|| AppError::Validation("Timed event requires start_at.".into()))?;
            let raw_end = input
                .end_at
                .as_deref()
                .ok_or_else(|| AppError::Validation("Timed event requires end_at.".into()))?;
            let (s_at, e_at) = validate_timed_bounds(raw_start, raw_end)?;
            (Some(s_at), Some(e_at), None, None)
        };

        Ok(Self {
            id,
            title,
            description: normalize_optional_text(input.description),
            all_day: input.all_day,
            start_at,
            end_at,
            start_date,
            end_date,
            location: normalize_optional_text(input.location),
            color: normalize_optional_text(input.color),
            reminder_minutes: input.reminder_minutes,
            area_id: normalize_optional_text(input.area_id),
            project_id: normalize_optional_text(input.project_id),
            goal_id: normalize_optional_text(input.goal_id),
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    /// Applies a validated partial update to an active `CalendarEvent`.
    /// Rejects attempts to mutate soft-deleted events or supply mismatched timed/all-day bounds.
    pub fn apply_update(
        mut self,
        input: UpdateCalendarEventInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Deleted calendar events must be restored before editing.".into(),
            ));
        }

        if let Some(title) = input.title {
            self.title = validate_event_title(&title)?;
        }
        if let Some(description) = input.description {
            self.description = normalize_optional_text(description);
        }
        if let Some(location) = input.location {
            self.location = normalize_optional_text(location);
        }
        if let Some(color) = input.color {
            self.color = normalize_optional_text(color);
        }
        if let Some(reminder_minutes) = input.reminder_minutes {
            validate_reminder_minutes(reminder_minutes)?;
            self.reminder_minutes = reminder_minutes;
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_text(area_id);
        }
        if let Some(project_id) = input.project_id {
            self.project_id = normalize_optional_text(project_id);
        }
        if let Some(goal_id) = input.goal_id {
            self.goal_id = normalize_optional_text(goal_id);
        }

        if self.all_day {
            if input.start_at.is_some() || input.end_at.is_some() {
                return Err(AppError::Validation(
                    "Cannot set start_at or end_at on an all-day event.".into(),
                ));
            }
            if input.start_date.is_some() || input.end_date.is_some() {
                let raw_start = input
                    .start_date
                    .as_deref()
                    .or(self.start_date.as_deref())
                    .ok_or_else(|| AppError::Validation("Missing start_date.".into()))?;
                let raw_end = input
                    .end_date
                    .as_deref()
                    .or(self.end_date.as_deref())
                    .ok_or_else(|| AppError::Validation("Missing end_date.".into()))?;
                let (s_date, e_date) = validate_all_day_dates(raw_start, raw_end)?;
                self.start_date = Some(s_date);
                self.end_date = Some(e_date);
            }
        } else {
            if input.start_date.is_some() || input.end_date.is_some() {
                return Err(AppError::Validation(
                    "Cannot set start_date or end_date on a timed event.".into(),
                ));
            }
            if input.start_at.is_some() || input.end_at.is_some() {
                let raw_start = input
                    .start_at
                    .as_deref()
                    .or(self.start_at.as_deref())
                    .ok_or_else(|| AppError::Validation("Missing start_at.".into()))?;
                let raw_end = input
                    .end_at
                    .as_deref()
                    .or(self.end_at.as_deref())
                    .ok_or_else(|| AppError::Validation("Missing end_at.".into()))?;
                let (s_at, e_at) = validate_timed_bounds(raw_start, raw_end)?;
                self.start_at = Some(s_at);
                self.end_at = Some(e_at);
            }
        }

        self.updated_at = now_utc_iso;
        Ok(self)
    }

    /// Returns true if any domain-significant fields differ between `self` and `other`.
    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.title != other.title
            || self.description != other.description
            || self.start_at != other.start_at
            || self.end_at != other.end_at
            || self.start_date != other.start_date
            || self.end_date != other.end_date
            || self.location != other.location
            || self.color != other.color
            || self.reminder_minutes != other.reminder_minutes
            || self.area_id != other.area_id
            || self.project_id != other.project_id
            || self.goal_id != other.goal_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_inclusive_single_and_multi_day_all_day_events() {
        let single = CalendarEvent::new(
            "evt-1".into(),
            CreateCalendarEventInput {
                title: "  Holiday  ".into(),
                all_day: true,
                start_date: Some("2026-12-10".into()),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        )
        .expect("single-day event");
        assert_eq!(single.title, "Holiday");
        assert_eq!(single.start_date.as_deref(), Some("2026-12-10"));
        assert_eq!(single.end_date.as_deref(), Some("2026-12-10"));
        assert!(single.start_at.is_none());

        let multi = CalendarEvent::new(
            "evt-2".into(),
            CreateCalendarEventInput {
                title: "Conference".into(),
                all_day: true,
                start_date: Some("2026-12-10".into()),
                end_date: Some("2026-12-12".into()),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        )
        .expect("multi-day event");
        assert_eq!(multi.start_date.as_deref(), Some("2026-12-10"));
        assert_eq!(multi.end_date.as_deref(), Some("2026-12-12"));
    }

    #[test]
    fn rejects_invalid_all_day_and_timed_bounds() {
        let bad_all_day = CalendarEvent::new(
            "evt-bad-1".into(),
            CreateCalendarEventInput {
                title: "Bad span".into(),
                all_day: true,
                start_date: Some("2026-12-12".into()),
                end_date: Some("2026-12-10".into()),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        );
        assert!(matches!(bad_all_day, Err(AppError::Validation(_))));

        let bad_timed = CalendarEvent::new(
            "evt-bad-2".into(),
            CreateCalendarEventInput {
                title: "Bad timed".into(),
                all_day: false,
                start_at: Some("2026-12-10T11:00:00.000Z".into()),
                end_at: Some("2026-12-10T10:00:00.000Z".into()),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        );
        assert!(matches!(bad_timed, Err(AppError::Validation(_))));

        let bad_reminder = CalendarEvent::new(
            "evt-bad-3".into(),
            CreateCalendarEventInput {
                title: "Bad reminder".into(),
                all_day: true,
                start_date: Some("2026-12-10".into()),
                reminder_minutes: Some(-5),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        );
        assert!(matches!(bad_reminder, Err(AppError::Validation(_))));
    }

    #[test]
    fn rejects_cross_type_fields_on_update() {
        let timed = CalendarEvent::new(
            "evt-3".into(),
            CreateCalendarEventInput {
                title: "Standup".into(),
                all_day: false,
                start_at: Some("2026-12-10T09:00:00+00:00".into()),
                end_at: Some("2026-12-10T09:30:00+00:00".into()),
                ..Default::default()
            },
            "2026-12-09T10:00:00.000Z".into(),
        )
        .expect("timed event");

        let res = timed.apply_update(
            UpdateCalendarEventInput {
                id: "evt-3".into(),
                expected_version: 1,
                start_date: Some("2026-12-10".into()),
                ..Default::default()
            },
            "2026-12-09T11:00:00.000Z".into(),
        );
        assert!(matches!(res, Err(AppError::Validation(_))));
    }
}

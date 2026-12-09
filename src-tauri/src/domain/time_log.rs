use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::clock::{format_utc_ms, parse_and_normalize_utc};
use crate::domain::error::{AppError, AppResult};
use crate::domain::task::{TaskSource, TaskStatus, deserialize_patch_field};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TimeLogEntryType {
    Timer,
    Manual,
}

impl TimeLogEntryType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timer => "timer",
            Self::Manual => "manual",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "timer" => Ok(Self::Timer),
            "manual" => Ok(Self::Manual),
            _ => Err(AppError::Validation(format!(
                "Invalid time log entry type: {value}"
            ))),
        }
    }
}

/// Time log entity mapped to `task_time_logs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskTimeLog {
    pub id: String,
    pub task_execution_id: String,
    pub entry_type: TimeLogEntryType,
    pub start_at: String,
    pub end_at: Option<String>,
    pub duration_seconds: Option<i32>,
    pub note: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Active timer projection joined with task metadata and accumulated closed duration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTimerView {
    pub time_log: TaskTimeLog,
    pub task_title: String,
    pub task_source: TaskSource,
    pub task_status: TaskStatus,
    pub server_now_utc: String,
    pub accumulated_closed_seconds: i32,
}

/// Aggregated time summary for a single task execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskTimeSummary {
    pub task_execution_id: String,
    pub accumulated_closed_seconds: i32,
    pub active_timer: Option<TaskTimeLog>,
    pub logs: Vec<TaskTimeLog>,
}

/// Outcome of starting a timer, including whether the task transitioned `todo -> in_progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimerStartOutcome {
    pub active_timer: ActiveTimerView,
    pub task_status_changed: bool,
}

/// Outcome of atomically switching the active timer to a different task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SwitchTimerOutcome {
    pub stopped_log: Option<TaskTimeLog>,
    pub active_timer: ActiveTimerView,
    pub task_status_changed: bool,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateManualTimeLogInput {
    pub task_execution_id: String,
    pub start_at: String,
    pub end_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateManualTimeLogInput {
    pub id: String,
    pub expected_version: i32,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub note: Option<Option<String>>,
}

/// Validated, canonically normalized manual time interval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManualInterval {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub start_at_iso: String,
    pub end_at_iso: String,
    pub duration_seconds: i32,
}

/// Normalizes optional note text, trimming whitespace and converting empty strings to `None`.
pub fn normalize_optional_note(note: Option<String>) -> Option<String> {
    note.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

/// Validates and normalizes a manual time entry interval against `now_utc`.
///
/// Rejects future timestamps, reversed/empty intervals, and sub-second intervals (`< 1,000 ms`).
pub fn validate_manual_interval(
    raw_start: &str,
    raw_end: &str,
    now_utc: DateTime<Utc>,
) -> AppResult<ValidatedManualInterval> {
    let (start_at, start_at_iso) = parse_and_normalize_utc(raw_start)?;
    let (end_at, end_at_iso) = parse_and_normalize_utc(raw_end)?;
    let now_ms = DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);

    if start_at > now_ms || end_at > now_ms {
        return Err(AppError::Validation(
            "Manual time entries cannot have start or end timestamps in the future.".into(),
        ));
    }

    if end_at <= start_at {
        return Err(AppError::Validation(
            "Manual time entry end time must be after start time.".into(),
        ));
    }

    let secs = (end_at - start_at).num_seconds();
    if secs < 1 {
        return Err(AppError::Validation(
            "Manual time entries must be at least 1 second long.".into(),
        ));
    }
    let duration_seconds = i32::try_from(secs).map_err(|_| {
        AppError::Validation("Manual time entry duration exceeds supported range.".into())
    })?;

    Ok(ValidatedManualInterval {
        start_at,
        end_at,
        start_at_iso,
        end_at_iso,
        duration_seconds,
    })
}

/// Computes clamped stop timestamp and duration for a running timer.
///
/// If `now_utc < start_at` (backward clock jump), clamps `end_at = start_at` and `duration_seconds = 0`.
pub fn compute_timer_stop_bounds(
    start_at_iso: &str,
    now_utc: DateTime<Utc>,
) -> AppResult<(String, i32)> {
    let (start_at, start_norm_iso) = parse_and_normalize_utc(start_at_iso)?;
    let now_ms = DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);
    if now_ms < start_at {
        return Ok((start_norm_iso, 0));
    }
    let secs = (now_ms - start_at).num_seconds().max(0);
    let duration_seconds = i32::try_from(secs)
        .map_err(|_| AppError::Validation("Timer duration exceeds supported range.".into()))?;
    Ok((format_utc_ms(now_ms), duration_seconds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn manual_interval_normalizes_equivalent_offsets_and_rejects_subsecond() {
        let now = Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap();

        // Equivalent instants with different offsets/precision -> 1,000 ms accepted
        let ok_exact =
            validate_manual_interval("2026-12-09T15:30:00+05:30", "2026-12-09T10:00:01Z", now)
                .expect("1000ms valid");
        assert_eq!(ok_exact.start_at_iso, "2026-12-09T10:00:00.000Z");
        assert_eq!(ok_exact.end_at_iso, "2026-12-09T10:00:01.000Z");
        assert_eq!(ok_exact.duration_seconds, 1);

        // 1,001 ms accepted
        let ok_1001 =
            validate_manual_interval("2026-12-09T10:00:00.000Z", "2026-12-09T10:00:01.001Z", now)
                .expect("1001ms valid");
        assert_eq!(ok_1001.duration_seconds, 1);

        // 999 ms rejected
        let err_999 =
            validate_manual_interval("2026-12-09T10:00:00.000Z", "2026-12-09T10:00:00.999Z", now)
                .unwrap_err();
        assert_eq!(err_999.code(), crate::domain::error::ErrorCode::Validation);
    }

    #[test]
    fn manual_interval_rejects_future_timestamps() {
        let now = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
        let err = validate_manual_interval(
            "2026-12-09T09:59:00.000Z",
            "2026-12-09T10:00:01.000Z",
            now,
        )
        .unwrap_err();
        assert_eq!(err.code(), crate::domain::error::ErrorCode::Validation);
    }

    #[test]
    fn timer_stop_bounds_clamp_backward_clock_to_zero() {
        let now = Utc.with_ymd_and_hms(2026, 12, 9, 9, 55, 0).unwrap();
        let (end_iso, duration) =
            compute_timer_stop_bounds("2026-12-09T10:00:00.000Z", now).unwrap();
        assert_eq!(end_iso, "2026-12-09T10:00:00.000Z");
        assert_eq!(duration, 0);
    }

    #[test]
    fn update_manual_time_log_input_deserializes_three_state_note_patch() {
        let omitted: UpdateManualTimeLogInput =
            serde_json::from_str(r#"{"id":"log-1","expectedVersion":1}"#)
                .expect("omitted note");
        assert_eq!(omitted.note, None);

        let cleared: UpdateManualTimeLogInput =
            serde_json::from_str(r#"{"id":"log-1","expectedVersion":1,"note":null}"#)
                .expect("null note");
        assert_eq!(cleared.note, Some(None));

        let replaced: UpdateManualTimeLogInput =
            serde_json::from_str(r#"{"id":"log-1","expectedVersion":1,"note":"text"}"#)
                .expect("string note");
        assert_eq!(replaced.note, Some(Some("text".to_string())));
    }
}

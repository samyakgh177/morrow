use chrono::{DateTime, Duration, NaiveDate, NaiveTime, SecondsFormat, Timelike, Utc};
use chrono_tz::Tz;

use crate::domain::error::{AppError, AppResult};

/// Configuration governing local logical-day calculations (loaded from SQLite `app_settings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockConfig {
    pub timezone: Tz,
    pub day_start_time: NaiveTime,
}

impl ClockConfig {
    /// Computes the logical calendar date for `now_utc` using this configuration.
    pub fn logical_day(self, now_utc: DateTime<Utc>) -> NaiveDate {
        compute_logical_day(now_utc, self.timezone, self.day_start_time)
    }
}

/// Stateless injectable clock abstraction returning the current UTC instant.
pub trait Clock: Send + Sync {
    fn now_utc(&self) -> DateTime<Utc>;

    /// Formats the current UTC instant as ISO-8601 with millisecond precision.
    fn now_utc_iso(&self) -> String {
        format_utc_ms(self.now_utc())
    }
}

/// Formats a UTC instant using millisecond ISO-8601 precision.
pub fn format_utc_ms(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Parses an RFC-3339/ISO-8601 timestamp and normalizes it to UTC millisecond precision.
pub fn parse_and_normalize_utc(raw: &str) -> AppResult<(DateTime<Utc>, String)> {
    let trimmed = raw.trim();
    let parsed = DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
        AppError::Validation(format!(
            "Invalid UTC timestamp '{raw}'. Expected RFC-3339 / ISO-8601 format."
        ))
    })?;
    let utc = parsed.with_timezone(&Utc);
    let normalized = DateTime::from_timestamp_millis(utc.timestamp_millis()).ok_or_else(|| {
        AppError::Validation(format!("Timestamp '{raw}' is out of supported range."))
    })?;
    let iso = format_utc_ms(normalized);
    Ok((normalized, iso))
}

/// Computes `local date of (current local time - configured day start)`.
pub fn compute_logical_day(now_utc: DateTime<Utc>, tz: Tz, day_start: NaiveTime) -> NaiveDate {
    let local_dt = now_utc.with_timezone(&tz);
    let offset_secs = i64::from(day_start.num_seconds_from_midnight());
    let shifted = local_dt.naive_local() - Duration::seconds(offset_secs);
    shifted.date()
}

/// Deterministic clock implementation for unit and scenario tests.
#[derive(Debug, Clone, Copy)]
pub struct FakeClock {
    pub now: DateTime<Utc>,
}

impl FakeClock {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self { now }
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn logical_day_before_0400_belongs_to_previous_calendar_day() {
        let tz: Tz = "Asia/Karachi".parse().expect("valid tz");
        // 2026-12-09 01:30+05:00 -> 2026-12-08 20:30Z
        let utc_instant = Utc.with_ymd_and_hms(2026, 12, 8, 20, 30, 0).unwrap();
        let day_start = NaiveTime::from_hms_opt(4, 0, 0).unwrap();
        let logical = compute_logical_day(utc_instant, tz, day_start);
        assert_eq!(logical, NaiveDate::from_ymd_opt(2026, 12, 8).unwrap());
    }

    #[test]
    fn logical_day_at_or_after_0400_belongs_to_current_calendar_day() {
        let tz: Tz = "Asia/Karachi".parse().expect("valid tz");
        // 2026-12-09 04:00+05:00 -> 2026-12-08 23:00Z
        let utc_instant = Utc.with_ymd_and_hms(2026, 12, 8, 23, 0, 0).unwrap();
        let day_start = NaiveTime::from_hms_opt(4, 0, 0).unwrap();
        let logical = compute_logical_day(utc_instant, tz, day_start);
        assert_eq!(logical, NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
    }

    #[test]
    fn clock_config_logical_day_handles_dst_spring_forward() {
        let tz: Tz = "America/New_York".parse().expect("valid tz");
        let cfg = ClockConfig {
            timezone: tz,
            day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        };
        // 2026-03-08 03:30 EDT (07:30Z) after 02:00->03:00 spring forward is still 2026-03-07 logically
        let before_boundary = Utc.with_ymd_and_hms(2026, 3, 8, 7, 30, 0).unwrap();
        assert_eq!(
            cfg.logical_day(before_boundary),
            NaiveDate::from_ymd_opt(2026, 3, 7).unwrap()
        );

        // 2026-03-08 04:00 EDT (08:00Z) begins 2026-03-08 logically
        let at_boundary = Utc.with_ymd_and_hms(2026, 3, 8, 8, 0, 0).unwrap();
        assert_eq!(
            cfg.logical_day(at_boundary),
            NaiveDate::from_ymd_opt(2026, 3, 8).unwrap()
        );
    }
}

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, SecondsFormat, Utc};
use chrono_tz::Tz;

/// Injectable clock abstraction for deterministic time and logical-day logic.
pub trait Clock: Send + Sync {
    /// Returns the current UTC instant.
    fn now_utc(&self) -> DateTime<Utc>;

    /// Returns the configured IANA timezone.
    fn timezone(&self) -> Tz;

    /// Returns the configured logical-day start time (default 04:00).
    fn day_start_time(&self) -> NaiveTime;

    /// Formats a UTC instant as ISO-8601 with millisecond precision.
    fn now_utc_iso(&self) -> String {
        format_utc_ms(self.now_utc())
    }

    /// Computes logical Today for the given timezone and day-start boundary.
    fn logical_today(&self) -> NaiveDate {
        compute_logical_day(self.now_utc(), self.timezone(), self.day_start_time())
    }
}

/// Sink notified only after a settings transaction commits successfully.
pub trait ClockConfigSink: Send + Sync {
    fn update_config(&self, timezone: Tz, day_start: NaiveTime);
}

/// No-op clock configuration sink for tests that use a fixed `FakeClock`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopClockConfigSink;

impl ClockConfigSink for NoopClockConfigSink {
    fn update_config(&self, _timezone: Tz, _day_start: NaiveTime) {}
}

/// Formats a UTC instant using millisecond ISO-8601 precision.
pub fn format_utc_ms(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Computes `local date of (current local time - configured day start)`.
pub fn compute_logical_day(now_utc: DateTime<Utc>, tz: Tz, day_start: NaiveTime) -> NaiveDate {
    let local_dt = now_utc.with_timezone(&tz);
    let offset_secs = i64::from(day_start.num_seconds_from_midnight());
    let shifted = local_dt.naive_local() - Duration::seconds(offset_secs);
    shifted.date()
}

/// Deterministic clock implementation for unit and scenario tests.
#[derive(Debug, Clone)]
pub struct FakeClock {
    pub now: DateTime<Utc>,
    pub tz: Tz,
    pub day_start: NaiveTime,
}

impl FakeClock {
    pub fn new(now: DateTime<Utc>, tz: Tz, day_start: NaiveTime) -> Self {
        Self { now, tz, day_start }
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.now
    }

    fn timezone(&self) -> Tz {
        self.tz
    }

    fn day_start_time(&self) -> NaiveTime {
        self.day_start
    }
}

use chrono::Timelike;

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
}

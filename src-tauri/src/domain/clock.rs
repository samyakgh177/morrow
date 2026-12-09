use chrono::{DateTime, Duration, NaiveDate, NaiveTime, SecondsFormat, Utc};
use chrono_tz::Tz;

use crate::domain::error::AppResult;
use crate::domain::uow::{CommitPreparer, PreparedCommit};

/// Atomic configuration snapshot governing local logical-day calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockConfig {
    pub timezone: Tz,
    pub day_start_time: NaiveTime,
}

/// Injectable clock abstraction for deterministic time and logical-day logic.
pub trait Clock: Send + Sync {
    /// Returns the current UTC instant.
    fn now_utc(&self) -> DateTime<Utc>;

    /// Returns a consistent atomic configuration snapshot (`timezone` and `day_start_time`).
    ///
    /// Implementations backed by synchronized state must fail loudly rather than silently returning
    /// stale or fabricated defaults if their lock was externally poisoned. Callers that can
    /// propagate errors should prefer [`Clock::try_config`] and [`Clock::try_logical_today`].
    fn config(&self) -> ClockConfig;

    /// Fallible configuration snapshot read that surfaces lock poisoning explicitly.
    fn try_config(&self) -> AppResult<ClockConfig> {
        Ok(self.config())
    }

    /// Returns the configured IANA timezone from a single configuration snapshot.
    fn timezone(&self) -> Tz {
        self.config().timezone
    }

    /// Returns the configured logical-day start time from a single configuration snapshot.
    fn day_start_time(&self) -> NaiveTime {
        self.config().day_start_time
    }

    /// Formats a UTC instant as ISO-8601 with millisecond precision.
    fn now_utc_iso(&self) -> String {
        format_utc_ms(self.now_utc())
    }

    /// Computes logical Today using one consistent `ClockConfig` snapshot.
    fn logical_today(&self) -> NaiveDate {
        let cfg = self.config();
        compute_logical_day(self.now_utc(), cfg.timezone, cfg.day_start_time)
    }

    /// Computes logical Today via `try_config()`, propagating lock poisoning as an error.
    fn try_logical_today(&self) -> AppResult<NaiveDate> {
        let cfg = self.try_config()?;
        Ok(compute_logical_day(
            self.now_utc(),
            cfg.timezone,
            cfg.day_start_time,
        ))
    }
}

/// Synchronizes in-memory clock configuration across database commit without exposing persistence internals.
pub trait ClockConfigSink: Send + Sync {
    /// Returns a commit preparer that acquires clock synchronization before commit and publishes
    /// `config` infallibly once SQLite commits.
    fn prepare_publish(&self, config: ClockConfig) -> Box<dyn CommitPreparer>;
}

/// No-op clock configuration sink for tests that use a fixed `FakeClock`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopClockConfigSink;

struct NoopPreparedCommit;

impl<'a> PreparedCommit<'a> for NoopPreparedCommit {
    fn publish(self: Box<Self>) {}
}

struct NoopCommitPreparer;

impl CommitPreparer for NoopCommitPreparer {
    fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
        Ok(Box::new(NoopPreparedCommit))
    }
}

impl ClockConfigSink for NoopClockConfigSink {
    fn prepare_publish(&self, _config: ClockConfig) -> Box<dyn CommitPreparer> {
        Box::new(NoopCommitPreparer)
    }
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

    fn config(&self) -> ClockConfig {
        ClockConfig {
            timezone: self.tz,
            day_start_time: self.day_start,
        }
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

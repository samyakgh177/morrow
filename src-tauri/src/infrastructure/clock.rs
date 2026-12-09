use std::sync::{Arc, RwLock, RwLockWriteGuard};

use chrono::{DateTime, Utc};

use crate::domain::clock::{Clock, ClockConfig, ClockConfigSink};
use crate::domain::error::{AppError, AppResult};
use crate::domain::uow::{CommitPreparer, PreparedCommit};

/// Production clock backed by UTC system time and a single atomic `RwLock<ClockConfig>`.
///
/// ### Lock-Poisoning Policy
/// - The commit-publication path (`SystemClockPreparedCommit::publish`) and read paths perform
///   only trivial `Copy` reads/writes of `ClockConfig` and cannot panic, so normal operation never
///   poisons the lock.
/// - If the lock is ever poisoned by an unrelated external panic, `SystemClock` never swallows the
///   error or silently falls back to stale/`UTC` defaults:
///   - [`Clock::try_config`] and [`Clock::try_logical_today`] return `Err(AppError::ClockLockPoisoned)`.
///   - [`ClockConfigSink::prepare_publish`] fails prior to SQLite `COMMIT` with
///     `Err(AppError::ClockLockPoisoned)` so database and clock state cannot diverge.
///   - Infallible [`Clock::config`] / [`Clock::logical_today`] fail loudly via panic rather than
///     fabricating an incorrect logical day.
pub struct SystemClock {
    config: Arc<RwLock<ClockConfig>>,
}

impl SystemClock {
    pub fn new(initial: ClockConfig) -> Self {
        Self {
            config: Arc::new(RwLock::new(initial)),
        }
    }

    /// Explicitly applies a complete `ClockConfig` snapshot, failing loudly if the lock is poisoned.
    pub fn set_config(&self, next_config: ClockConfig) -> AppResult<()> {
        let mut guard = self
            .config
            .write()
            .map_err(|_| AppError::ClockLockPoisoned)?;
        *guard = next_config;
        Ok(())
    }
}

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }

    fn config(&self) -> ClockConfig {
        self.try_config()
            .expect("SystemClock configuration lock poisoned")
    }

    fn try_config(&self) -> AppResult<ClockConfig> {
        self.config
            .read()
            .map(|g| *g)
            .map_err(|_| AppError::ClockLockPoisoned)
    }
}

struct SystemClockPreparedCommit<'a> {
    guard: RwLockWriteGuard<'a, ClockConfig>,
    next_config: ClockConfig,
}

impl<'a> PreparedCommit<'a> for SystemClockPreparedCommit<'a> {
    fn publish(mut self: Box<Self>) {
        // Infallible, non-panicking Copy assignment while holding the pre-acquired write lock.
        *self.guard = self.next_config;
    }
}

struct SystemClockCommitPreparer {
    config: Arc<RwLock<ClockConfig>>,
    next_config: ClockConfig,
}

impl CommitPreparer for SystemClockCommitPreparer {
    fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
        // Lock order is strictly: writer_mutex -> clock_rwlock.write().
        // Readers only acquire clock_rwlock.read() and never writer_mutex, preventing deadlocks.
        let guard = self
            .config
            .write()
            .map_err(|_| AppError::ClockLockPoisoned)?;
        Ok(Box::new(SystemClockPreparedCommit {
            guard,
            next_config: self.next_config,
        }))
    }
}

impl ClockConfigSink for SystemClock {
    fn prepare_publish(&self, config: ClockConfig) -> Box<dyn CommitPreparer> {
        Box::new(SystemClockCommitPreparer {
            config: Arc::clone(&self.config),
            next_config: config,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveTime;
    use chrono_tz::{America, UTC};

    #[test]
    fn system_clock_surfaces_lock_poisoning_explicitly() {
        let clock = Arc::new(SystemClock::new(ClockConfig {
            timezone: UTC,
            day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        }));

        let poison_ref = Arc::clone(&clock.config);
        let _ = std::thread::spawn(move || {
            let _guard = poison_ref.write().unwrap();
            panic!("poison SystemClock lock");
        })
        .join();

        assert!(matches!(clock.try_config(), Err(AppError::ClockLockPoisoned)));
        assert!(matches!(
            clock.try_logical_today(),
            Err(AppError::ClockLockPoisoned)
        ));
        assert!(matches!(
            clock.set_config(ClockConfig {
                timezone: America::New_York,
                day_start_time: NaiveTime::from_hms_opt(5, 0, 0).unwrap(),
            }),
            Err(AppError::ClockLockPoisoned)
        ));

        let preparer = clock.prepare_publish(ClockConfig {
            timezone: America::New_York,
            day_start_time: NaiveTime::from_hms_opt(5, 0, 0).unwrap(),
        });
        assert!(matches!(preparer.prepare(), Err(AppError::ClockLockPoisoned)));
    }

    #[test]
    #[should_panic(expected = "SystemClock configuration lock poisoned")]
    fn system_clock_infallible_logical_today_fails_loudly_if_poisoned() {
        let clock = Arc::new(SystemClock::new(ClockConfig {
            timezone: UTC,
            day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        }));

        let poison_ref = Arc::clone(&clock.config);
        let _ = std::thread::spawn(move || {
            let _guard = poison_ref.write().unwrap();
            panic!("poison SystemClock lock");
        })
        .join();

        let _ = clock.logical_today();
    }
}

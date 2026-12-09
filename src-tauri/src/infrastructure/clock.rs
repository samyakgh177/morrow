use std::sync::{Arc, RwLock};

use chrono::{DateTime, Utc};

use crate::domain::clock::{Clock, ClockConfig, ClockConfigSink};
use crate::domain::error::{AppError, AppResult};
use crate::domain::uow::CommitPreparer;

/// Production clock backed by UTC system time and a single atomic `RwLock<ClockConfig>`.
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

struct SystemClockCommitPreparer {
    config: Arc<RwLock<ClockConfig>>,
    next_config: ClockConfig,
}

impl CommitPreparer for SystemClockCommitPreparer {
    fn around_commit(
        self: Box<Self>,
        commit_fn: &mut dyn FnMut() -> AppResult<()>,
    ) -> AppResult<()> {
        // Lock order is strictly: writer_mutex -> clock_rwlock.write().
        // Readers only acquire clock_rwlock.read() and never writer_mutex, preventing deadlocks.
        let mut guard = self
            .config
            .write()
            .map_err(|_| AppError::ClockLockPoisoned)?;

        // Commit SQLite while holding clock write lock so readers cannot observe committed DB
        // state before the in-memory ClockConfig snapshot updates.
        commit_fn()?;

        // Infallible atomic snapshot write (ClockConfig is Copy).
        *guard = self.next_config;
        Ok(())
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
    use chrono_tz::UTC;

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
                timezone: UTC,
                day_start_time: NaiveTime::from_hms_opt(5, 0, 0).unwrap(),
            }),
            Err(AppError::ClockLockPoisoned)
        ));
    }
}

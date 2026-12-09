use std::sync::Arc;

use chrono::NaiveDate;

use crate::domain::clock::{Clock, ClockConfig, compute_logical_day};
use crate::domain::error::AppResult;
use crate::domain::settings::{AppSettings, UpdateSettingsInput};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::settings_repo;

/// Application service coordinating settings reads, logical-day derivation, and transactional updates.
pub struct SettingsService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
}

impl SettingsService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    pub fn get_settings(&self) -> AppResult<AppSettings> {
        self.db.read(|tx| settings_repo::get(tx))
    }

    pub fn get_clock_config(&self) -> AppResult<ClockConfig> {
        self.db.read(|tx| settings_repo::get(tx)?.clock_config())
    }

    pub fn logical_today(&self) -> AppResult<NaiveDate> {
        let cfg = self.get_clock_config()?;
        Ok(compute_logical_day(
            self.clock.now_utc(),
            cfg.timezone,
            cfg.day_start_time,
        ))
    }

    pub fn update_settings(&self, input: UpdateSettingsInput) -> AppResult<AppSettings> {
        let now_iso = self.clock.now_utc_iso();
        self.db.transaction(|tx| {
            let current = settings_repo::get(tx)?;
            let updated = current.apply_update(input, now_iso)?;
            settings_repo::update(tx, &updated)
        })
    }
}

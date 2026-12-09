use std::sync::Arc;

use chrono_tz::Tz;

use crate::domain::clock::{Clock, ClockConfig, ClockConfigSink};
use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{AppSettings, UpdateSettingsInput, validate_hh_mm};
use crate::domain::uow::{UnitOfWork, UnitOfWorkExt};

/// Application service coordinating settings reads and transactional updates.
pub struct SettingsService {
    uow: Arc<dyn UnitOfWork>,
    clock: Arc<dyn Clock>,
    clock_sink: Arc<dyn ClockConfigSink>,
}

impl SettingsService {
    pub fn new(
        uow: Arc<dyn UnitOfWork>,
        clock: Arc<dyn Clock>,
        clock_sink: Arc<dyn ClockConfigSink>,
    ) -> Self {
        Self {
            uow,
            clock,
            clock_sink,
        }
    }

    pub fn get_settings(&self) -> AppResult<AppSettings> {
        self.uow.read(|repos| repos.settings().get())
    }

    pub fn update_settings(&self, input: UpdateSettingsInput) -> AppResult<AppSettings> {
        let now_iso = self.clock.now_utc_iso();
        self.uow.write(|repos| {
            let current = repos.settings().get()?;
            let updated = current.apply_update(input, now_iso)?;
            let tz: Tz = updated
                .timezone
                .parse()
                .map_err(|_| AppError::Validation("Timezone must be a valid IANA identifier.".into()))?;
            let day_start = validate_hh_mm(&updated.day_start_time)?;
            let saved = repos.settings().update(&updated)?;

            let next_config = ClockConfig {
                timezone: tz,
                day_start_time: day_start,
            };
            repos.prepare_commit(self.clock_sink.prepare_publish(next_config));

            Ok(saved)
        })
    }
}

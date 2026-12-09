use std::sync::Arc;

use crate::domain::clock::Clock;
use crate::domain::error::AppResult;
use crate::domain::settings::{AppSettings, UpdateSettingsInput};
use crate::domain::uow::{UnitOfWork, UnitOfWorkExt};

/// Application service coordinating settings reads and transactional updates.
pub struct SettingsService {
    uow: Arc<dyn UnitOfWork>,
    clock: Arc<dyn Clock>,
}

impl SettingsService {
    pub fn new(uow: Arc<dyn UnitOfWork>, clock: Arc<dyn Clock>) -> Self {
        Self { uow, clock }
    }

    pub fn get_settings(&self) -> AppResult<AppSettings> {
        self.uow.read(|repos| repos.settings().get())
    }

    pub fn update_settings(&self, input: UpdateSettingsInput) -> AppResult<AppSettings> {
        let now_iso = self.clock.now_utc_iso();
        self.uow.write(|repos| {
            let current = repos.settings().get()?;
            let updated = current.apply_update(input, now_iso)?;
            repos.settings().update(&updated)
        })
    }
}

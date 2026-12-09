use std::path::Path;
use std::sync::Arc;

use chrono::NaiveTime;
use chrono_tz::Tz;

use crate::application::settings_service::SettingsService;
use crate::domain::clock::ClockConfig;
use crate::domain::error::AppResult;
use crate::domain::settings::validate_hh_mm;
use crate::domain::uow::UnitOfWorkExt;
use crate::infrastructure::clock::SystemClock;
use crate::infrastructure::db::{DatabaseManager, detect_system_iana_timezone};
use crate::infrastructure::uow_sqlite::SqliteUnitOfWork;

/// Shared backend state managed by Tauri.
pub struct AppState {
    pub db: Arc<DatabaseManager>,
    pub clock: Arc<SystemClock>,
    pub settings_service: Arc<SettingsService>,
}

impl AppState {
    /// Opens the SQLite WAL database, runs migrations, initializes clock from settings, and wires services.
    pub fn initialize(app_data_dir: &Path) -> AppResult<Self> {
        Self::initialize_with_timezone_detector(app_data_dir, detect_system_iana_timezone)
    }

    /// Production startup wiring with an injectable timezone detector for deterministic testing.
    pub fn initialize_with_timezone_detector<F>(
        app_data_dir: &Path,
        tz_detector: F,
    ) -> AppResult<Self>
    where
        F: FnOnce() -> Option<String>,
    {
        let db = Arc::new(DatabaseManager::open_with_timezone_detector(
            app_data_dir.join("morrow.sqlite"),
            tz_detector,
        )?);
        let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
        let initial = uow.read(|repos| repos.settings().get())?;

        let tz: Tz = initial.timezone.parse().unwrap_or(chrono_tz::UTC);
        let day_start = validate_hh_mm(&initial.day_start_time)
            .unwrap_or_else(|_| NaiveTime::from_hms_opt(4, 0, 0).expect("valid 04:00"));
        let clock = Arc::new(SystemClock::new(ClockConfig {
            timezone: tz,
            day_start_time: day_start,
        }));
        let settings_service = Arc::new(SettingsService::new(
            uow,
            clock.clone(),
            clock.clone(),
        ));

        Ok(Self {
            db,
            clock,
            settings_service,
        })
    }
}

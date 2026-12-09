use std::path::Path;
use std::sync::Arc;

use chrono::NaiveTime;
use chrono_tz::Tz;

use crate::application::settings_service::SettingsService;
use crate::domain::error::AppResult;
use crate::domain::settings::validate_hh_mm;
use crate::infrastructure::clock::SystemClock;
use crate::infrastructure::db::DatabaseManager;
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
        let db = Arc::new(DatabaseManager::open(app_data_dir.join("morrow.sqlite"))?);
        let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));

        let bootstrap_clock = Arc::new(SystemClock::new(
            chrono_tz::UTC,
            NaiveTime::from_hms_opt(4, 0, 0).expect("valid 04:00"),
        ));
        let bootstrap_service = SettingsService::new(
            uow.clone(),
            bootstrap_clock.clone(),
            bootstrap_clock.clone(),
        );
        let initial = bootstrap_service.get_settings()?;

        let tz: Tz = initial.timezone.parse().unwrap_or(chrono_tz::UTC);
        let day_start = validate_hh_mm(&initial.day_start_time)
            .unwrap_or_else(|_| NaiveTime::from_hms_opt(4, 0, 0).expect("valid 04:00"));
        bootstrap_clock.update_config(tz, day_start);

        Ok(Self {
            db,
            clock: bootstrap_clock,
            settings_service: Arc::new(bootstrap_service),
        })
    }
}

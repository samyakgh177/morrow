use std::path::Path;
use std::sync::Arc;

use crate::application::backup_service::BackupService;
use crate::application::calendar_service::CalendarService;
use crate::application::habit_service::HabitService;
use crate::application::history_service::HistoryService;
use crate::application::inbox_service::InboxService;
use crate::application::journal_service::JournalService;
use crate::application::note_service::NoteService;
use crate::application::organization_service::OrganizationService;
use crate::application::plan_import_service::PlanImportService;
use crate::application::plan_service::PlanService;
use crate::application::recurrence_service::RecurrenceService;
use crate::application::rollover_service::RolloverService;
use crate::application::settings_service::SettingsService;
use crate::application::task_service::TaskService;
use crate::application::timer_service::TimerService;
use crate::domain::error::AppResult;
use crate::infrastructure::clock::SystemClock;
use crate::infrastructure::db::{Database, detect_system_iana_timezone};
use crate::infrastructure::id::UuidV7Generator;

/// Shared backend state managed by Tauri.
pub struct AppState {
    pub db: Arc<Database>,
    pub clock: Arc<SystemClock>,
    pub backup_service: Arc<BackupService>,
    pub settings_service: Arc<SettingsService>,
    pub task_service: Arc<TaskService>,
    pub rollover_service: Arc<RolloverService>,
    pub inbox_service: Arc<InboxService>,
    pub journal_service: Arc<JournalService>,
    pub note_service: Arc<NoteService>,
    pub timer_service: Arc<TimerService>,
    pub recurrence_service: Arc<RecurrenceService>,
    pub calendar_service: Arc<CalendarService>,
    pub habit_service: Arc<HabitService>,
    pub history_service: Arc<HistoryService>,
    pub organization_service: Arc<OrganizationService>,
    pub plan_service: Arc<PlanService>,
    pub plan_import_service: Arc<PlanImportService>,
}

impl AppState {
    /// Opens the SQLite WAL database, runs migrations, and wires application services.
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
        let db = Arc::new(Database::open_with_timezone_detector(
            app_data_dir.join("morrow.sqlite"),
            tz_detector,
        )?);
        let clock = Arc::new(SystemClock);
        let ids = Arc::new(UuidV7Generator);
        let backup_service = Arc::new(BackupService::new(Arc::clone(&db), clock.clone()));
        let settings_service = Arc::new(SettingsService::new(Arc::clone(&db), clock.clone()));
        let task_service = Arc::new(TaskService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let rollover_service = Arc::new(RolloverService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let inbox_service = Arc::new(InboxService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let journal_service = Arc::new(JournalService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let note_service = Arc::new(NoteService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let timer_service = Arc::new(TimerService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let recurrence_service = Arc::new(RecurrenceService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let calendar_service = Arc::new(CalendarService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let habit_service = Arc::new(HabitService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let history_service = Arc::new(HistoryService::new(Arc::clone(&db)));
        let organization_service = Arc::new(OrganizationService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let plan_service = Arc::new(PlanService::new(
            Arc::clone(&db),
            clock.clone(),
            ids.clone(),
        ));
        let plan_import_service = Arc::new(PlanImportService::new(
            Arc::clone(&db),
            clock.clone(),
            ids,
            Arc::clone(&backup_service),
        ));

        Ok(Self {
            db,
            clock,
            backup_service,
            settings_service,
            task_service,
            rollover_service,
            inbox_service,
            journal_service,
            note_service,
            timer_service,
            recurrence_service,
            calendar_service,
            habit_service,
            history_service,
            organization_service,
            plan_service,
            plan_import_service,
        })
    }
}

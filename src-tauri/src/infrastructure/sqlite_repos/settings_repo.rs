use rusqlite::{Connection, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{
    AppSettings, CalendarView, MissedPolicy, Priority, RolloverPolicy, Theme, TimeFormat,
    TodayLayout, WeekStart,
};
use crate::domain::uow::SettingsRepository;
use crate::infrastructure::error_map::map_sqlite_error;

/// SQLite repository for the singleton `app_settings` row.
pub struct SqliteSettingsRepo<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteSettingsRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl<'a> SettingsRepository for SqliteSettingsRepo<'a> {
    fn get(&self) -> AppResult<AppSettings> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT
                    device_id, theme, time_format, week_starts_on, timezone,
                    day_start_time, default_priority, default_rollover_policy,
                    auto_rollover_enabled, ask_before_carry_forward,
                    show_completed_tasks, show_cancelled_tasks, show_missed_in_history,
                    today_layout, default_missed_policy, recurrence_horizon_days,
                    default_calendar_view, default_event_duration_minutes,
                    auto_backup_enabled, backup_retention_count,
                    created_at, updated_at, version
                 FROM app_settings
                 WHERE id = 1",
            )
            .map_err(map_sqlite_error)?;

        let row = stmt
            .query_row([], |r| {
                Ok(RawSettingsRow {
                    device_id: r.get(0)?,
                    theme: r.get(1)?,
                    time_format: r.get(2)?,
                    week_starts_on: r.get(3)?,
                    timezone: r.get(4)?,
                    day_start_time: r.get(5)?,
                    default_priority: r.get(6)?,
                    default_rollover_policy: r.get(7)?,
                    auto_rollover_enabled: r.get(8)?,
                    ask_before_carry_forward: r.get(9)?,
                    show_completed_tasks: r.get(10)?,
                    show_cancelled_tasks: r.get(11)?,
                    show_missed_in_history: r.get(12)?,
                    today_layout: r.get(13)?,
                    default_missed_policy: r.get(14)?,
                    recurrence_horizon_days: r.get(15)?,
                    default_calendar_view: r.get(16)?,
                    default_event_duration_minutes: r.get(17)?,
                    auto_backup_enabled: r.get(18)?,
                    backup_retention_count: r.get(19)?,
                    created_at: r.get(20)?,
                    updated_at: r.get(21)?,
                    version: r.get(22)?,
                })
            })
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    AppError::NotFound("Application settings record not found.".into())
                }
                other => map_sqlite_error(other),
            })?;

        row.into_domain()
    }

    fn update(&self, settings: &AppSettings) -> AppResult<AppSettings> {
        let affected = self
            .conn
            .execute(
                "UPDATE app_settings SET
                    theme = ?1,
                    time_format = ?2,
                    week_starts_on = ?3,
                    timezone = ?4,
                    day_start_time = ?5,
                    default_priority = ?6,
                    default_rollover_policy = ?7,
                    auto_rollover_enabled = ?8,
                    ask_before_carry_forward = ?9,
                    show_completed_tasks = ?10,
                    show_cancelled_tasks = ?11,
                    show_missed_in_history = ?12,
                    today_layout = ?13,
                    default_missed_policy = ?14,
                    recurrence_horizon_days = ?15,
                    default_calendar_view = ?16,
                    default_event_duration_minutes = ?17,
                    auto_backup_enabled = ?18,
                    backup_retention_count = ?19,
                    updated_at = ?20,
                    version = version + 1
                 WHERE id = 1 AND version = ?21",
                params![
                    settings.theme.as_str(),
                    settings.time_format.as_str(),
                    settings.week_starts_on.as_str(),
                    settings.timezone,
                    settings.day_start_time,
                    settings.default_priority.as_str(),
                    settings.default_rollover_policy.as_str(),
                    i32::from(settings.auto_rollover_enabled),
                    i32::from(settings.ask_before_carry_forward),
                    i32::from(settings.show_completed_tasks),
                    i32::from(settings.show_cancelled_tasks),
                    i32::from(settings.show_missed_in_history),
                    settings.today_layout.as_str(),
                    settings.default_missed_policy.as_str(),
                    settings.recurrence_horizon_days,
                    settings.default_calendar_view.as_str(),
                    settings.default_event_duration_minutes,
                    i32::from(settings.auto_backup_enabled),
                    settings.backup_retention_count,
                    settings.updated_at,
                    settings.version,
                ],
            )
            .map_err(map_sqlite_error)?;

        if affected == 0 {
            return Err(AppError::Validation(
                "Settings were modified concurrently. Please reload and try again.".into(),
            ));
        }

        self.get()
    }
}

struct RawSettingsRow {
    device_id: String,
    theme: String,
    time_format: String,
    week_starts_on: String,
    timezone: String,
    day_start_time: String,
    default_priority: String,
    default_rollover_policy: String,
    auto_rollover_enabled: i32,
    ask_before_carry_forward: i32,
    show_completed_tasks: i32,
    show_cancelled_tasks: i32,
    show_missed_in_history: i32,
    today_layout: String,
    default_missed_policy: String,
    recurrence_horizon_days: i32,
    default_calendar_view: String,
    default_event_duration_minutes: i32,
    auto_backup_enabled: i32,
    backup_retention_count: i32,
    created_at: String,
    updated_at: String,
    version: i32,
}

impl RawSettingsRow {
    fn into_domain(self) -> AppResult<AppSettings> {
        Ok(AppSettings {
            device_id: self.device_id,
            theme: Theme::from_db(&self.theme)?,
            time_format: TimeFormat::from_db(&self.time_format)?,
            week_starts_on: WeekStart::from_db(&self.week_starts_on)?,
            timezone: self.timezone,
            day_start_time: self.day_start_time,
            default_priority: Priority::from_db(&self.default_priority)?,
            default_rollover_policy: RolloverPolicy::from_db(&self.default_rollover_policy)?,
            auto_rollover_enabled: self.auto_rollover_enabled != 0,
            ask_before_carry_forward: self.ask_before_carry_forward != 0,
            show_completed_tasks: self.show_completed_tasks != 0,
            show_cancelled_tasks: self.show_cancelled_tasks != 0,
            show_missed_in_history: self.show_missed_in_history != 0,
            today_layout: TodayLayout::from_db(&self.today_layout)?,
            default_missed_policy: MissedPolicy::from_db(&self.default_missed_policy)?,
            recurrence_horizon_days: self.recurrence_horizon_days,
            default_calendar_view: CalendarView::from_db(&self.default_calendar_view)?,
            default_event_duration_minutes: self.default_event_duration_minutes,
            auto_backup_enabled: self.auto_backup_enabled != 0,
            backup_retention_count: self.backup_retention_count,
            created_at: self.created_at,
            updated_at: self.updated_at,
            version: self.version,
        })
    }
}

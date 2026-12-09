use chrono::NaiveTime;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::clock::ClockConfig;
use crate::domain::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Dark,
    Light,
    System,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::System => "system",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "dark" => Ok(Self::Dark),
            "light" => Ok(Self::Light),
            "system" => Ok(Self::System),
            _ => Err(AppError::Validation(format!("Invalid theme: {value}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TimeFormat {
    #[serde(rename = "12h")]
    TwelveHour,
    #[serde(rename = "24h")]
    TwentyFourHour,
}

impl TimeFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwelveHour => "12h",
            Self::TwentyFourHour => "24h",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "12h" => Ok(Self::TwelveHour),
            "24h" => Ok(Self::TwentyFourHour),
            _ => Err(AppError::Validation(format!(
                "Invalid time format: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum WeekStart {
    Monday,
    Sunday,
    Saturday,
}

impl WeekStart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monday => "monday",
            Self::Sunday => "sunday",
            Self::Saturday => "saturday",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "monday" => Ok(Self::Monday),
            "sunday" => Ok(Self::Sunday),
            "saturday" => Ok(Self::Saturday),
            _ => Err(AppError::Validation(format!("Invalid week start: {value}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "urgent" => Ok(Self::Urgent),
            _ => Err(AppError::Validation(format!("Invalid priority: {value}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RolloverPolicy {
    CarryForward,
    Ask,
    Never,
}

impl RolloverPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CarryForward => "carry_forward",
            Self::Ask => "ask",
            Self::Never => "never",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "carry_forward" => Ok(Self::CarryForward),
            "ask" => Ok(Self::Ask),
            "never" => Ok(Self::Never),
            _ => Err(AppError::Validation(format!(
                "Invalid rollover policy: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TodayLayout {
    Timeline,
    GroupedByPlan,
}

impl TodayLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timeline => "timeline",
            Self::GroupedByPlan => "grouped_by_plan",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "timeline" => Ok(Self::Timeline),
            "grouped_by_plan" => Ok(Self::GroupedByPlan),
            _ => Err(AppError::Validation(format!(
                "Invalid today layout: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MissedPolicy {
    KeepAsMissed,
    Skip,
    Ask,
}

impl MissedPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KeepAsMissed => "keep_as_missed",
            Self::Skip => "skip",
            Self::Ask => "ask",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "keep_as_missed" => Ok(Self::KeepAsMissed),
            "skip" => Ok(Self::Skip),
            "ask" => Ok(Self::Ask),
            _ => Err(AppError::Validation(format!(
                "Invalid missed policy: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CalendarView {
    Day,
    Week,
    Month,
}

impl CalendarView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            _ => Err(AppError::Validation(format!(
                "Invalid calendar view: {value}"
            ))),
        }
    }
}

/// Application settings domain entity mapped to `app_settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub device_id: String,
    pub theme: Theme,
    pub time_format: TimeFormat,
    pub week_starts_on: WeekStart,
    pub timezone: String,
    pub day_start_time: String,
    pub default_priority: Priority,
    pub default_rollover_policy: RolloverPolicy,
    pub auto_rollover_enabled: bool,
    pub ask_before_carry_forward: bool,
    pub show_completed_tasks: bool,
    pub show_cancelled_tasks: bool,
    pub show_missed_in_history: bool,
    pub today_layout: TodayLayout,
    pub default_missed_policy: MissedPolicy,
    pub recurrence_horizon_days: i32,
    pub default_calendar_view: CalendarView,
    pub default_event_duration_minutes: i32,
    pub auto_backup_enabled: bool,
    pub backup_retention_count: i32,
    pub created_at: String,
    pub updated_at: String,
    pub version: i32,
}

/// Partial/full input for updating persisted settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub theme: Option<Theme>,
    pub time_format: Option<TimeFormat>,
    pub week_starts_on: Option<WeekStart>,
    pub timezone: Option<String>,
    pub day_start_time: Option<String>,
    pub default_priority: Option<Priority>,
    pub default_rollover_policy: Option<RolloverPolicy>,
    pub auto_rollover_enabled: Option<bool>,
    pub ask_before_carry_forward: Option<bool>,
    pub show_completed_tasks: Option<bool>,
    pub show_cancelled_tasks: Option<bool>,
    pub show_missed_in_history: Option<bool>,
    pub today_layout: Option<TodayLayout>,
    pub default_missed_policy: Option<MissedPolicy>,
    pub recurrence_horizon_days: Option<i32>,
    pub default_calendar_view: Option<CalendarView>,
    pub default_event_duration_minutes: Option<i32>,
    pub auto_backup_enabled: Option<bool>,
    pub backup_retention_count: Option<i32>,
}

impl AppSettings {
    /// Extracts a validated `ClockConfig` snapshot from persisted settings.
    pub fn clock_config(&self) -> AppResult<ClockConfig> {
        let timezone = self.timezone.parse::<Tz>().map_err(|_| {
            AppError::Validation("Timezone must be a valid IANA identifier.".into())
        })?;
        let day_start_time = validate_hh_mm(&self.day_start_time)?;
        Ok(ClockConfig {
            timezone,
            day_start_time,
        })
    }

    /// Applies validated settings updates and returns the updated entity.
    pub fn apply_update(
        mut self,
        input: UpdateSettingsInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        if let Some(theme) = input.theme {
            self.theme = theme;
        }
        if let Some(time_format) = input.time_format {
            self.time_format = time_format;
        }
        if let Some(week_starts_on) = input.week_starts_on {
            self.week_starts_on = week_starts_on;
        }
        if let Some(timezone) = input.timezone {
            timezone.parse::<Tz>().map_err(|_| {
                AppError::Validation("Timezone must be a valid IANA identifier.".into())
            })?;
            self.timezone = timezone;
        }
        if let Some(day_start_time) = input.day_start_time {
            validate_hh_mm(&day_start_time)?;
            self.day_start_time = day_start_time;
        }
        if let Some(default_priority) = input.default_priority {
            self.default_priority = default_priority;
        }
        if let Some(default_rollover_policy) = input.default_rollover_policy {
            self.default_rollover_policy = default_rollover_policy;
        }
        if let Some(auto_rollover_enabled) = input.auto_rollover_enabled {
            self.auto_rollover_enabled = auto_rollover_enabled;
        }
        if let Some(ask_before_carry_forward) = input.ask_before_carry_forward {
            self.ask_before_carry_forward = ask_before_carry_forward;
        }
        if let Some(show_completed_tasks) = input.show_completed_tasks {
            self.show_completed_tasks = show_completed_tasks;
        }
        if let Some(show_cancelled_tasks) = input.show_cancelled_tasks {
            self.show_cancelled_tasks = show_cancelled_tasks;
        }
        if let Some(show_missed_in_history) = input.show_missed_in_history {
            self.show_missed_in_history = show_missed_in_history;
        }
        if let Some(today_layout) = input.today_layout {
            self.today_layout = today_layout;
        }
        if let Some(default_missed_policy) = input.default_missed_policy {
            self.default_missed_policy = default_missed_policy;
        }
        if let Some(horizon) = input.recurrence_horizon_days {
            if !(7..=365).contains(&horizon) {
                return Err(AppError::Validation(
                    "Recurrence horizon must be between 7 and 365 days.".into(),
                ));
            }
            self.recurrence_horizon_days = horizon;
        }
        if let Some(view) = input.default_calendar_view {
            self.default_calendar_view = view;
        }
        if let Some(duration) = input.default_event_duration_minutes {
            if duration <= 0 {
                return Err(AppError::Validation(
                    "Default event duration must be greater than zero.".into(),
                ));
            }
            self.default_event_duration_minutes = duration;
        }
        if let Some(auto_backup) = input.auto_backup_enabled {
            self.auto_backup_enabled = auto_backup;
        }
        if let Some(retention) = input.backup_retention_count {
            if retention < 1 {
                return Err(AppError::Validation(
                    "Backup retention count must be at least 1.".into(),
                ));
            }
            self.backup_retention_count = retention;
        }

        self.updated_at = now_utc_iso;
        Ok(self)
    }
}

/// Validates strict `HH:MM` wall-clock format.
pub fn validate_hh_mm(value: &str) -> AppResult<NaiveTime> {
    if value.len() != 5 {
        return Err(AppError::Validation(
            "Day start time must use HH:MM format.".into(),
        ));
    }
    NaiveTime::parse_from_str(value, "%H:%M")
        .map_err(|_| AppError::Validation("Day start time must be a valid HH:MM time.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_settings() -> AppSettings {
        AppSettings {
            device_id: "01900000-0000-7000-8000-000000000001".into(),
            theme: Theme::System,
            time_format: TimeFormat::TwentyFourHour,
            week_starts_on: WeekStart::Monday,
            timezone: "UTC".into(),
            day_start_time: "04:00".into(),
            default_priority: Priority::Medium,
            default_rollover_policy: RolloverPolicy::CarryForward,
            auto_rollover_enabled: true,
            ask_before_carry_forward: false,
            show_completed_tasks: true,
            show_cancelled_tasks: false,
            show_missed_in_history: true,
            today_layout: TodayLayout::Timeline,
            default_missed_policy: MissedPolicy::KeepAsMissed,
            recurrence_horizon_days: 30,
            default_calendar_view: CalendarView::Week,
            default_event_duration_minutes: 60,
            auto_backup_enabled: true,
            backup_retention_count: 10,
            created_at: "2026-12-09T00:00:00.000Z".into(),
            updated_at: "2026-12-09T00:00:00.000Z".into(),
            version: 1,
        }
    }

    #[test]
    fn rejects_invalid_timezone_and_day_start() {
        let s = sample_settings();
        let bad_tz = UpdateSettingsInput {
            timezone: Some("Mars/Olympus".into()),
            ..Default::default()
        };
        assert!(
            s.clone()
                .apply_update(bad_tz, "2026-12-09T01:00:00.000Z".into())
                .is_err()
        );

        let bad_time = UpdateSettingsInput {
            day_start_time: Some("25:00".into()),
            ..Default::default()
        };
        assert!(
            s.apply_update(bad_time, "2026-12-09T01:00:00.000Z".into())
                .is_err()
        );
    }
}

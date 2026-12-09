use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::calendar::validate_local_date;
use crate::domain::error::{AppError, AppResult};
use crate::domain::recurrence::RecurrenceWeekday;
use crate::domain::settings::{WeekStart, validate_hh_mm};
use crate::domain::task::deserialize_patch_field;

pub const NUMERIC_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HabitTrackingType {
    Boolean,
    Numeric,
    Duration,
}

impl HabitTrackingType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Numeric => "numeric",
            Self::Duration => "duration",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "boolean" => Ok(Self::Boolean),
            "numeric" => Ok(Self::Numeric),
            "duration" => Ok(Self::Duration),
            _ => Err(AppError::Validation(format!(
                "Invalid habit tracking_type: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HabitFrequency {
    #[default]
    Daily,
    Weekly,
    Monthly,
    Custom,
}

impl HabitFrequency {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Custom => "custom",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "daily" => Ok(Self::Daily),
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            "custom" => Ok(Self::Custom),
            _ => Err(AppError::Validation(format!(
                "Invalid habit frequency: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HabitStatus {
    Active,
    Paused,
    Archived,
}

impl HabitStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid habit status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HabitLogStatus {
    Completed,
    Skipped,
    Rest,
}

impl HabitLogStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Skipped => "skipped",
            Self::Rest => "rest",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "completed" => Ok(Self::Completed),
            "skipped" => Ok(Self::Skipped),
            "rest" => Ok(Self::Rest),
            _ => Err(AppError::Validation(format!(
                "Invalid habit_log status: {value}"
            ))),
        }
    }
}

/// Habit definition entity mapped to `habits`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    pub id: String,
    pub area_id: Option<String>,
    pub goal_id: Option<String>,
    pub project_id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub tracking_type: HabitTrackingType,
    pub frequency: HabitFrequency,
    pub target_count: Option<i32>,
    pub target_value: Option<f64>,
    pub min_threshold: Option<f64>,
    pub unit: Option<String>,
    pub weekdays: Vec<RecurrenceWeekday>,
    pub rest_days: Vec<RecurrenceWeekday>,
    pub interval_value: i32,
    pub start_date: String,
    pub end_date: Option<String>,
    pub reminder_time: Option<String>,
    pub status: HabitStatus,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Habit daily log entry mapped to `habit_logs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitLog {
    pub id: String,
    pub habit_id: String,
    pub log_date: String,
    pub status: HabitLogStatus,
    pub numeric_value: Option<f64>,
    pub duration_seconds: Option<i32>,
    pub note: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateHabitInput {
    pub name: String,
    pub description: Option<String>,
    pub tracking_type: Option<HabitTrackingType>,
    pub frequency: HabitFrequency,
    pub target_count: Option<i32>,
    pub target_value: Option<f64>,
    pub min_threshold: Option<f64>,
    pub unit: Option<String>,
    pub weekdays: Option<Vec<RecurrenceWeekday>>,
    pub rest_days: Option<Vec<RecurrenceWeekday>>,
    pub interval_value: Option<i32>,
    pub start_date: String,
    pub end_date: Option<String>,
    pub reminder_time: Option<String>,
    pub area_id: Option<String>,
    pub goal_id: Option<String>,
    pub project_id: Option<String>,
}

/// Input for updating an existing habit.
/// `tracking_type` is intentionally absent: immutable after habit creation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHabitInput {
    pub id: String,
    pub expected_version: i32,
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub frequency: Option<HabitFrequency>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub target_count: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<f64>)]
    pub target_value: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<f64>)]
    pub min_threshold: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub unit: Option<Option<String>>,
    pub weekdays: Option<Vec<RecurrenceWeekday>>,
    pub rest_days: Option<Vec<RecurrenceWeekday>>,
    pub interval_value: Option<i32>,
    pub start_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub end_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub reminder_time: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub goal_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitFilter {
    pub status: Option<HabitStatus>,
    pub include_deleted: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LogHabitInput {
    pub habit_id: String,
    pub log_date: String,
    pub status: HabitLogStatus,
    pub numeric_value: Option<f64>,
    pub duration_seconds: Option<i32>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHabitLogInput {
    pub id: String,
    pub expected_version: i32,
    pub numeric_value: Option<f64>,
    pub duration_seconds: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitLogFilter {
    pub habit_id: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub include_deleted: Option<bool>,
}

fn validate_habit_name(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Habit name cannot be empty.".into()));
    }
    Ok(trimmed.to_string())
}

fn normalize_optional_text(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn dedupe_weekdays(days: Vec<RecurrenceWeekday>) -> Vec<RecurrenceWeekday> {
    let mut out = Vec::new();
    for d in days {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

fn validate_optional_reminder_time(raw: Option<String>) -> AppResult<Option<String>> {
    match normalize_optional_text(raw) {
        None => Ok(None),
        Some(t) => {
            validate_hh_mm(&t)?;
            Ok(Some(t))
        }
    }
}

fn validate_habit_targets(
    tracking_type: HabitTrackingType,
    target_count: Option<i32>,
    target_value: Option<f64>,
    min_threshold: Option<f64>,
    interval_value: i32,
) -> AppResult<()> {
    if interval_value < 1 {
        return Err(AppError::Validation(
            "Habit interval_value must be at least 1.".into(),
        ));
    }
    if let Some(tc) = target_count
        && tc < 1
    {
        return Err(AppError::Validation(
            "Habit target_count must be at least 1.".into(),
        ));
    }
    if let Some(tv) = target_value
        && (!tv.is_finite() || tv <= 0.0)
    {
        return Err(AppError::Validation(
            "Habit target_value must be greater than 0.".into(),
        ));
    }
    if let Some(mt) = min_threshold
        && (!mt.is_finite() || mt <= 0.0)
    {
        return Err(AppError::Validation(
            "Habit min_threshold must be greater than 0.".into(),
        ));
    }
    if let (Some(mt), Some(tv)) = (min_threshold, target_value)
        && mt > tv
    {
        return Err(AppError::Validation(
            "Habit min_threshold cannot exceed target_value.".into(),
        ));
    }
    if tracking_type == HabitTrackingType::Boolean
        && (target_value.is_some() || min_threshold.is_some())
    {
        return Err(AppError::Validation(
            "Boolean habits cannot specify target_value or min_threshold.".into(),
        ));
    }
    Ok(())
}

fn validate_date_bounds(
    start_raw: &str,
    end_raw: Option<&str>,
) -> AppResult<(String, Option<String>)> {
    let start_str = validate_local_date(start_raw, "start_date")?;
    let start = NaiveDate::parse_from_str(&start_str, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Invalid start_date.".into()))?;
    let end_str = match end_raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(raw_e) => {
            let e_str = validate_local_date(raw_e, "end_date")?;
            let end = NaiveDate::parse_from_str(&e_str, "%Y-%m-%d")
                .map_err(|_| AppError::Validation("Invalid end_date.".into()))?;
            if end < start {
                return Err(AppError::Validation(
                    "Habit end_date cannot be earlier than start_date.".into(),
                ));
            }
            Some(e_str)
        }
    };
    Ok((start_str, end_str))
}

impl Habit {
    pub fn new(id: String, input: CreateHabitInput, now_utc_iso: String) -> AppResult<Self> {
        let name = validate_habit_name(&input.name)?;
        let tracking_type = input.tracking_type.unwrap_or(HabitTrackingType::Boolean);
        let interval_value = input.interval_value.unwrap_or(1);
        validate_habit_targets(
            tracking_type,
            input.target_count,
            input.target_value,
            input.min_threshold,
            interval_value,
        )?;
        let (start_date, end_date) =
            validate_date_bounds(&input.start_date, input.end_date.as_deref())?;
        let reminder_time = validate_optional_reminder_time(input.reminder_time)?;

        Ok(Self {
            id,
            area_id: normalize_optional_text(input.area_id),
            goal_id: normalize_optional_text(input.goal_id),
            project_id: normalize_optional_text(input.project_id),
            name,
            description: normalize_optional_text(input.description),
            tracking_type,
            frequency: input.frequency,
            target_count: input.target_count,
            target_value: input.target_value,
            min_threshold: input.min_threshold,
            unit: normalize_optional_text(input.unit),
            weekdays: dedupe_weekdays(input.weekdays.unwrap_or_default()),
            rest_days: dedupe_weekdays(input.rest_days.unwrap_or_default()),
            interval_value,
            start_date,
            end_date,
            reminder_time,
            status: HabitStatus::Active,
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdateHabitInput, now_utc_iso: String) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Deleted habits must be restored before editing.".into(),
            ));
        }

        if let Some(name) = input.name {
            self.name = validate_habit_name(&name)?;
        }
        if let Some(description) = input.description {
            self.description = normalize_optional_text(description);
        }
        if let Some(frequency) = input.frequency {
            self.frequency = frequency;
        }
        if let Some(target_count) = input.target_count {
            self.target_count = target_count;
        }
        if let Some(target_value) = input.target_value {
            self.target_value = target_value;
        }
        if let Some(min_threshold) = input.min_threshold {
            self.min_threshold = min_threshold;
        }
        if let Some(unit) = input.unit {
            self.unit = normalize_optional_text(unit);
        }
        if let Some(weekdays) = input.weekdays {
            self.weekdays = dedupe_weekdays(weekdays);
        }
        if let Some(rest_days) = input.rest_days {
            self.rest_days = dedupe_weekdays(rest_days);
        }
        if let Some(interval_value) = input.interval_value {
            self.interval_value = interval_value;
        }
        if let Some(start_date) = input.start_date {
            self.start_date = start_date;
        }
        if let Some(end_date) = input.end_date {
            self.end_date = end_date;
        }
        if let Some(reminder_time) = input.reminder_time {
            self.reminder_time = validate_optional_reminder_time(reminder_time)?;
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_text(area_id);
        }
        if let Some(goal_id) = input.goal_id {
            self.goal_id = normalize_optional_text(goal_id);
        }
        if let Some(project_id) = input.project_id {
            self.project_id = normalize_optional_text(project_id);
        }

        validate_habit_targets(
            self.tracking_type,
            self.target_count,
            self.target_value,
            self.min_threshold,
            self.interval_value,
        )?;
        let (s, e) = validate_date_bounds(&self.start_date, self.end_date.as_deref())?;
        self.start_date = s;
        self.end_date = e;
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.name != other.name
            || self.description != other.description
            || self.frequency != other.frequency
            || self.target_count != other.target_count
            || self.target_value != other.target_value
            || self.min_threshold != other.min_threshold
            || self.unit != other.unit
            || self.weekdays != other.weekdays
            || self.rest_days != other.rest_days
            || self.interval_value != other.interval_value
            || self.start_date != other.start_date
            || self.end_date != other.end_date
            || self.reminder_time != other.reminder_time
            || self.area_id != other.area_id
            || self.goal_id != other.goal_id
            || self.project_id != other.project_id
    }
}

impl HabitLog {
    pub fn new(
        id: String,
        habit: &Habit,
        input: LogHabitInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        if habit.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Cannot log activity for a deleted habit.".into(),
            ));
        }
        if habit.status == HabitStatus::Archived {
            return Err(AppError::Validation(
                "Cannot log activity for an archived habit.".into(),
            ));
        }
        let log_date = validate_local_date(&input.log_date, "log_date")?;

        validate_log_payload(
            habit.tracking_type,
            input.status,
            input.numeric_value,
            input.duration_seconds,
        )?;

        Ok(Self {
            id,
            habit_id: habit.id.clone(),
            log_date,
            status: input.status,
            numeric_value: input.numeric_value,
            duration_seconds: input.duration_seconds,
            note: normalize_optional_text(input.note),
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(
        mut self,
        habit: &Habit,
        input: UpdateHabitLogInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Deleted habit logs cannot be edited.".into(),
            ));
        }
        if let Some(nv) = input.numeric_value {
            self.numeric_value = Some(nv);
        }
        if let Some(ds) = input.duration_seconds {
            self.duration_seconds = Some(ds);
        }
        if let Some(note) = input.note {
            self.note = normalize_optional_text(note);
        }

        validate_log_payload(
            habit.tracking_type,
            self.status,
            self.numeric_value,
            self.duration_seconds,
        )?;
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.numeric_value != other.numeric_value
            || self.duration_seconds != other.duration_seconds
            || self.note != other.note
    }
}

fn validate_log_payload(
    tracking_type: HabitTrackingType,
    status: HabitLogStatus,
    numeric_value: Option<f64>,
    duration_seconds: Option<i32>,
) -> AppResult<()> {
    if status != HabitLogStatus::Completed {
        if numeric_value.is_some() || duration_seconds.is_some() {
            return Err(AppError::Validation(
                "Skipped or rest logs cannot include numeric or duration values.".into(),
            ));
        }
        return Ok(());
    }

    match tracking_type {
        HabitTrackingType::Boolean => {
            if numeric_value.is_some() || duration_seconds.is_some() {
                return Err(AppError::Validation(
                    "Boolean habit logs cannot include numeric or duration values.".into(),
                ));
            }
        }
        HabitTrackingType::Numeric => {
            let v = numeric_value.ok_or_else(|| {
                AppError::Validation("Numeric habit log requires numeric_value.".into())
            })?;
            if !v.is_finite() || v < 0.0 {
                return Err(AppError::Validation(
                    "numeric_value must be a finite number >= 0.".into(),
                ));
            }
            if duration_seconds.is_some() {
                return Err(AppError::Validation(
                    "Numeric habit log cannot include duration_seconds.".into(),
                ));
            }
        }
        HabitTrackingType::Duration => {
            let d = duration_seconds.ok_or_else(|| {
                AppError::Validation("Duration habit log requires duration_seconds.".into())
            })?;
            if d < 0 {
                return Err(AppError::Validation(
                    "duration_seconds must be >= 0.".into(),
                ));
            }
            if numeric_value.is_some() {
                return Err(AppError::Validation(
                    "Duration habit log cannot include numeric_value.".into(),
                ));
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HabitPeriodState {
    Completed,
    Rest,
    Skipped,
    Incomplete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitPeriodSummary {
    pub period_start: String,
    pub period_end: String,
    pub state: HabitPeriodState,
    pub completed_count: i32,
    pub target_count: i32,
    pub today_numeric_total: Option<f64>,
    pub today_duration_seconds: Option<i32>,
    pub today_qualified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitProgress {
    pub habit_id: String,
    pub logical_today: String,
    pub current_streak: i32,
    pub best_streak: i32,
    pub current_period: HabitPeriodSummary,
    pub recent_periods: Vec<HabitPeriodSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HabitWithProgress {
    pub habit: Habit,
    pub progress: HabitProgress,
}

/// Active habit summary for a specific logical date (used by Today Habit Checklist).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DailyHabitSummary {
    pub habit: Habit,
    pub date: String,
    pub is_scheduled: bool,
    pub is_rest_day: bool,
    pub log_status: Option<HabitLogStatus>,
    pub logs: Vec<HabitLog>,
    pub numeric_total: f64,
    pub duration_total_seconds: i32,
    pub today_qualified: bool,
    pub period_state: HabitPeriodState,
    pub period_completed_count: i32,
    pub period_target_count: i32,
}

fn to_recurrence_weekday(w: Weekday) -> RecurrenceWeekday {
    match w {
        Weekday::Mon => RecurrenceWeekday::Mon,
        Weekday::Tue => RecurrenceWeekday::Tue,
        Weekday::Wed => RecurrenceWeekday::Wed,
        Weekday::Thu => RecurrenceWeekday::Thu,
        Weekday::Fri => RecurrenceWeekday::Fri,
        Weekday::Sat => RecurrenceWeekday::Sat,
        Weekday::Sun => RecurrenceWeekday::Sun,
    }
}

fn week_start_for_date(date: NaiveDate, week_starts_on: WeekStart) -> NaiveDate {
    let start_num = match week_starts_on {
        WeekStart::Monday => 0i64,
        WeekStart::Saturday => 5i64,
        WeekStart::Sunday => 6i64,
    };
    let current_num = i64::from(date.weekday().num_days_from_monday());
    let delta = (current_num - start_num + 7) % 7;
    date - Duration::days(delta)
}

fn month_bounds(date: NaiveDate) -> AppResult<(NaiveDate, NaiveDate)> {
    let first = NaiveDate::from_ymd_opt(date.year(), date.month(), 1)
        .ok_or_else(|| AppError::Validation("Invalid month start date.".into()))?;
    let next_month_first = if date.month() == 12 {
        NaiveDate::from_ymd_opt(date.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(date.year(), date.month() + 1, 1)
    }
    .ok_or_else(|| AppError::Validation("Invalid next month date.".into()))?;
    let last = next_month_first - Duration::days(1);
    Ok((first, last))
}

struct DayEvaluation {
    qualified: bool,
    explicit_rest: bool,
    explicit_skipped: bool,
    numeric_total: f64,
    duration_total: i32,
}

fn evaluate_day_logs(habit: &Habit, logs: &[&HabitLog]) -> DayEvaluation {
    let explicit_rest = logs.iter().any(|l| l.status == HabitLogStatus::Rest);
    let explicit_skipped = logs.iter().any(|l| l.status == HabitLogStatus::Skipped);

    let mut numeric_total = 0.0f64;
    let mut duration_total_i64 = 0i64;
    let mut has_completed = false;

    for log in logs {
        if log.status == HabitLogStatus::Completed {
            has_completed = true;
            if let Some(v) = log.numeric_value {
                numeric_total += v;
            }
            if let Some(d) = log.duration_seconds {
                duration_total_i64 += i64::from(d);
            }
        }
    }

    let qualified = match habit.tracking_type {
        HabitTrackingType::Boolean => has_completed,
        HabitTrackingType::Numeric => {
            if let Some(mt) = habit.min_threshold {
                numeric_total + NUMERIC_EPSILON >= mt
            } else if let Some(tv) = habit.target_value {
                numeric_total + NUMERIC_EPSILON >= tv
            } else {
                numeric_total > 0.0
            }
        }
        HabitTrackingType::Duration => {
            let total_f64 = duration_total_i64 as f64;
            if let Some(mt) = habit.min_threshold {
                total_f64 + NUMERIC_EPSILON >= mt
            } else if let Some(tv) = habit.target_value {
                total_f64 + NUMERIC_EPSILON >= tv
            } else {
                duration_total_i64 > 0
            }
        }
    };

    DayEvaluation {
        qualified,
        explicit_rest,
        explicit_skipped,
        numeric_total,
        duration_total: duration_total_i64.clamp(0, i64::from(i32::MAX)) as i32,
    }
}

fn is_habit_scheduled_on(habit: &Habit, d: NaiveDate, start_date: NaiveDate) -> bool {
    let wd = to_recurrence_weekday(d.weekday());
    match habit.frequency {
        HabitFrequency::Daily | HabitFrequency::Weekly | HabitFrequency::Monthly => {
            habit.weekdays.is_empty() || habit.weekdays.contains(&wd)
        }
        HabitFrequency::Custom => {
            (d - start_date).num_days() % i64::from(habit.interval_value) == 0
        }
    }
}

fn is_habit_rest_day(habit: &Habit, d: NaiveDate) -> bool {
    let wd = to_recurrence_weekday(d.weekday());
    habit.rest_days.contains(&wd)
}

/// Pure, deterministic frequency-aware streak and period-progress evaluator.
pub fn evaluate_habit_progress(
    habit: &Habit,
    logs: &[HabitLog],
    logical_today: NaiveDate,
    week_starts_on: WeekStart,
) -> AppResult<HabitProgress> {
    let start_date = NaiveDate::parse_from_str(&habit.start_date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Invalid habit start_date.".into()))?;
    let end_date_opt = habit
        .end_date
        .as_deref()
        .map(|raw| {
            NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .map_err(|_| AppError::Validation("Invalid habit end_date.".into()))
        })
        .transpose()?;

    let mut logs_by_date: HashMap<NaiveDate, Vec<&HabitLog>> = HashMap::new();
    for log in logs {
        if log.deleted_at.is_some() || log.habit_id != habit.id {
            continue;
        }
        if let Ok(d) = NaiveDate::parse_from_str(&log.log_date, "%Y-%m-%d") {
            logs_by_date.entry(d).or_default().push(log);
        }
    }

    let today_logs = logs_by_date
        .get(&logical_today)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let today_eval = evaluate_day_logs(habit, today_logs);
    let today_numeric_total = if habit.tracking_type == HabitTrackingType::Numeric {
        Some(today_eval.numeric_total)
    } else {
        None
    };
    let today_duration_seconds = if habit.tracking_type == HabitTrackingType::Duration {
        Some(today_eval.duration_total)
    } else {
        None
    };

    let today_str = logical_today.format("%Y-%m-%d").to_string();

    if logical_today < start_date {
        let (p_start, p_end) = match habit.frequency {
            HabitFrequency::Daily | HabitFrequency::Custom => (logical_today, logical_today),
            HabitFrequency::Weekly => {
                let ws = week_start_for_date(logical_today, week_starts_on);
                (ws, ws + Duration::days(6))
            }
            HabitFrequency::Monthly => month_bounds(logical_today)?,
        };
        let current_period = HabitPeriodSummary {
            period_start: p_start.format("%Y-%m-%d").to_string(),
            period_end: p_end.format("%Y-%m-%d").to_string(),
            state: HabitPeriodState::Incomplete,
            completed_count: 0,
            target_count: habit.target_count.unwrap_or(1),
            today_numeric_total,
            today_duration_seconds,
            today_qualified: today_eval.qualified,
        };
        return Ok(HabitProgress {
            habit_id: habit.id.clone(),
            logical_today: today_str,
            current_streak: 0,
            best_streak: 0,
            current_period,
            recent_periods: Vec::new(),
        });
    }

    let eval_end = match end_date_opt {
        Some(e) if e < logical_today => e,
        _ => logical_today,
    };

    let mut running_streak = 0i32;
    let mut best_streak = 0i32;
    let mut periods: Vec<HabitPeriodSummary> = Vec::new();

    match habit.frequency {
        HabitFrequency::Daily | HabitFrequency::Custom => {
            let mut d = start_date;
            while d <= eval_end {
                let day_logs = logs_by_date.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                let eval = evaluate_day_logs(habit, day_logs);
                let is_rest_day = is_habit_rest_day(habit, d);
                let is_scheduled = is_habit_scheduled_on(habit, d, start_date);
                let is_neutral = !is_scheduled || is_rest_day;
                let is_open_today =
                    d == logical_today && end_date_opt.is_none_or(|e| logical_today <= e);

                // Evaluate schedule/rest eligibility before completion/skip logs so
                // completions or skips on neutral dates never affect streaks or counts.
                let (state, completed_count) = if is_neutral {
                    (HabitPeriodState::Rest, 0)
                } else if eval.qualified {
                    running_streak += 1;
                    best_streak = best_streak.max(running_streak);
                    (HabitPeriodState::Completed, 1)
                } else if eval.explicit_rest {
                    (HabitPeriodState::Rest, 0)
                } else if eval.explicit_skipped {
                    running_streak = 0;
                    (HabitPeriodState::Skipped, 0)
                } else if is_open_today {
                    (HabitPeriodState::Incomplete, 0)
                } else {
                    running_streak = 0;
                    (HabitPeriodState::Incomplete, 0)
                };

                if !is_neutral || d == eval_end {
                    let d_str = d.format("%Y-%m-%d").to_string();
                    periods.push(HabitPeriodSummary {
                        period_start: d_str.clone(),
                        period_end: d_str,
                        state,
                        completed_count,
                        target_count: 1,
                        today_numeric_total: if d == logical_today {
                            today_numeric_total
                        } else {
                            None
                        },
                        today_duration_seconds: if d == logical_today {
                            today_duration_seconds
                        } else {
                            None
                        },
                        today_qualified: if d == logical_today {
                            !is_neutral && today_eval.qualified
                        } else {
                            completed_count > 0
                        },
                    });
                }

                d += Duration::days(1);
            }
        }
        HabitFrequency::Weekly => {
            let mut ws = week_start_for_date(start_date, week_starts_on);
            let last_ws = week_start_for_date(eval_end, week_starts_on);
            while ws <= last_ws {
                let we = ws + Duration::days(6);
                let active_start = ws.max(start_date);
                let active_end = we.min(eval_end);

                let mut qualified_days = 0i32;
                let mut explicit_rest_days = 0i32;
                let mut explicit_skipped_days = 0i32;
                let mut elapsed_scheduled_non_rest_days = 0i32;

                let mut d = active_start;
                while d <= active_end {
                    let is_rest_day = is_habit_rest_day(habit, d);
                    let is_scheduled = is_habit_scheduled_on(habit, d, start_date);

                    // Only scheduled non-rest dates can contribute completions, explicit rest,
                    // or streak-breaking skips; neutral dates are ignored by aggregation.
                    if is_scheduled && !is_rest_day {
                        elapsed_scheduled_non_rest_days += 1;
                        let day_logs = logs_by_date.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                        let eval = evaluate_day_logs(habit, day_logs);
                        if eval.qualified {
                            qualified_days += 1;
                        } else if eval.explicit_rest {
                            explicit_rest_days += 1;
                        } else if eval.explicit_skipped {
                            explicit_skipped_days += 1;
                        }
                    }
                    d += Duration::days(1);
                }

                // Derive default target for selected-weekday weekly habits from the full
                // applicable week [max(ws, start_date), min(we, end_date)] rather than
                // active_end so the target remains stable throughout an open week.
                let target = habit.target_count.unwrap_or_else(|| {
                    if !habit.weekdays.is_empty() {
                        let full_week_end = match end_date_opt {
                            Some(e) => we.min(e),
                            None => we,
                        };
                        let mut full_scheduled_non_rest = 0i32;
                        let mut wd_cursor = active_start;
                        while wd_cursor <= full_week_end {
                            if is_habit_scheduled_on(habit, wd_cursor, start_date)
                                && !is_habit_rest_day(habit, wd_cursor)
                            {
                                full_scheduled_non_rest += 1;
                            }
                            wd_cursor += Duration::days(1);
                        }
                        full_scheduled_non_rest.max(1)
                    } else {
                        1
                    }
                });

                let is_open_period = logical_today >= ws
                    && logical_today <= we
                    && end_date_opt.is_none_or(|e| logical_today <= e);

                // A skip on a scheduled non-rest date breaks the streak even if target_count was met.
                let state = if explicit_skipped_days > 0 {
                    running_streak = 0;
                    HabitPeriodState::Skipped
                } else if qualified_days >= target {
                    running_streak += 1;
                    best_streak = best_streak.max(running_streak);
                    HabitPeriodState::Completed
                } else if is_open_period {
                    HabitPeriodState::Incomplete
                } else if explicit_rest_days > 0 || elapsed_scheduled_non_rest_days == 0 {
                    HabitPeriodState::Rest
                } else {
                    running_streak = 0;
                    HabitPeriodState::Incomplete
                };

                let includes_today = logical_today >= ws && logical_today <= we;
                let today_is_neutral = !is_habit_scheduled_on(habit, logical_today, start_date)
                    || is_habit_rest_day(habit, logical_today);
                periods.push(HabitPeriodSummary {
                    period_start: ws.format("%Y-%m-%d").to_string(),
                    period_end: we.format("%Y-%m-%d").to_string(),
                    state,
                    completed_count: qualified_days,
                    target_count: target,
                    today_numeric_total: if includes_today {
                        today_numeric_total
                    } else {
                        None
                    },
                    today_duration_seconds: if includes_today {
                        today_duration_seconds
                    } else {
                        None
                    },
                    today_qualified: !today_is_neutral && today_eval.qualified,
                });

                ws += Duration::days(7);
            }
        }
        HabitFrequency::Monthly => {
            let (mut ms, _) = month_bounds(start_date)?;
            let (last_ms, _) = month_bounds(eval_end)?;
            while ms <= last_ms {
                let (_, me) = month_bounds(ms)?;
                let active_start = ms.max(start_date);
                let active_end = me.min(eval_end);

                let mut qualified_days = 0i32;
                let mut explicit_rest_days = 0i32;
                let mut explicit_skipped_days = 0i32;
                let mut elapsed_scheduled_non_rest_days = 0i32;

                let mut d = active_start;
                while d <= active_end {
                    let is_rest_day = is_habit_rest_day(habit, d);
                    let is_scheduled = is_habit_scheduled_on(habit, d, start_date);

                    // Only scheduled non-rest dates can contribute completions, explicit rest,
                    // or streak-breaking skips; neutral dates are ignored by aggregation.
                    if is_scheduled && !is_rest_day {
                        elapsed_scheduled_non_rest_days += 1;
                        let day_logs = logs_by_date.get(&d).map(Vec::as_slice).unwrap_or(&[]);
                        let eval = evaluate_day_logs(habit, day_logs);
                        if eval.qualified {
                            qualified_days += 1;
                        } else if eval.explicit_rest {
                            explicit_rest_days += 1;
                        } else if eval.explicit_skipped {
                            explicit_skipped_days += 1;
                        }
                    }
                    d += Duration::days(1);
                }

                let target = habit.target_count.unwrap_or(1);
                let is_open_period = logical_today >= ms
                    && logical_today <= me
                    && end_date_opt.is_none_or(|e| logical_today <= e);

                // A skip on a scheduled non-rest date breaks the streak even if target_count was met.
                let state = if explicit_skipped_days > 0 {
                    running_streak = 0;
                    HabitPeriodState::Skipped
                } else if qualified_days >= target {
                    running_streak += 1;
                    best_streak = best_streak.max(running_streak);
                    HabitPeriodState::Completed
                } else if is_open_period {
                    HabitPeriodState::Incomplete
                } else if explicit_rest_days > 0 || elapsed_scheduled_non_rest_days == 0 {
                    HabitPeriodState::Rest
                } else {
                    running_streak = 0;
                    HabitPeriodState::Incomplete
                };

                let includes_today = logical_today >= ms && logical_today <= me;
                let today_is_neutral = !is_habit_scheduled_on(habit, logical_today, start_date)
                    || is_habit_rest_day(habit, logical_today);
                periods.push(HabitPeriodSummary {
                    period_start: ms.format("%Y-%m-%d").to_string(),
                    period_end: me.format("%Y-%m-%d").to_string(),
                    state,
                    completed_count: qualified_days,
                    target_count: target,
                    today_numeric_total: if includes_today {
                        today_numeric_total
                    } else {
                        None
                    },
                    today_duration_seconds: if includes_today {
                        today_duration_seconds
                    } else {
                        None
                    },
                    today_qualified: !today_is_neutral && today_eval.qualified,
                });

                ms = me + Duration::days(1);
            }
        }
    }

    let current_period = periods.last().cloned().unwrap_or(HabitPeriodSummary {
        period_start: today_str.clone(),
        period_end: today_str.clone(),
        state: HabitPeriodState::Incomplete,
        completed_count: 0,
        target_count: habit.target_count.unwrap_or(1),
        today_numeric_total,
        today_duration_seconds,
        today_qualified: today_eval.qualified,
    });

    let recent_periods: Vec<HabitPeriodSummary> = periods.into_iter().rev().take(14).collect();

    Ok(HabitProgress {
        habit_id: habit.id.clone(),
        logical_today: today_str,
        current_streak: running_streak,
        best_streak,
        current_period,
        recent_periods,
    })
}

/// Builds a Today Habit Checklist summary for an active habit on `target_date`.
pub fn build_daily_habit_summary(
    habit: &Habit,
    all_active_logs: &[HabitLog],
    target_date: NaiveDate,
    week_starts_on: WeekStart,
) -> AppResult<DailyHabitSummary> {
    let start_date = NaiveDate::parse_from_str(&habit.start_date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Invalid habit start_date.".into()))?;
    let date_str = target_date.format("%Y-%m-%d").to_string();

    let is_scheduled = is_habit_scheduled_on(habit, target_date, start_date);
    let is_rest_day = is_habit_rest_day(habit, target_date);

    let day_logs: Vec<HabitLog> = all_active_logs
        .iter()
        .filter(|l| l.deleted_at.is_none() && l.habit_id == habit.id && l.log_date == date_str)
        .cloned()
        .collect();
    let day_log_refs: Vec<&HabitLog> = day_logs.iter().collect();
    let day_eval = evaluate_day_logs(habit, &day_log_refs);

    let log_status = if day_eval.explicit_skipped {
        Some(HabitLogStatus::Skipped)
    } else if day_eval.explicit_rest {
        Some(HabitLogStatus::Rest)
    } else if day_logs
        .iter()
        .any(|l| l.status == HabitLogStatus::Completed)
    {
        Some(HabitLogStatus::Completed)
    } else {
        None
    };

    let progress = evaluate_habit_progress(habit, all_active_logs, target_date, week_starts_on)?;

    Ok(DailyHabitSummary {
        habit: habit.clone(),
        date: date_str,
        is_scheduled,
        is_rest_day,
        log_status,
        logs: day_logs,
        numeric_total: day_eval.numeric_total,
        duration_total_seconds: day_eval.duration_total,
        today_qualified: progress.current_period.today_qualified,
        period_state: progress.current_period.state,
        period_completed_count: progress.current_period.completed_count,
        period_target_count: progress.current_period.target_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_habit_creation_targets_and_dates() {
        let bad_threshold = Habit::new(
            "h-1".into(),
            CreateHabitInput {
                name: "Water".into(),
                tracking_type: Some(HabitTrackingType::Numeric),
                frequency: HabitFrequency::Daily,
                target_value: Some(2.0),
                min_threshold: Some(3.0),
                start_date: "2026-12-10".into(),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_threshold, Err(AppError::Validation(_))));

        let bad_bool = Habit::new(
            "h-2".into(),
            CreateHabitInput {
                name: "Stretch".into(),
                tracking_type: Some(HabitTrackingType::Boolean),
                frequency: HabitFrequency::Daily,
                target_value: Some(1.0),
                start_date: "2026-12-10".into(),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_bool, Err(AppError::Validation(_))));
    }

    #[test]
    fn validates_habit_log_payloads_against_tracking_type() {
        let numeric_habit = Habit::new(
            "h-num".into(),
            CreateHabitInput {
                name: "Drink water".into(),
                tracking_type: Some(HabitTrackingType::Numeric),
                frequency: HabitFrequency::Daily,
                target_value: Some(2.5),
                unit: Some("L".into()),
                start_date: "2026-12-10".into(),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap();

        let missing_val = HabitLog::new(
            "hl-1".into(),
            &numeric_habit,
            LogHabitInput {
                habit_id: "h-num".into(),
                log_date: "2026-12-10".into(),
                status: HabitLogStatus::Completed,
                numeric_value: None,
                duration_seconds: None,
                note: None,
            },
            "2026-12-10T08:00:00.000Z".into(),
        );
        assert!(matches!(missing_val, Err(AppError::Validation(_))));

        let skip_with_val = HabitLog::new(
            "hl-2".into(),
            &numeric_habit,
            LogHabitInput {
                habit_id: "h-num".into(),
                log_date: "2026-12-10".into(),
                status: HabitLogStatus::Skipped,
                numeric_value: Some(1.0),
                duration_seconds: None,
                note: None,
            },
            "2026-12-10T08:00:00.000Z".into(),
        );
        assert!(matches!(skip_with_val, Err(AppError::Validation(_))));
    }

    fn make_test_habit(
        tracking_type: HabitTrackingType,
        frequency: HabitFrequency,
        start_date: &str,
    ) -> Habit {
        Habit::new(
            "hab-1".into(),
            CreateHabitInput {
                name: "Test Habit".into(),
                tracking_type: Some(tracking_type),
                frequency,
                start_date: start_date.into(),
                ..Default::default()
            },
            "2026-12-01T00:00:00.000Z".into(),
        )
        .unwrap()
    }

    fn make_completed_log(
        id: &str,
        habit: &Habit,
        log_date: &str,
        num: Option<f64>,
        dur: Option<i32>,
    ) -> HabitLog {
        HabitLog::new(
            id.into(),
            habit,
            LogHabitInput {
                habit_id: habit.id.clone(),
                log_date: log_date.into(),
                status: HabitLogStatus::Completed,
                numeric_value: num,
                duration_seconds: dur,
                note: None,
            },
            "2026-12-01T08:00:00.000Z".into(),
        )
        .unwrap()
    }

    fn make_status_log(
        id: &str,
        habit: &Habit,
        log_date: &str,
        status: HabitLogStatus,
    ) -> HabitLog {
        HabitLog::new(
            id.into(),
            habit,
            LogHabitInput {
                habit_id: habit.id.clone(),
                log_date: log_date.into(),
                status,
                numeric_value: None,
                duration_seconds: None,
                note: None,
            },
            "2026-12-01T08:00:00.000Z".into(),
        )
        .unwrap()
    }

    #[test]
    fn evaluates_daily_streaks_rest_skipped_open_today_and_closed_missed() {
        let mut habit = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Daily,
            "2026-12-01",
        );
        habit.rest_days = vec![RecurrenceWeekday::Thu]; // 2026-12-03 is Thursday

        // Dec 1: completed, Dec 2: explicit rest, Dec 3: configured rest (Thu), Dec 4: completed, Dec 5: open today unlogged
        let logs = vec![
            make_completed_log("l1", &habit, "2026-12-01", None, None),
            make_status_log("l2", &habit, "2026-12-02", HabitLogStatus::Rest),
            make_completed_log("l3", &habit, "2026-12-04", None, None),
        ];
        let p_open = evaluate_habit_progress(
            &habit,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_open.current_streak, 2);
        assert_eq!(p_open.best_streak, 2);
        assert_eq!(p_open.current_period.state, HabitPeriodState::Incomplete);

        // Once Dec 5 closes unlogged (evaluating on Dec 6), streak resets to 0
        let p_closed = evaluate_habit_progress(
            &habit,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_closed.current_streak, 0);
        assert_eq!(p_closed.best_streak, 2);

        // Explicit skipped on Dec 2 breaks streak (so Dec 1 -> 1, Dec 2 skipped -> 0, Dec 4 -> 1)
        let mut logs_skip = logs.clone();
        logs_skip[1] = make_status_log("l2", &habit, "2026-12-02", HabitLogStatus::Skipped);
        let p_skip = evaluate_habit_progress(
            &habit,
            &logs_skip,
            NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_skip.current_streak, 1);
        assert_eq!(p_skip.best_streak, 1);
    }

    #[test]
    fn evaluates_daily_with_selected_weekdays_and_custom_interval() {
        // Daily with Mon/Wed/Fri only
        let mut weekday_habit = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Daily,
            "2026-12-07",
        ); // Mon
        weekday_habit.weekdays = vec![
            RecurrenceWeekday::Mon,
            RecurrenceWeekday::Wed,
            RecurrenceWeekday::Fri,
        ];
        let logs = vec![
            make_completed_log("l1", &weekday_habit, "2026-12-07", None, None), // Mon
            make_completed_log("l2", &weekday_habit, "2026-12-09", None, None), // Wed
        ];
        // Thu Dec 10 is neutral (unscheduled) -> streak remains 2
        let p_wd = evaluate_habit_progress(
            &weekday_habit,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_wd.current_streak, 2);

        // Custom interval every 3 days: Dec 1, Dec 4, Dec 7, Dec 10 (end_date = Dec 10)
        let mut custom = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Custom,
            "2026-12-01",
        );
        custom.interval_value = 3;
        custom.end_date = Some("2026-12-10".into());
        let custom_logs = vec![
            make_completed_log("c1", &custom, "2026-12-01", None, None),
            make_completed_log("c2", &custom, "2026-12-04", None, None),
            make_completed_log("c3", &custom, "2026-12-07", None, None),
        ];
        // On Dec 10 (still open), streak is 3; on Dec 11 (after end_date, Dec 10 closed unlogged), streak is 0
        let p_c_open = evaluate_habit_progress(
            &custom,
            &custom_logs,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_c_open.current_streak, 3);
        let p_c_after = evaluate_habit_progress(
            &custom,
            &custom_logs,
            NaiveDate::from_ymd_opt(2026, 12, 11).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_c_after.current_streak, 0);
        assert_eq!(p_c_after.best_streak, 3);
    }

    #[test]
    fn evaluates_weekly_boundaries_and_monthly_leap_year() {
        // 2x per week starting 2026-12-01 (Tue).
        let mut weekly = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Weekly,
            "2026-12-01",
        );
        weekly.target_count = Some(2);
        // Week 1 (Mon Nov 30..Sun Dec 6): Dec 1, Dec 4 -> 2 completions
        // Week 2 (Mon Dec 7..Sun Dec 13): Dec 8 -> 1 completion (still open on Dec 10)
        let w_logs = vec![
            make_completed_log("w1", &weekly, "2026-12-01", None, None),
            make_completed_log("w2", &weekly, "2026-12-04", None, None),
            make_completed_log("w3", &weekly, "2026-12-08", None, None),
        ];
        let p_mon = evaluate_habit_progress(
            &weekly,
            &w_logs,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_mon.current_streak, 1);
        assert_eq!(p_mon.current_period.period_start, "2026-12-07");
        assert_eq!(p_mon.current_period.completed_count, 1);
        assert_eq!(p_mon.current_period.target_count, 2);

        // With Saturday week start, Dec 5..Dec 11 is the current week (contains Dec 8 only -> 1/2),
        // while Nov 28..Dec 4 contains Dec 1 & Dec 4 -> 2/2!
        let p_sat = evaluate_habit_progress(
            &weekly,
            &w_logs,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Saturday,
        )
        .unwrap();
        assert_eq!(p_sat.current_period.period_start, "2026-12-05");
        assert_eq!(p_sat.current_period.period_end, "2026-12-11");
        assert_eq!(p_sat.current_streak, 1);

        // Monthly leap-year February 2024
        let mut monthly = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Monthly,
            "2024-02-01",
        );
        monthly.target_count = Some(1);
        let m_logs = vec![make_completed_log("m1", &monthly, "2024-02-29", None, None)];
        let p_feb = evaluate_habit_progress(
            &monthly,
            &m_logs,
            NaiveDate::from_ymd_opt(2024, 3, 5).unwrap(),
            WeekStart::Sunday,
        )
        .unwrap();
        assert_eq!(p_feb.current_streak, 1);
        assert_eq!(p_feb.recent_periods[1].period_end, "2024-02-29");
    }

    #[test]
    fn evaluates_numeric_float_tolerance_threshold_precedence_and_historical_recalculation() {
        let mut num = make_test_habit(
            HabitTrackingType::Numeric,
            HabitFrequency::Daily,
            "2026-12-08",
        );
        num.target_value = Some(0.5);
        num.min_threshold = Some(0.3);

        // 0.1 + 0.2 = 0.30000000000000004 in IEEE 754; test exact boundary 0.1 + 0.2 >= 0.3
        let mut logs = vec![
            make_completed_log("n1", &num, "2026-12-08", Some(0.1), None),
            make_completed_log("n2", &num, "2026-12-08", Some(0.2), None),
            make_completed_log("n3", &num, "2026-12-09", Some(0.3), None),
        ];
        let p1 = evaluate_habit_progress(
            &num,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p1.current_streak, 2);

        // Soft-deleting n2 drops Dec 8 total to 0.1 < 0.3 -> streak recalculates to 1
        logs[1].deleted_at = Some("2026-12-09T12:00:00.000Z".into());
        let p2 = evaluate_habit_progress(
            &num,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p2.current_streak, 1);
        assert_eq!(p2.best_streak, 1);
    }

    #[test]
    fn neutral_dates_ignore_completions_and_skips_across_daily_and_custom() {
        // 1. Daily habit with Sunday as configured rest day (2026-12-06 is Sunday)
        let mut daily_rest = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Daily,
            "2026-12-05",
        );
        daily_rest.rest_days = vec![RecurrenceWeekday::Sun];

        // Completion on configured rest day (Dec 6) must not count; streak stays 1 from Dec 5
        let logs_comp_on_rest = vec![
            make_completed_log("r1", &daily_rest, "2026-12-05", None, None),
            make_completed_log("r2", &daily_rest, "2026-12-06", None, None),
        ];
        let p_rest_comp = evaluate_habit_progress(
            &daily_rest,
            &logs_comp_on_rest,
            NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_rest_comp.current_streak, 1);
        assert_eq!(p_rest_comp.current_period.state, HabitPeriodState::Rest);
        assert_eq!(p_rest_comp.current_period.completed_count, 0);
        assert!(!p_rest_comp.current_period.today_qualified);

        // Skip on configured rest day (Dec 6) must not break the streak from Dec 5
        let logs_skip_on_rest = vec![
            make_completed_log("r3", &daily_rest, "2026-12-05", None, None),
            make_status_log("r4", &daily_rest, "2026-12-06", HabitLogStatus::Skipped),
            make_completed_log("r5", &daily_rest, "2026-12-07", None, None),
        ];
        let p_rest_skip = evaluate_habit_progress(
            &daily_rest,
            &logs_skip_on_rest,
            NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_rest_skip.current_streak, 2);

        // 2. Daily habit with selected weekdays Mon/Wed/Fri (2026-12-07 Mon, Dec 8 Tue, Dec 9 Wed)
        let mut daily_wd = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Daily,
            "2026-12-07",
        );
        daily_wd.weekdays = vec![
            RecurrenceWeekday::Mon,
            RecurrenceWeekday::Wed,
            RecurrenceWeekday::Fri,
        ];
        // Completion on unselected Tuesday (Dec 8) does not count
        let logs_wd_comp = vec![
            make_completed_log("w1", &daily_wd, "2026-12-07", None, None),
            make_completed_log("w2", &daily_wd, "2026-12-08", None, None),
        ];
        let p_wd_comp = evaluate_habit_progress(
            &daily_wd,
            &logs_wd_comp,
            NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_wd_comp.current_streak, 1);
        assert_eq!(p_wd_comp.current_period.state, HabitPeriodState::Rest);
        assert_eq!(p_wd_comp.current_period.completed_count, 0);

        // Skip on unselected Tuesday (Dec 8) does not break streak
        let logs_wd_skip = vec![
            make_completed_log("w3", &daily_wd, "2026-12-07", None, None),
            make_status_log("w4", &daily_wd, "2026-12-08", HabitLogStatus::Skipped),
            make_completed_log("w5", &daily_wd, "2026-12-09", None, None),
        ];
        let p_wd_skip = evaluate_habit_progress(
            &daily_wd,
            &logs_wd_skip,
            NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_wd_skip.current_streak, 2);

        // 3. Custom interval every 3 days starting Dec 7 (scheduled: Dec 7, Dec 10; non-scheduled: Dec 8, Dec 9)
        let mut custom = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Custom,
            "2026-12-07",
        );
        custom.interval_value = 3;
        let logs_custom = vec![
            make_completed_log("c1", &custom, "2026-12-07", None, None),
            make_completed_log("c2", &custom, "2026-12-08", None, None),
            make_status_log("c3", &custom, "2026-12-09", HabitLogStatus::Skipped),
            make_completed_log("c4", &custom, "2026-12-10", None, None),
        ];
        let p_custom_mid = evaluate_habit_progress(
            &custom,
            &logs_custom,
            NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        // Dec 8 completion does not count
        assert_eq!(p_custom_mid.current_streak, 1);
        assert_eq!(p_custom_mid.current_period.completed_count, 0);
        assert_eq!(p_custom_mid.current_period.state, HabitPeriodState::Rest);

        let p_custom_end = evaluate_habit_progress(
            &custom,
            &logs_custom,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        // Dec 9 skip did not break streak; Dec 7 + Dec 10 = 2
        assert_eq!(p_custom_end.current_streak, 2);
    }

    #[test]
    fn weekly_and_monthly_aggregation_respects_neutral_dates_skips_and_stable_targets() {
        // 1. Weekly habit: Mon/Wed/Fri selected, Sun rest day, no explicit target_count
        let mut weekly = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Weekly,
            "2026-12-07",
        );
        weekly.weekdays = vec![
            RecurrenceWeekday::Mon,
            RecurrenceWeekday::Wed,
            RecurrenceWeekday::Fri,
        ];
        weekly.rest_days = vec![RecurrenceWeekday::Sun];

        // On Monday (Dec 7) with Monday completed: target must already be 3 (Mon, Wed, Fri),
        // so it must NOT appear completed on Monday and then flip to incomplete on Wednesday.
        let logs_mon = vec![
            make_completed_log("wm1", &weekly, "2026-12-07", None, None),
            // Completion on unselected Tuesday & configured rest Sunday must NOT count
            make_completed_log("wm2", &weekly, "2026-12-08", None, None),
            make_completed_log("wm3", &weekly, "2026-12-13", None, None),
        ];
        let p_on_mon = evaluate_habit_progress(
            &weekly,
            &logs_mon,
            NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_on_mon.current_period.target_count, 3);
        assert_eq!(p_on_mon.current_period.completed_count, 1);
        assert_eq!(p_on_mon.current_period.state, HabitPeriodState::Incomplete);
        assert_eq!(p_on_mon.current_streak, 0);

        // On Wednesday (Dec 9), target remains 3 and Tuesday completion was ignored
        let p_on_wed = evaluate_habit_progress(
            &weekly,
            &logs_mon,
            NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_on_wed.current_period.target_count, 3);
        assert_eq!(p_on_wed.current_period.completed_count, 1);
        assert_eq!(p_on_wed.current_period.state, HabitPeriodState::Incomplete);

        // After week closes (Dec 14): 1/3 with no skip -> closed incomplete
        let p_closed_inc = evaluate_habit_progress(
            &weekly,
            &logs_mon,
            NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(
            p_closed_inc.recent_periods[1].state,
            HabitPeriodState::Incomplete
        );
        assert_eq!(p_closed_inc.recent_periods[1].completed_count, 1);
        assert_eq!(p_closed_inc.current_streak, 0);

        // 2. Scheduled skip breaks weekly streak even when target_count is met
        let mut weekly_target2 = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Weekly,
            "2026-12-07",
        );
        weekly_target2.target_count = Some(2);
        let logs_w_skip = vec![
            make_completed_log("ws1", &weekly_target2, "2026-12-07", None, None),
            make_completed_log("ws2", &weekly_target2, "2026-12-08", None, None),
            make_status_log(
                "ws3",
                &weekly_target2,
                "2026-12-09",
                HabitLogStatus::Skipped,
            ),
        ];
        let p_w_skip = evaluate_habit_progress(
            &weekly_target2,
            &logs_w_skip,
            NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_w_skip.recent_periods[1].completed_count, 2);
        assert_eq!(p_w_skip.recent_periods[1].state, HabitPeriodState::Skipped);
        assert_eq!(p_w_skip.current_streak, 0);

        // 3. Monthly: completion on rest/unscheduled date does not satisfy target; scheduled skip breaks even if target met
        let mut monthly = make_test_habit(
            HabitTrackingType::Boolean,
            HabitFrequency::Monthly,
            "2026-11-01",
        );
        monthly.weekdays = vec![RecurrenceWeekday::Mon, RecurrenceWeekday::Wed];
        monthly.rest_days = vec![RecurrenceWeekday::Sun];
        monthly.target_count = Some(1);

        // Nov 2026: only completed on Sunday Nov 1 (rest) and Tuesday Nov 3 (unselected) -> 0/1 closed incomplete
        // Dec 2026: open incomplete with 0/1
        let logs_m_neutral = vec![
            make_completed_log("mn1", &monthly, "2026-11-01", None, None),
            make_completed_log("mn2", &monthly, "2026-11-03", None, None),
        ];
        let p_m_neutral = evaluate_habit_progress(
            &monthly,
            &logs_m_neutral,
            NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_m_neutral.recent_periods[1].completed_count, 0);
        assert_eq!(
            p_m_neutral.recent_periods[1].state,
            HabitPeriodState::Incomplete
        );
        assert_eq!(
            p_m_neutral.current_period.state,
            HabitPeriodState::Incomplete
        );
        assert_eq!(p_m_neutral.current_streak, 0);

        // Scheduled skip in Nov (Nov 4 is Wednesday) breaks monthly streak even though Nov 2 (Monday) met target 1
        let logs_m_skip = vec![
            make_completed_log("ms1", &monthly, "2026-11-02", None, None),
            make_status_log("ms2", &monthly, "2026-11-04", HabitLogStatus::Skipped),
        ];
        let p_m_skip = evaluate_habit_progress(
            &monthly,
            &logs_m_skip,
            NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p_m_skip.recent_periods[1].completed_count, 1);
        assert_eq!(p_m_skip.recent_periods[1].state, HabitPeriodState::Skipped);
        assert_eq!(p_m_skip.current_streak, 0);
    }

    #[test]
    fn numeric_no_threshold_fallback_accepts_positive_values_at_or_below_epsilon() {
        let num = make_test_habit(
            HabitTrackingType::Numeric,
            HabitFrequency::Daily,
            "2026-12-10",
        );
        let logs = vec![make_completed_log(
            "tiny",
            &num,
            "2026-12-10",
            Some(1e-10),
            None,
        )];
        let p = evaluate_habit_progress(
            &num,
            &logs,
            NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            WeekStart::Monday,
        )
        .unwrap();
        assert_eq!(p.current_streak, 1);
        assert_eq!(p.current_period.state, HabitPeriodState::Completed);
        assert!(p.current_period.today_qualified);
    }
}

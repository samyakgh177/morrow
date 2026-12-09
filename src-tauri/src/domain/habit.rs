use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::calendar::validate_local_date;
use crate::domain::error::{AppError, AppResult};
use crate::domain::recurrence::RecurrenceWeekday;
use crate::domain::settings::validate_hh_mm;
use crate::domain::task::deserialize_patch_field;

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

fn validate_date_bounds(start_raw: &str, end_raw: Option<&str>) -> AppResult<(String, Option<String>)> {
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

    pub fn apply_update(
        mut self,
        input: UpdateHabitInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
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
}

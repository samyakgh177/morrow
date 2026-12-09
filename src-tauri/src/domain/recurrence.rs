use std::collections::BTreeSet;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{MissedPolicy, Priority};
use crate::domain::task::{
    TaskExecution, TaskStatus, deserialize_patch_field, normalize_optional_text,
    validate_optional_date, validate_optional_estimate, validate_optional_time,
    validate_planned_time_range, validate_title,
};

pub const MAX_CATCHUP_BATCH_SIZE: usize = 60;
pub const MAX_MISSED_BATCH_SIZE: usize = 100;
pub const DEFAULT_RECURRENCE_HORIZON_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecurringTaskStatus {
    Active,
    Paused,
    Ended,
}

impl RecurringTaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Ended => "ended",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "ended" => Ok(Self::Ended),
            _ => Err(AppError::Validation(format!(
                "Invalid recurring task status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFrequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
    Interval,
}

impl RecurrenceFrequency {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
            Self::Interval => "interval",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "daily" => Ok(Self::Daily),
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            "yearly" => Ok(Self::Yearly),
            "interval" => Ok(Self::Interval),
            _ => Err(AppError::Validation(format!(
                "Invalid recurrence frequency: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceEditScope {
    ThisOccurrenceOnly,
    ThisAndFuture,
    EntireSeriesFutureOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceWeekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl RecurrenceWeekday {
    pub fn to_chrono(self) -> Weekday {
        match self {
            Self::Mon => Weekday::Mon,
            Self::Tue => Weekday::Tue,
            Self::Wed => Weekday::Wed,
            Self::Thu => Weekday::Thu,
            Self::Fri => Weekday::Fri,
            Self::Sat => Weekday::Sat,
            Self::Sun => Weekday::Sun,
        }
    }

    pub fn from_chrono(w: Weekday) -> Self {
        match w {
            Weekday::Mon => Self::Mon,
            Weekday::Tue => Self::Tue,
            Weekday::Wed => Self::Wed,
            Weekday::Thu => Self::Thu,
            Weekday::Fri => Self::Fri,
            Weekday::Sat => Self::Sat,
            Weekday::Sun => Self::Sun,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecurringTask {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: Priority,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub status: RecurringTaskStatus,
    pub missed_policy: MissedPolicy,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceRule {
    pub id: String,
    pub recurring_task_id: String,
    pub frequency: RecurrenceFrequency,
    pub interval_value: i32,
    pub weekdays: Vec<RecurrenceWeekday>,
    pub month_day: Option<i32>,
    pub month_last_day: bool,
    pub timezone: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub max_occurrences: Option<i32>,
    pub catchup_cursor_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecurringSeriesView {
    pub definition: RecurringTask,
    pub rule: RecurrenceRule,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateRecurringTaskInput {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub missed_policy: Option<MissedPolicy>,
    pub frequency: RecurrenceFrequency,
    pub interval_value: Option<i32>,
    pub weekdays: Option<Vec<RecurrenceWeekday>>,
    pub month_day: Option<i32>,
    pub month_last_day: Option<bool>,
    pub timezone: Option<String>,
    pub start_date: String,
    pub end_date: Option<String>,
    pub max_occurrences: Option<i32>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRecurringSeriesInput {
    pub recurring_task_id: String,
    pub scope: RecurrenceEditScope,
    pub anchor_date: Option<String>,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub priority: Option<Priority>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_start: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_end: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub estimated_minutes: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub notes: Option<Option<String>>,
    pub missed_policy: Option<MissedPolicy>,
    pub frequency: Option<RecurrenceFrequency>,
    pub interval_value: Option<i32>,
    pub weekdays: Option<Vec<RecurrenceWeekday>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub month_day: Option<Option<i32>>,
    pub month_last_day: Option<bool>,
    pub timezone: Option<String>,
    pub start_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub end_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub max_occurrences: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub goal_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRecurringOccurrenceInput {
    pub occurrence_id: String,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub priority: Option<Priority>,
    pub scheduled_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_start: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_end: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<i32>)]
    pub estimated_minutes: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub notes: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceEvaluationResult {
    pub generated_count: i32,
    pub auto_missed_count: i32,
    pub auto_skipped_count: i32,
    pub catchup_remaining: bool,
    pub pending_missed_prompts: Vec<TaskExecution>,
    pub stopped_active_timer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceStatusOutcome {
    pub occurrence: TaskExecution,
    pub stopped_active_timer: bool,
}

pub fn parse_date(raw: &str, field: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("Invalid {field} '{raw}'. Expected YYYY-MM-DD.")))
}

pub fn validate_timezone(raw: &str) -> AppResult<Tz> {
    raw.trim()
        .parse::<Tz>()
        .map_err(|_| AppError::Validation(format!("Invalid IANA timezone: '{raw}'.")))
}

pub fn normalize_weekdays(list: Vec<RecurrenceWeekday>) -> Vec<RecurrenceWeekday> {
    let set: BTreeSet<RecurrenceWeekday> = list.into_iter().collect();
    set.into_iter().collect()
}

pub struct RuleFieldsRef<'a> {
    pub frequency: RecurrenceFrequency,
    pub interval_value: i32,
    pub weekdays: &'a [RecurrenceWeekday],
    pub month_day: Option<i32>,
    pub month_last_day: bool,
    pub timezone: &'a str,
    pub start_date: &'a str,
    pub end_date: Option<&'a str>,
    pub max_occurrences: Option<i32>,
}

pub struct ValidatedCreateRecurring {
    pub title: String,
    pub description: Option<String>,
    pub priority: Priority,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub missed_policy: MissedPolicy,
    pub frequency: RecurrenceFrequency,
    pub interval_value: i32,
    pub weekdays: Vec<RecurrenceWeekday>,
    pub month_day: Option<i32>,
    pub month_last_day: bool,
    pub timezone: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub max_occurrences: Option<i32>,
}

pub fn validate_rule_fields(
    fields: &RuleFieldsRef<'_>,
) -> AppResult<(NaiveDate, Option<NaiveDate>, Tz)> {
    if fields.interval_value < 1 {
        return Err(AppError::Validation(
            "Recurrence interval must be at least 1.".into(),
        ));
    }
    if let Some(day) = fields.month_day
        && !(1..=31).contains(&day)
    {
        return Err(AppError::Validation(
            "Month day must be between 1 and 31.".into(),
        ));
    }
    if fields.month_day.is_some() && fields.month_last_day {
        return Err(AppError::Validation(
            "month_day and month_last_day cannot both be set.".into(),
        ));
    }
    if let Some(max) = fields.max_occurrences
        && max < 1
    {
        return Err(AppError::Validation(
            "max_occurrences must be at least 1.".into(),
        ));
    }

    let _ = (fields.frequency, fields.weekdays);
    let tz = validate_timezone(fields.timezone)?;
    let start = parse_date(fields.start_date, "start_date")?;
    let end = fields
        .end_date
        .map(|raw| parse_date(raw, "end_date"))
        .transpose()?;

    if let Some(end_d) = end
        && end_d < start
    {
        return Err(AppError::Validation(
            "end_date cannot be earlier than start_date.".into(),
        ));
    }

    Ok((start, end, tz))
}

pub fn validate_create_recurring_input(
    input: CreateRecurringTaskInput,
    default_priority: Priority,
    default_missed_policy: MissedPolicy,
    default_timezone: &str,
) -> AppResult<ValidatedCreateRecurring> {
    let title = validate_title(&input.title)?;
    let description = normalize_optional_text(input.description);
    let priority = input.priority.unwrap_or(default_priority);
    let planned_start = validate_optional_time(input.planned_start.as_deref())?;
    let planned_end = validate_optional_time(input.planned_end.as_deref())?;
    validate_planned_time_range(planned_start.as_deref(), planned_end.as_deref())?;
    validate_optional_estimate(input.estimated_minutes)?;
    let notes = normalize_optional_text(input.notes);
    let missed_policy = input.missed_policy.unwrap_or(default_missed_policy);

    let interval_value = input.interval_value.unwrap_or(1);
    let weekdays = normalize_weekdays(input.weekdays.unwrap_or_default());
    let month_last_day = input.month_last_day.unwrap_or(false);
    let timezone = input
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_timezone)
        .to_string();

    let (start_d, end_d, _) = validate_rule_fields(&RuleFieldsRef {
        frequency: input.frequency,
        interval_value,
        weekdays: &weekdays,
        month_day: input.month_day,
        month_last_day,
        timezone: &timezone,
        start_date: &input.start_date,
        end_date: input.end_date.as_deref(),
        max_occurrences: input.max_occurrences,
    })?;

    let start_str = start_d.format("%Y-%m-%d").to_string();
    let end_str = end_d.map(|d| d.format("%Y-%m-%d").to_string());
    let _ = validate_optional_date(Some(&start_str))?;

    Ok(ValidatedCreateRecurring {
        title,
        description,
        priority,
        planned_start,
        planned_end,
        estimated_minutes: input.estimated_minutes,
        notes,
        missed_policy,
        frequency: input.frequency,
        interval_value,
        weekdays,
        month_day: input.month_day,
        month_last_day,
        timezone,
        start_date: start_str,
        end_date: end_str,
        max_occurrences: input.max_occurrences,
    })
}

/// Validates recurring occurrence status transitions, including `missed -> done | skipped` recovery.
pub fn validate_recurring_status_transition(
    current: TaskStatus,
    next: TaskStatus,
) -> AppResult<()> {
    if current == next {
        return Err(AppError::InvalidTransition(format!(
            "Occurrence is already '{}'.",
            current.as_str()
        )));
    }
    let allowed = matches!(
        (current, next),
        (
            TaskStatus::Todo | TaskStatus::InProgress,
            TaskStatus::Done | TaskStatus::Cancelled | TaskStatus::Missed | TaskStatus::Skipped
        ) | (TaskStatus::Todo, TaskStatus::InProgress)
            | (TaskStatus::InProgress, TaskStatus::Todo)
            | (TaskStatus::Missed, TaskStatus::Done | TaskStatus::Skipped)
            | (
                TaskStatus::Done | TaskStatus::Cancelled | TaskStatus::Skipped,
                TaskStatus::Todo
            )
    );
    if !allowed {
        return Err(AppError::InvalidTransition(format!(
            "Cannot transition recurring occurrence from '{}' to '{}'.",
            current.as_str(),
            next.as_str()
        )));
    }
    Ok(())
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    (next_month - Duration::days(1)).day()
}

fn week_monday(date: NaiveDate) -> NaiveDate {
    let offset = i64::from(date.weekday().num_days_from_monday());
    date - Duration::days(offset)
}

fn resolve_weekdays(rule: &RecurrenceRule, start_date: NaiveDate) -> Vec<Weekday> {
    if !rule.weekdays.is_empty() {
        return rule.weekdays.iter().map(|w| w.to_chrono()).collect();
    }
    if rule.frequency == RecurrenceFrequency::Weekly {
        vec![start_date.weekday()]
    } else {
        Vec::new()
    }
}

/// Expands deterministic occurrence `(date, 1-based ordinal)` pairs within `[scan_start, scan_end]`
/// (inclusive), jumping directly to `scan_start` without scanning `[start_date, scan_start - 1]`
/// and stopping once `limit` pairs are collected or `max_occurrences` is reached.
pub fn expand_rule_range(
    rule: &RecurrenceRule,
    scan_start: NaiveDate,
    scan_end: NaiveDate,
    limit: Option<usize>,
) -> AppResult<Vec<(NaiveDate, i32)>> {
    let (start_date, end_date, _) = validate_rule_fields(&RuleFieldsRef {
        frequency: rule.frequency,
        interval_value: rule.interval_value,
        weekdays: &rule.weekdays,
        month_day: rule.month_day,
        month_last_day: rule.month_last_day,
        timezone: &rule.timezone,
        start_date: &rule.start_date,
        end_date: rule.end_date.as_deref(),
        max_occurrences: rule.max_occurrences,
    })?;

    let effective_start = scan_start.max(start_date);
    let effective_end = match end_date {
        Some(ed) => scan_end.min(ed),
        None => scan_end,
    };

    if effective_start > effective_end || limit == Some(0) {
        return Ok(Vec::new());
    }

    let max_occ = rule.max_occurrences;
    let interval = i64::from(rule.interval_value);
    let mut out = Vec::new();

    match rule.frequency {
        RecurrenceFrequency::Interval => {
            let days_from_start = (effective_start - start_date).num_days();
            let first_step = (days_from_start + interval - 1) / interval;
            let mut k = first_step;
            loop {
                let date = start_date + Duration::days(k * interval);
                if date > effective_end {
                    break;
                }
                let ordinal = i32::try_from(k + 1).unwrap_or(i32::MAX);
                if let Some(max) = max_occ
                    && ordinal > max
                {
                    break;
                }
                out.push((date, ordinal));
                if limit.is_some_and(|l| out.len() >= l) {
                    break;
                }
                k += 1;
            }
        }
        RecurrenceFrequency::Daily => {
            let weekdays = resolve_weekdays(rule, start_date);
            if weekdays.is_empty() {
                let days_from_start = (effective_start - start_date).num_days();
                let mut k = (days_from_start + interval - 1) / interval;
                loop {
                    let date = start_date + Duration::days(k * interval);
                    if date > effective_end {
                        break;
                    }
                    let ordinal = i32::try_from(k + 1).unwrap_or(i32::MAX);
                    if let Some(max) = max_occ
                        && ordinal > max
                    {
                        break;
                    }
                    out.push((date, ordinal));
                    if limit.is_some_and(|l| out.len() >= l) {
                        break;
                    }
                    k += 1;
                }
            } else {
                // Daily with weekday filter: compute ordinal in O(1) per week.
                let start_monday = week_monday(start_date);
                let first_week_days_matching_before_start =
                    (0..start_date.weekday().num_days_from_monday())
                        .filter(|&d| {
                            let wd = (start_monday + Duration::days(i64::from(d))).weekday();
                            weekdays.contains(&wd)
                        })
                        .count() as i64;
                let per_week = weekdays.len() as i64;

                let mut cur = effective_start;
                while cur <= effective_end {
                    if weekdays.contains(&cur.weekday()) {
                        let cur_monday = week_monday(cur);
                        let weeks_since = (cur_monday - start_monday).num_days() / 7;
                        let in_cur_week_before = (0..cur.weekday().num_days_from_monday())
                            .filter(|&d| {
                                let wd = (cur_monday + Duration::days(i64::from(d))).weekday();
                                weekdays.contains(&wd)
                            })
                            .count() as i64;
                        let ord64 = weeks_since * per_week + in_cur_week_before
                            - first_week_days_matching_before_start
                            + 1;
                        let ordinal = i32::try_from(ord64).unwrap_or(i32::MAX);
                        if let Some(max) = max_occ
                            && ordinal > max
                        {
                            break;
                        }
                        out.push((cur, ordinal));
                        if limit.is_some_and(|l| out.len() >= l) {
                            break;
                        }
                    }
                    cur += Duration::days(1);
                }
            }
        }
        RecurrenceFrequency::Weekly => {
            let weekdays = resolve_weekdays(rule, start_date);
            let start_monday = week_monday(start_date);
            let first_week_before_start = (0..start_date.weekday().num_days_from_monday())
                .filter(|&d| {
                    let wd = (start_monday + Duration::days(i64::from(d))).weekday();
                    weekdays.contains(&wd)
                })
                .count() as i64;
            let per_cycle = weekdays.len() as i64;

            let eff_monday = week_monday(effective_start);
            let weeks_diff = (eff_monday - start_monday).num_days() / 7;
            let mut cycle = (weeks_diff + interval - 1) / interval;
            // If eff_monday itself is on a valid cycle week, start at weeks_diff / interval.
            if weeks_diff % interval == 0 {
                cycle = weeks_diff / interval;
            }

            'outer: loop {
                let cycle_monday = start_monday + Duration::days(cycle * interval * 7);
                if cycle_monday > effective_end {
                    break;
                }
                for d_idx in 0..7i64 {
                    let candidate = cycle_monday + Duration::days(d_idx);
                    if candidate < effective_start {
                        continue;
                    }
                    if candidate > effective_end {
                        break 'outer;
                    }
                    if !weekdays.contains(&candidate.weekday()) {
                        continue;
                    }
                    let in_week_before = (0..candidate.weekday().num_days_from_monday())
                        .filter(|&d| {
                            let wd = (cycle_monday + Duration::days(i64::from(d))).weekday();
                            weekdays.contains(&wd)
                        })
                        .count() as i64;
                    let ord64 = cycle * per_cycle + in_week_before - first_week_before_start + 1;
                    let ordinal = i32::try_from(ord64).unwrap_or(i32::MAX);
                    if let Some(max) = max_occ
                        && ordinal > max
                    {
                        break 'outer;
                    }
                    out.push((candidate, ordinal));
                    if limit.is_some_and(|l| out.len() >= l) {
                        break 'outer;
                    }
                }
                cycle += 1;
            }
        }
        RecurrenceFrequency::Monthly => {
            let target_day = rule.month_day.unwrap_or(start_date.day() as i32) as u32;
            let start_total_months = start_date.year() * 12 + (start_date.month() as i32 - 1);

            let month_date_for_cycle = |k: i64| -> NaiveDate {
                let total_months = start_total_months + i32::try_from(k * interval).unwrap_or(0);
                let year = total_months.div_euclid(12);
                let month = (total_months.rem_euclid(12) + 1) as u32;
                let max_day = days_in_month(year, month);
                let day = if rule.month_last_day {
                    max_day
                } else {
                    target_day.min(max_day)
                };
                NaiveDate::from_ymd_opt(year, month, day).unwrap()
            };

            // Determine whether k=0 is >= start_date (if not, ordinal 1 starts at k=1).
            let k0_skipped = month_date_for_cycle(0) < start_date;
            let eff_total_months =
                effective_start.year() * 12 + (effective_start.month() as i32 - 1);
            let months_diff = i64::from((eff_total_months - start_total_months).max(0));
            let mut k = (months_diff / interval).max(0);
            if k0_skipped && k == 0 {
                k = 1;
            }

            loop {
                let candidate = month_date_for_cycle(k);
                if candidate > effective_end {
                    break;
                }
                if candidate >= effective_start {
                    let ord64 = if k0_skipped { k } else { k + 1 };
                    let ordinal = i32::try_from(ord64).unwrap_or(i32::MAX);
                    if let Some(max) = max_occ
                        && ordinal > max
                    {
                        break;
                    }
                    out.push((candidate, ordinal));
                    if limit.is_some_and(|l| out.len() >= l) {
                        break;
                    }
                }
                k += 1;
            }
        }
        RecurrenceFrequency::Yearly => {
            let years_diff = i64::from((effective_start.year() - start_date.year()).max(0));
            let mut k = years_diff / interval;
            loop {
                let year = start_date.year() + i32::try_from(k * interval).unwrap_or(0);
                let max_day = days_in_month(year, start_date.month());
                let day = start_date.day().min(max_day);
                let candidate = NaiveDate::from_ymd_opt(year, start_date.month(), day).unwrap();
                if candidate > effective_end {
                    break;
                }
                if candidate >= effective_start {
                    let ordinal = i32::try_from(k + 1).unwrap_or(i32::MAX);
                    if let Some(max) = max_occ
                        && ordinal > max
                    {
                        break;
                    }
                    out.push((candidate, ordinal));
                    if limit.is_some_and(|l| out.len() >= l) {
                        break;
                    }
                }
                k += 1;
            }
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule(freq: RecurrenceFrequency, start_date: &str) -> RecurrenceRule {
        RecurrenceRule {
            id: "rule-1".into(),
            recurring_task_id: "rt-1".into(),
            frequency: freq,
            interval_value: 1,
            weekdays: Vec::new(),
            month_day: None,
            month_last_day: false,
            timezone: "America/New_York".into(),
            start_date: start_date.into(),
            end_date: None,
            max_occurrences: None,
            catchup_cursor_date: None,
            created_at: "2026-01-01T00:00:00.000Z".into(),
            updated_at: "2026-01-01T00:00:00.000Z".into(),
            version: 1,
        }
    }

    #[test]
    fn monthly_clamping_and_last_day_work_across_leap_and_non_leap_years() {
        let mut rule_31 = sample_rule(RecurrenceFrequency::Monthly, "2024-01-31");
        rule_31.month_day = Some(31);
        let res_31 = expand_rule_range(
            &rule_31,
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 5, 31).unwrap(),
            None,
        )
        .unwrap();
        let dates_31: Vec<(String, i32)> = res_31
            .into_iter()
            .map(|(d, o)| (d.format("%Y-%m-%d").to_string(), o))
            .collect();
        assert_eq!(
            dates_31,
            vec![
                ("2024-01-31".into(), 1),
                ("2024-02-29".into(), 2), // leap year
                ("2024-03-31".into(), 3),
                ("2024-04-30".into(), 4),
                ("2024-05-31".into(), 5),
            ]
        );

        let mut rule_last = sample_rule(RecurrenceFrequency::Monthly, "2025-01-15");
        rule_last.month_last_day = true;
        let res_last = expand_rule_range(
            &rule_last,
            NaiveDate::from_ymd_opt(2025, 1, 15).unwrap(),
            NaiveDate::from_ymd_opt(2025, 4, 30).unwrap(),
            None,
        )
        .unwrap();
        let dates_last: Vec<(String, i32)> = res_last
            .into_iter()
            .map(|(d, o)| (d.format("%Y-%m-%d").to_string(), o))
            .collect();
        assert_eq!(
            dates_last,
            vec![
                ("2025-01-31".into(), 1),
                ("2025-02-28".into(), 2),
                ("2025-03-31".into(), 3),
                ("2025-04-30".into(), 4),
            ]
        );
    }

    #[test]
    fn yearly_leap_day_clamps_to_feb_28_in_non_leap_years() {
        let mut rule = sample_rule(RecurrenceFrequency::Yearly, "2024-02-29");
        rule.max_occurrences = Some(5);
        let res = expand_rule_range(
            &rule,
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2030, 12, 31).unwrap(),
            None,
        )
        .unwrap();
        let dates: Vec<(String, i32)> = res
            .into_iter()
            .map(|(d, o)| (d.format("%Y-%m-%d").to_string(), o))
            .collect();
        assert_eq!(
            dates,
            vec![
                ("2024-02-29".into(), 1),
                ("2025-02-28".into(), 2),
                ("2026-02-28".into(), 3),
                ("2027-02-28".into(), 4),
                ("2028-02-29".into(), 5),
            ]
        );
    }

    #[test]
    fn weekly_and_interval_ordinals_are_deterministic_when_jumping_mid_series() {
        let mut weekly = sample_rule(RecurrenceFrequency::Weekly, "2026-12-09"); // Wed
        weekly.interval_value = 2;
        weekly.weekdays = vec![RecurrenceWeekday::Mon, RecurrenceWeekday::Fri];

        let full = expand_rule_range(
            &weekly,
            NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 10).unwrap(),
            None,
        )
        .unwrap();
        // Jumping directly to 2026-12-21 must yield the exact same ordinals!
        let jumped = expand_rule_range(
            &weekly,
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 10).unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(jumped, full[1..].to_vec());

        let mut interval_rule = sample_rule(RecurrenceFrequency::Interval, "2026-01-01");
        interval_rule.interval_value = 3;
        interval_rule.max_occurrences = Some(5);
        let jumped_int = expand_rule_range(
            &interval_rule,
            NaiveDate::from_ymd_opt(2026, 1, 6).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(
            jumped_int,
            vec![
                (NaiveDate::from_ymd_opt(2026, 1, 7).unwrap(), 3),
                (NaiveDate::from_ymd_opt(2026, 1, 10).unwrap(), 4),
                (NaiveDate::from_ymd_opt(2026, 1, 13).unwrap(), 5),
            ]
        );
    }
}

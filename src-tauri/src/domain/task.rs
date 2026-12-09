use chrono::NaiveDate;
use serde::{Deserialize, Deserializer, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{Priority, RolloverPolicy, validate_hh_mm};

/// Deserializes an omitted JSON key as `None`, `null` as `Some(None)`, and a value as `Some(Some(v))`.
pub fn deserialize_patch_field<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskSource {
    Manual,
    Plan,
    Recurring,
}

impl TaskSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Plan => "plan",
            Self::Recurring => "recurring",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "manual" => Ok(Self::Manual),
            "plan" => Ok(Self::Plan),
            "recurring" => Ok(Self::Recurring),
            _ => Err(AppError::Validation(format!(
                "Invalid task source: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
    Cancelled,
    Missed,
    Skipped,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
            Self::Missed => "missed",
            Self::Skipped => "skipped",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "todo" => Ok(Self::Todo),
            "in_progress" => Ok(Self::InProgress),
            "done" => Ok(Self::Done),
            "cancelled" => Ok(Self::Cancelled),
            "missed" => Ok(Self::Missed),
            "skipped" => Ok(Self::Skipped),
            _ => Err(AppError::Validation(format!(
                "Invalid task status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskEventType {
    Created,
    Updated,
    StatusChanged,
    Rescheduled,
    CarriedOver,
    CarryDismissed,
    Missed,
    Skipped,
    TimerStarted,
    TimerStopped,
    ManualTimeLogged,
    ManualTimeUpdated,
    ManualTimeDeleted,
    LinkedToProject,
    LinkedToGoal,
    Deleted,
    Restored,
}

impl TaskEventType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Updated => "updated",
            Self::StatusChanged => "status_changed",
            Self::Rescheduled => "rescheduled",
            Self::CarriedOver => "carried_over",
            Self::CarryDismissed => "carry_dismissed",
            Self::Missed => "missed",
            Self::Skipped => "skipped",
            Self::TimerStarted => "timer_started",
            Self::TimerStopped => "timer_stopped",
            Self::ManualTimeLogged => "manual_time_logged",
            Self::ManualTimeUpdated => "manual_time_updated",
            Self::ManualTimeDeleted => "manual_time_deleted",
            Self::LinkedToProject => "linked_to_project",
            Self::LinkedToGoal => "linked_to_goal",
            Self::Deleted => "deleted",
            Self::Restored => "restored",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "created" => Ok(Self::Created),
            "updated" => Ok(Self::Updated),
            "status_changed" => Ok(Self::StatusChanged),
            "rescheduled" => Ok(Self::Rescheduled),
            "carried_over" => Ok(Self::CarriedOver),
            "carry_dismissed" => Ok(Self::CarryDismissed),
            "missed" => Ok(Self::Missed),
            "skipped" => Ok(Self::Skipped),
            "timer_started" => Ok(Self::TimerStarted),
            "timer_stopped" => Ok(Self::TimerStopped),
            "manual_time_logged" => Ok(Self::ManualTimeLogged),
            "manual_time_updated" => Ok(Self::ManualTimeUpdated),
            "manual_time_deleted" => Ok(Self::ManualTimeDeleted),
            "linked_to_project" => Ok(Self::LinkedToProject),
            "linked_to_goal" => Ok(Self::LinkedToGoal),
            "deleted" => Ok(Self::Deleted),
            "restored" => Ok(Self::Restored),
            _ => Err(AppError::Validation(format!(
                "Invalid task event type: {value}"
            ))),
        }
    }
}

/// Task occurrence entity mapped to `task_executions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecution {
    pub id: String,
    pub source: TaskSource,
    pub title: String,
    pub description: Option<String>,
    pub status: TaskStatus,
    pub priority: Priority,
    pub scheduled_date: Option<String>,
    pub original_date: Option<String>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub rollover_policy: RolloverPolicy,
    pub sort_order: i32,
    pub completed_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub recurring_task_id: Option<String>,
    pub plan_task_id: Option<String>,
    pub plan_day_session_id: Option<String>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub snapshot_plan_name: Option<String>,
    pub snapshot_day_number: Option<i32>,
    pub snapshot_phase_title: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Immutable audit event record mapped to `task_events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskEvent {
    pub id: String,
    pub task_execution_id: String,
    pub event_type: TaskEventType,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub occurred_at: String,
    pub device_id: String,
}

/// Input for creating a new manual task.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskInput {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub scheduled_date: Option<String>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub rollover_policy: Option<RolloverPolicy>,
    pub sort_order: Option<i32>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
}

/// Input for updating fields of an existing manual task.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskInput {
    pub id: String,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub priority: Option<Priority>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub scheduled_date: Option<Option<String>>,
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
    pub rollover_policy: Option<RolloverPolicy>,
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

/// Input for rescheduling a manual task's date and/or planned times.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RescheduleTaskInput {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub scheduled_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_start: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub planned_end: Option<Option<String>>,
}

/// Query filter for listing tasks.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskFilter {
    pub status: Option<TaskStatus>,
    pub scheduled_date: Option<String>,
    pub scheduled_date_from: Option<String>,
    pub scheduled_date_to: Option<String>,
    pub source: Option<TaskSource>,
    pub include_deleted: Option<bool>,
}

impl TaskExecution {
    /// Builds a validated new manual `TaskExecution`.
    pub fn new_manual(
        id: String,
        input: CreateTaskInput,
        default_priority: Priority,
        default_rollover_policy: RolloverPolicy,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        let title = validate_title(&input.title)?;
        let scheduled_date = validate_optional_date(input.scheduled_date.as_deref())?;
        let planned_start = validate_optional_time(input.planned_start.as_deref())?;
        let planned_end = validate_optional_time(input.planned_end.as_deref())?;
        validate_planned_time_range(planned_start.as_deref(), planned_end.as_deref())?;
        validate_optional_estimate(input.estimated_minutes)?;

        let original_date = scheduled_date.clone();

        Ok(Self {
            id,
            source: TaskSource::Manual,
            title,
            description: normalize_optional_text(input.description),
            status: TaskStatus::Todo,
            priority: input.priority.unwrap_or(default_priority),
            scheduled_date,
            original_date,
            planned_start,
            planned_end,
            estimated_minutes: input.estimated_minutes,
            notes: normalize_optional_text(input.notes),
            rollover_policy: input.rollover_policy.unwrap_or(default_rollover_policy),
            sort_order: input.sort_order.unwrap_or(0),
            completed_at: None,
            cancelled_at: None,
            recurring_task_id: None,
            plan_task_id: None,
            plan_day_session_id: None,
            area_id: normalize_optional_text(input.area_id),
            project_id: normalize_optional_text(input.project_id),
            goal_id: normalize_optional_text(input.goal_id),
            snapshot_plan_name: None,
            snapshot_day_number: None,
            snapshot_phase_title: None,
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    /// Ensures this execution is an active (non-deleted) manual task before manual mutation.
    pub fn ensure_mutable_manual(&self) -> AppResult<()> {
        if self.source != TaskSource::Manual {
            return Err(AppError::Validation(
                "Only manual tasks can be modified by manual task operations.".into(),
            ));
        }
        if self.deleted_at.is_some() {
            return Err(AppError::NotFound("Task has been deleted.".into()));
        }
        Ok(())
    }

    /// Applies validated field updates while preserving `original_date` unless first scheduled.
    pub fn apply_update(mut self, input: UpdateTaskInput, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_mutable_manual()?;

        if let Some(title) = input.title {
            self.title = validate_title(&title)?;
        }
        if let Some(description) = input.description {
            self.description = normalize_optional_text(description);
        }
        if let Some(priority) = input.priority {
            self.priority = priority;
        }
        if let Some(scheduled_date) = input.scheduled_date {
            let validated_date = validate_optional_date(scheduled_date.as_deref())?;
            if self.original_date.is_none() && validated_date.is_some() {
                self.original_date = validated_date.clone();
            }
            self.scheduled_date = validated_date;
        }
        if let Some(planned_start) = input.planned_start {
            self.planned_start = validate_optional_time(planned_start.as_deref())?;
        }
        if let Some(planned_end) = input.planned_end {
            self.planned_end = validate_optional_time(planned_end.as_deref())?;
        }
        validate_planned_time_range(self.planned_start.as_deref(), self.planned_end.as_deref())?;

        if let Some(estimate) = input.estimated_minutes {
            validate_optional_estimate(estimate)?;
            self.estimated_minutes = estimate;
        }
        if let Some(notes) = input.notes {
            self.notes = normalize_optional_text(notes);
        }
        if let Some(policy) = input.rollover_policy {
            self.rollover_policy = policy;
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_text(area_id);
        }
        if let Some(project_id) = input.project_id {
            self.project_id = normalize_optional_text(project_id);
        }
        if let Some(goal_id) = input.goal_id {
            self.goal_id = normalize_optional_text(goal_id);
        }

        self.updated_at = now_utc_iso;
        Ok(self)
    }

    /// Reschedules a manual task while preserving `original_date` (or initializing it if unset).
    pub fn apply_reschedule(
        mut self,
        input: RescheduleTaskInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        self.ensure_mutable_manual()?;

        if let Some(scheduled_date) = input.scheduled_date {
            let validated_date = validate_optional_date(scheduled_date.as_deref())?;
            if self.original_date.is_none() && validated_date.is_some() {
                self.original_date = validated_date.clone();
            }
            self.scheduled_date = validated_date;
        }
        if let Some(planned_start) = input.planned_start {
            self.planned_start = validate_optional_time(planned_start.as_deref())?;
        }
        if let Some(planned_end) = input.planned_end {
            self.planned_end = validate_optional_time(planned_end.as_deref())?;
        }
        validate_planned_time_range(self.planned_start.as_deref(), self.planned_end.as_deref())?;

        self.updated_at = now_utc_iso;
        Ok(self)
    }

    /// Validates and applies a status transition, updating completion/cancellation timestamps.
    pub fn apply_status_transition(
        mut self,
        next_status: TaskStatus,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        self.ensure_mutable_manual()?;
        validate_manual_status_transition(self.status, next_status)?;

        self.status = next_status;
        match next_status {
            TaskStatus::Done => {
                self.completed_at = Some(now_utc_iso.clone());
                self.cancelled_at = None;
            }
            TaskStatus::Cancelled => {
                self.cancelled_at = Some(now_utc_iso.clone());
                self.completed_at = None;
            }
            TaskStatus::Todo | TaskStatus::InProgress => {
                self.completed_at = None;
                self.cancelled_at = None;
            }
            TaskStatus::Missed | TaskStatus::Skipped => {
                unreachable!("rejected by transition check")
            }
        }
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    /// Ensures this task execution is active, non-terminal, and eligible for timers/time logs.
    pub fn ensure_timer_eligible(&self) -> AppResult<()> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Deleted tasks cannot be used for timers or time entries.".into(),
            ));
        }
        match self.source {
            TaskSource::Manual | TaskSource::Recurring | TaskSource::Plan => {}
        }
        match self.status {
            TaskStatus::Todo | TaskStatus::InProgress => Ok(()),
            TaskStatus::Done | TaskStatus::Cancelled | TaskStatus::Missed | TaskStatus::Skipped => {
                Err(AppError::InvalidTransition(format!(
                    "Cannot start timer or log time on a task with status '{}'.",
                    self.status.as_str()
                )))
            }
        }
    }

    /// Transitions a `todo` execution (`manual`, `recurring`, or `plan`) to `in_progress` on timer start.
    pub fn apply_timer_start_transition(
        &mut self,
        now_utc_iso: &str,
    ) -> AppResult<Option<(TaskStatus, TaskStatus)>> {
        self.ensure_timer_eligible()?;
        if self.status == TaskStatus::Todo {
            self.status = TaskStatus::InProgress;
            self.updated_at = now_utc_iso.to_string();
            Ok(Some((TaskStatus::Todo, TaskStatus::InProgress)))
        } else {
            Ok(None)
        }
    }

    /// Duplicates this manual task as a fresh `todo` task while preserving source/date invariants.
    pub fn duplicate_as_manual(
        &self,
        new_id: String,
        sort_order: i32,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        self.ensure_mutable_manual()?;
        Ok(Self {
            id: new_id,
            source: TaskSource::Manual,
            title: self.title.clone(),
            description: self.description.clone(),
            status: TaskStatus::Todo,
            priority: self.priority,
            scheduled_date: self.scheduled_date.clone(),
            original_date: self.scheduled_date.clone(),
            planned_start: self.planned_start.clone(),
            planned_end: self.planned_end.clone(),
            estimated_minutes: self.estimated_minutes,
            notes: self.notes.clone(),
            rollover_policy: self.rollover_policy,
            sort_order,
            completed_at: None,
            cancelled_at: None,
            recurring_task_id: None,
            plan_task_id: None,
            plan_day_session_id: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            snapshot_plan_name: None,
            snapshot_day_number: None,
            snapshot_phase_title: None,
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }
}

/// Validates allowed status transitions for manual tasks.
pub fn validate_manual_status_transition(from: TaskStatus, to: TaskStatus) -> AppResult<()> {
    if matches!(to, TaskStatus::Missed | TaskStatus::Skipped) {
        return Err(AppError::InvalidTransition(
            "Manual tasks cannot transition to missed or skipped.".into(),
        ));
    }
    if from == to {
        return Err(AppError::InvalidTransition(format!(
            "Task is already in status '{}'.",
            from.as_str()
        )));
    }

    let allowed = match from {
        TaskStatus::Todo => matches!(
            to,
            TaskStatus::InProgress | TaskStatus::Done | TaskStatus::Cancelled
        ),
        TaskStatus::InProgress => {
            matches!(
                to,
                TaskStatus::Todo | TaskStatus::Done | TaskStatus::Cancelled
            )
        }
        TaskStatus::Done => matches!(to, TaskStatus::Todo | TaskStatus::InProgress),
        TaskStatus::Cancelled => matches!(to, TaskStatus::Todo | TaskStatus::InProgress),
        TaskStatus::Missed | TaskStatus::Skipped => false,
    };

    if !allowed {
        return Err(AppError::InvalidTransition(format!(
            "Cannot transition task from '{}' to '{}'.",
            from.as_str(),
            to.as_str()
        )));
    }

    Ok(())
}

pub fn validate_title(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Task title cannot be empty.".into()));
    }
    Ok(trimmed.to_string())
}

pub fn validate_optional_date(raw: Option<&str>) -> AppResult<Option<String>> {
    match raw {
        None => Ok(None),
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.len() != 10 || NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_err() {
                return Err(AppError::Validation(
                    "Date must use valid YYYY-MM-DD format.".into(),
                ));
            }
            Ok(Some(trimmed.to_string()))
        }
    }
}

pub fn validate_optional_time(raw: Option<&str>) -> AppResult<Option<String>> {
    match raw {
        None => Ok(None),
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            validate_hh_mm(trimmed)
                .map_err(|_| AppError::Validation("Time must use valid HH:MM format.".into()))?;
            Ok(Some(trimmed.to_string()))
        }
    }
}

pub fn validate_planned_time_range(
    planned_start: Option<&str>,
    planned_end: Option<&str>,
) -> AppResult<()> {
    match (planned_start, planned_end) {
        (None, Some(_)) => Err(AppError::Validation(
            "Planned start time is required when planned end time is set.".into(),
        )),
        (Some(start), Some(end)) => {
            let s = validate_hh_mm(start)?;
            let e = validate_hh_mm(end)?;
            if e < s {
                return Err(AppError::Validation(
                    "Planned end time cannot be earlier than planned start time.".into(),
                ));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub fn validate_optional_estimate(minutes: Option<i32>) -> AppResult<()> {
    if let Some(m) = minutes
        && m <= 0
    {
        return Err(AppError::Validation(
            "Estimated minutes must be greater than zero.".into(),
        ));
    }
    Ok(())
}

pub fn normalize_optional_text(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_task(scheduled_date: Option<&str>) -> TaskExecution {
        TaskExecution::new_manual(
            "01900000-0000-7000-8000-000000000001".into(),
            CreateTaskInput {
                title: "  Write tests  ".into(),
                scheduled_date: scheduled_date.map(str::to_string),
                ..Default::default()
            },
            Priority::Medium,
            RolloverPolicy::CarryForward,
            "2026-12-09T12:00:00.000Z".into(),
        )
        .unwrap()
    }

    #[test]
    fn validates_title_dates_times_and_estimates() {
        assert!(
            TaskExecution::new_manual(
                "id".into(),
                CreateTaskInput {
                    title: "   ".into(),
                    ..Default::default()
                },
                Priority::Medium,
                RolloverPolicy::CarryForward,
                "2026-12-09T12:00:00.000Z".into(),
            )
            .is_err()
        );

        assert!(validate_optional_date(Some("2026-02-30")).is_err());
        assert!(validate_optional_date(Some("2026-12-9")).is_err());
        assert_eq!(
            validate_optional_date(Some("2026-12-09")).unwrap(),
            Some("2026-12-09".into())
        );

        assert!(validate_planned_time_range(None, Some("10:00")).is_err());
        assert!(validate_planned_time_range(Some("11:00"), Some("10:00")).is_err());
        assert!(validate_planned_time_range(Some("09:00"), Some("10:00")).is_ok());

        assert!(validate_optional_estimate(Some(0)).is_err());
        assert!(validate_optional_estimate(Some(-15)).is_err());
        assert!(validate_optional_estimate(Some(30)).is_ok());
    }

    #[test]
    fn sets_and_preserves_original_date_on_reschedule() {
        let undated = sample_task(None);
        assert_eq!(undated.original_date, None);

        // First scheduling initializes original_date
        let scheduled = undated
            .apply_reschedule(
                RescheduleTaskInput {
                    id: "id".into(),
                    scheduled_date: Some(Some("2026-12-10".into())),
                    ..Default::default()
                },
                "2026-12-09T12:05:00.000Z".into(),
            )
            .unwrap();
        assert_eq!(scheduled.scheduled_date.as_deref(), Some("2026-12-10"));
        assert_eq!(scheduled.original_date.as_deref(), Some("2026-12-10"));

        // Subsequent rescheduling preserves original_date
        let moved = scheduled
            .apply_reschedule(
                RescheduleTaskInput {
                    id: "id".into(),
                    scheduled_date: Some(Some("2026-12-12".into())),
                    ..Default::default()
                },
                "2026-12-09T12:10:00.000Z".into(),
            )
            .unwrap();
        assert_eq!(moved.scheduled_date.as_deref(), Some("2026-12-12"));
        assert_eq!(moved.original_date.as_deref(), Some("2026-12-10"));
    }

    #[test]
    fn validates_status_transitions_and_timestamps() {
        let task = sample_task(Some("2026-12-09"));
        assert!(matches!(
            task.clone()
                .apply_status_transition(TaskStatus::Missed, "2026-12-09T12:01:00.000Z".into()),
            Err(AppError::InvalidTransition(_))
        ));

        let done = task
            .apply_status_transition(TaskStatus::Done, "2026-12-09T13:00:00.000Z".into())
            .unwrap();
        assert_eq!(
            done.completed_at.as_deref(),
            Some("2026-12-09T13:00:00.000Z")
        );
        assert_eq!(done.cancelled_at, None);

        // Cannot move Done directly to Cancelled
        assert!(matches!(
            done.clone()
                .apply_status_transition(TaskStatus::Cancelled, "2026-12-09T13:05:00.000Z".into()),
            Err(AppError::InvalidTransition(_))
        ));

        // Reopening clears completed_at
        let reopened = done
            .apply_status_transition(TaskStatus::InProgress, "2026-12-09T13:10:00.000Z".into())
            .unwrap();
        assert_eq!(reopened.completed_at, None);

        let cancelled = reopened
            .apply_status_transition(TaskStatus::Cancelled, "2026-12-09T13:20:00.000Z".into())
            .unwrap();
        assert_eq!(
            cancelled.cancelled_at.as_deref(),
            Some("2026-12-09T13:20:00.000Z")
        );
        assert_eq!(cancelled.completed_at, None);
    }
}

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{AppSettings, RolloverPolicy};
use crate::domain::task::{TaskEvent, TaskEventType, TaskExecution, TaskSource, TaskStatus};

/// Result of running explicit rollover for the current logical day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RolloverSummary {
    pub logical_today: String,
    pub auto_rollover_enabled: bool,
    pub carried_over: Vec<TaskExecution>,
    pub pending_asks: Vec<TaskExecution>,
}

/// Snapshot stored in `task_events` (`old_value` / `new_value`) for `carried_over` events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarryOverSnapshot {
    pub scheduled_date: Option<String>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub sort_order: i32,
}

impl CarryOverSnapshot {
    pub fn from_task(task: &TaskExecution) -> Self {
        Self {
            scheduled_date: task.scheduled_date.clone(),
            planned_start: task.planned_start.clone(),
            planned_end: task.planned_end.clone(),
            sort_order: task.sort_order,
        }
    }
}

/// Payload stored in `task_events.new_value` for `carry_dismissed` events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarryDismissedPayload {
    pub overdue_date: String,
    pub dismissed_on_logical_date: String,
}

/// Classification of an active manual task during automatic rollover evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RolloverAction {
    CarryForward,
    PendingAsk,
    Ignore,
}

/// Returns whether chronological `events` show an active `carry_dismissed` for `overdue_date`.
/// Any subsequent `rescheduled` or `carried_over` event resets dismissal state.
pub fn is_dismissed_for_overdue_date(events: &[TaskEvent], overdue_date: &str) -> bool {
    let mut dismissed = false;
    for event in events {
        match event.event_type {
            TaskEventType::CarryDismissed => {
                if let Some(ref raw) = event.new_value
                    && let Ok(payload) = serde_json::from_str::<CarryDismissedPayload>(raw)
                    && payload.overdue_date == overdue_date
                {
                    dismissed = true;
                }
            }
            TaskEventType::Rescheduled | TaskEventType::CarriedOver => {
                dismissed = false;
            }
            _ => {}
        }
    }
    dismissed
}

/// Classifies a single task for rollover against `logical_today` and `settings`.
pub fn classify_automatic_rollover(
    task: &TaskExecution,
    logical_today: NaiveDate,
    settings: &AppSettings,
    dismissed_for_overdue_date: bool,
) -> RolloverAction {
    if !is_overdue_manual_candidate(task, logical_today) {
        return RolloverAction::Ignore;
    }

    match task.rollover_policy {
        RolloverPolicy::Never => RolloverAction::Ignore,
        RolloverPolicy::CarryForward => {
            if settings.ask_before_carry_forward {
                if dismissed_for_overdue_date {
                    RolloverAction::Ignore
                } else {
                    RolloverAction::PendingAsk
                }
            } else if settings.auto_rollover_enabled {
                RolloverAction::CarryForward
            } else {
                RolloverAction::Ignore
            }
        }
        RolloverPolicy::Ask => {
            if dismissed_for_overdue_date {
                RolloverAction::Ignore
            } else {
                RolloverAction::PendingAsk
            }
        }
    }
}

/// Checks whether a task is an active, incomplete manual task strictly before `logical_today`.
pub fn is_overdue_manual_candidate(task: &TaskExecution, logical_today: NaiveDate) -> bool {
    if task.source != TaskSource::Manual || task.deleted_at.is_some() {
        return false;
    }
    if !matches!(task.status, TaskStatus::Todo | TaskStatus::InProgress) {
        return false;
    }
    let Some(ref date_str) = task.scheduled_date else {
        return false;
    };
    let Ok(parsed) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") else {
        return false;
    };
    parsed < logical_today
}

/// Validates that a task is an active overdue manual task eligible for explicit rollover confirmation.
pub fn validate_confirm_candidate(
    task: &TaskExecution,
    logical_today: NaiveDate,
) -> AppResult<String> {
    let date_str = validate_overdue_active_manual(task, logical_today)?;
    if task.rollover_policy == RolloverPolicy::Never {
        return Err(AppError::Validation(
            "Tasks with rollover_policy 'never' cannot be carried forward via rollover."
                .into(),
        ));
    }
    Ok(date_str)
}

/// Validates that a task is an active overdue promptable manual task for explicit `dismiss`.
pub fn validate_prompt_resolution_candidate(
    task: &TaskExecution,
    logical_today: NaiveDate,
    settings: &AppSettings,
) -> AppResult<String> {
    let date_str = validate_overdue_active_manual(task, logical_today)?;
    let promptable = match task.rollover_policy {
        RolloverPolicy::Ask => true,
        RolloverPolicy::CarryForward => settings.ask_before_carry_forward,
        RolloverPolicy::Never => false,
    };
    if !promptable {
        return Err(AppError::Validation(
            "Task rollover policy does not support ask-prompt dismissal.".into(),
        ));
    }

    Ok(date_str)
}

fn validate_overdue_active_manual(
    task: &TaskExecution,
    logical_today: NaiveDate,
) -> AppResult<String> {
    task.ensure_mutable_manual()?;

    if !matches!(task.status, TaskStatus::Todo | TaskStatus::InProgress) {
        return Err(AppError::Validation(
            "Only unfinished (todo or in_progress) tasks can be rolled over or dismissed.".into(),
        ));
    }

    let Some(ref date_str) = task.scheduled_date else {
        return Err(AppError::Validation(
            "Unscheduled tasks cannot be rolled over or dismissed.".into(),
        ));
    };
    let parsed = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Task has an invalid scheduled_date.".into()))?;
    if parsed >= logical_today {
        return Err(AppError::Validation(
            "Only overdue tasks scheduled before logical today can be rolled over or dismissed."
                .into(),
        ));
    }
    Ok(date_str.clone())
}

/// Applies carry-forward semantics: preserves `original_date`, updates `scheduled_date` to
/// `logical_today`, clears `planned_start`/`planned_end`, and appends `sort_order`.
pub fn apply_carry_forward(
    mut task: TaskExecution,
    logical_today: NaiveDate,
    sort_order: i32,
    now_utc_iso: String,
) -> AppResult<TaskExecution> {
    task.ensure_mutable_manual()?;
    if !matches!(task.status, TaskStatus::Todo | TaskStatus::InProgress) {
        return Err(AppError::Validation(
            "Only todo or in_progress manual tasks can carry forward.".into(),
        ));
    }

    let Some(ref current_date_str) = task.scheduled_date else {
        return Err(AppError::Validation(
            "Unscheduled tasks cannot carry forward.".into(),
        ));
    };
    let current_date = NaiveDate::parse_from_str(current_date_str, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Task has an invalid scheduled_date.".into()))?;
    if current_date >= logical_today {
        return Err(AppError::Validation(
            "Task is not overdue relative to logical today.".into(),
        ));
    }

    if task.original_date.is_none() {
        task.original_date = task.scheduled_date.clone();
    }
    task.scheduled_date = Some(logical_today.format("%Y-%m-%d").to_string());
    task.planned_start = None;
    task.planned_end = None;
    task.sort_order = sort_order;
    task.updated_at = now_utc_iso;
    Ok(task)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::{
        CalendarView, MissedPolicy, Priority, Theme, TimeFormat, TodayLayout, WeekStart,
    };
    use crate::domain::task::CreateTaskInput;

    fn sample_settings() -> AppSettings {
        AppSettings {
            device_id: "dev-1".into(),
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
            created_at: "2026-05-01T00:00:00.000Z".into(),
            updated_at: "2026-05-01T00:00:00.000Z".into(),
            version: 1,
        }
    }

    fn sample_manual_task(scheduled_date: Option<&str>, policy: RolloverPolicy) -> TaskExecution {
        TaskExecution::new_manual(
            "task-1".into(),
            CreateTaskInput {
                title: "Overdue item".into(),
                scheduled_date: scheduled_date.map(str::to_string),
                planned_start: Some("09:00".into()),
                planned_end: Some("10:00".into()),
                rollover_policy: Some(policy),
                ..Default::default()
            },
            Priority::Medium,
            RolloverPolicy::CarryForward,
            "2026-05-08T09:00:00.000Z".into(),
        )
        .unwrap()
    }

    #[test]
    fn classifies_policies_and_global_settings_accurately() {
        let today = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        let mut settings = sample_settings();

        let cf_overdue = sample_manual_task(Some("2026-05-09"), RolloverPolicy::CarryForward);
        let ask_overdue = sample_manual_task(Some("2026-05-09"), RolloverPolicy::Ask);
        let never_overdue = sample_manual_task(Some("2026-05-09"), RolloverPolicy::Never);
        let on_today = sample_manual_task(Some("2026-05-10"), RolloverPolicy::CarryForward);
        let future = sample_manual_task(Some("2026-05-11"), RolloverPolicy::CarryForward);

        assert_eq!(
            classify_automatic_rollover(&cf_overdue, today, &settings, false),
            RolloverAction::CarryForward
        );
        assert_eq!(
            classify_automatic_rollover(&ask_overdue, today, &settings, false),
            RolloverAction::PendingAsk
        );
        assert_eq!(
            classify_automatic_rollover(&ask_overdue, today, &settings, true),
            RolloverAction::Ignore
        );
        assert_eq!(
            classify_automatic_rollover(&never_overdue, today, &settings, false),
            RolloverAction::Ignore
        );
        assert_eq!(
            classify_automatic_rollover(&on_today, today, &settings, false),
            RolloverAction::Ignore
        );
        assert_eq!(
            classify_automatic_rollover(&future, today, &settings, false),
            RolloverAction::Ignore
        );

        // ask_before_carry_forward = true converts carry_forward to PendingAsk
        settings.ask_before_carry_forward = true;
        assert_eq!(
            classify_automatic_rollover(&cf_overdue, today, &settings, false),
            RolloverAction::PendingAsk
        );

        // auto_rollover_enabled = false with ask_before_carry_forward = true still surfaces both
        settings.auto_rollover_enabled = false;
        assert_eq!(
            classify_automatic_rollover(&cf_overdue, today, &settings, false),
            RolloverAction::PendingAsk
        );
        assert_eq!(
            classify_automatic_rollover(&ask_overdue, today, &settings, false),
            RolloverAction::PendingAsk
        );

        // auto_rollover_enabled = false with ask_before_carry_forward = false skips carry_forward
        // automatic move while continuing to surface Ask prompts
        settings.ask_before_carry_forward = false;
        assert_eq!(
            classify_automatic_rollover(&cf_overdue, today, &settings, false),
            RolloverAction::Ignore
        );
        assert_eq!(
            classify_automatic_rollover(&ask_overdue, today, &settings, false),
            RolloverAction::PendingAsk
        );
        assert_eq!(
            classify_automatic_rollover(&never_overdue, today, &settings, false),
            RolloverAction::Ignore
        );
    }

    #[test]
    fn apply_carry_forward_preserves_original_date_and_clears_planned_times() {
        let today = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        let task = sample_manual_task(Some("2026-05-08"), RolloverPolicy::CarryForward);
        let carried = apply_carry_forward(task, today, 4, "2026-05-10T04:05:00.000Z".into())
            .expect("carry forward succeeds");

        assert_eq!(carried.scheduled_date.as_deref(), Some("2026-05-10"));
        assert_eq!(carried.original_date.as_deref(), Some("2026-05-08"));
        assert_eq!(carried.planned_start, None);
        assert_eq!(carried.planned_end, None);
        assert_eq!(carried.sort_order, 4);
    }

    #[test]
    fn dismissal_is_scoped_to_overdue_date_and_reset_by_reschedule() {
        let ev_dismiss_may08 = TaskEvent {
            id: "e1".into(),
            task_execution_id: "t1".into(),
            event_type: TaskEventType::CarryDismissed,
            old_value: None,
            new_value: serde_json::to_string(&CarryDismissedPayload {
                overdue_date: "2026-05-08".into(),
                dismissed_on_logical_date: "2026-05-09".into(),
            })
            .ok(),
            occurred_at: "2026-05-09T05:00:00.000Z".into(),
            device_id: "d1".into(),
        };
        assert!(is_dismissed_for_overdue_date(
            std::slice::from_ref(&ev_dismiss_may08),
            "2026-05-08"
        ));
        assert!(!is_dismissed_for_overdue_date(
            std::slice::from_ref(&ev_dismiss_may08),
            "2026-05-09"
        ));

        let ev_reschedule = TaskEvent {
            id: "e2".into(),
            task_execution_id: "t1".into(),
            event_type: TaskEventType::Rescheduled,
            old_value: None,
            new_value: None,
            occurred_at: "2026-05-09T06:00:00.000Z".into(),
            device_id: "d1".into(),
        };
        assert!(!is_dismissed_for_overdue_date(
            &[ev_dismiss_may08, ev_reschedule],
            "2026-05-08"
        ));
    }
}

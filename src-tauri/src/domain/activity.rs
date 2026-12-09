use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};

/// Supported entity categories recorded in `activity_events`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEntityType {
    InboxItem,
    Note,
    CalendarEvent,
    Habit,
    RecurringTask,
    Area,
    Goal,
    Milestone,
    Project,
    Plan,
    PlanEnrollment,
    PlanDaySession,
    DailyReview,
}

impl ActivityEntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InboxItem => "inbox_item",
            Self::Note => "note",
            Self::CalendarEvent => "calendar_event",
            Self::Habit => "habit",
            Self::RecurringTask => "recurring_task",
            Self::Area => "area",
            Self::Goal => "goal",
            Self::Milestone => "milestone",
            Self::Project => "project",
            Self::Plan => "plan",
            Self::PlanEnrollment => "plan_enrollment",
            Self::PlanDaySession => "plan_day_session",
            Self::DailyReview => "daily_review",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "inbox_item" => Ok(Self::InboxItem),
            "note" => Ok(Self::Note),
            "calendar_event" => Ok(Self::CalendarEvent),
            "habit" => Ok(Self::Habit),
            "recurring_task" => Ok(Self::RecurringTask),
            "area" => Ok(Self::Area),
            "goal" => Ok(Self::Goal),
            "milestone" => Ok(Self::Milestone),
            "project" => Ok(Self::Project),
            "plan" => Ok(Self::Plan),
            "plan_enrollment" => Ok(Self::PlanEnrollment),
            "plan_day_session" => Ok(Self::PlanDaySession),
            "daily_review" => Ok(Self::DailyReview),
            _ => Err(AppError::Validation(format!(
                "Invalid activity entity type: {value}"
            ))),
        }
    }
}

/// Immutable cross-domain audit event record mapped to `activity_events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub event_type: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub occurred_at: String,
    pub device_id: String,
}

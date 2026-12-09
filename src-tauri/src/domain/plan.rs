use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::Priority;
use crate::domain::task::{
    TaskExecution, deserialize_patch_field, normalize_optional_text, validate_optional_estimate,
    validate_optional_time, validate_planned_time_range,
};

fn validate_non_empty(raw: &str, field_name: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!(
            "{field_name} cannot be empty"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Draft,
    Ready,
    Archived,
}

impl PlanStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Ready => "ready",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "draft" => Ok(Self::Draft),
            "ready" => Ok(Self::Ready),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid plan status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum PlanResourceType {
    Link,
    Video,
    Article,
    Doc,
    Book,
    Exercise,
    Other,
}

impl PlanResourceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Video => "video",
            Self::Article => "article",
            Self::Doc => "doc",
            Self::Book => "book",
            Self::Exercise => "exercise",
            Self::Other => "other",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "link" => Ok(Self::Link),
            "video" => Ok(Self::Video),
            "article" => Ok(Self::Article),
            "doc" => Ok(Self::Doc),
            "book" => Ok(Self::Book),
            "exercise" => Ok(Self::Exercise),
            "other" => Ok(Self::Other),
            _ => Err(AppError::Validation(format!(
                "Invalid plan resource type: {value}"
            ))),
        }
    }
}

/// Structured learning plan entity mapped to `plans`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub status: PlanStatus,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Ordered curriculum day entity mapped to `plan_days`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanDay {
    pub id: String,
    pub plan_id: String,
    pub day_number: i32,
    pub title: String,
    pub description: Option<String>,
    pub phase_title: Option<String>,
    pub phase_order: i32,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Curriculum task template entity mapped to `plan_tasks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTask {
    pub id: String,
    pub plan_day_id: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: Priority,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Learning resource attached to a plan task mapped to `plan_task_resources`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTaskResource {
    pub id: String,
    pub plan_task_id: String,
    pub title: String,
    pub url: String,
    pub resource_type: PlanResourceType,
    pub notes: Option<String>,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTaskWithResources {
    pub task: PlanTask,
    pub resources: Vec<PlanTaskResource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanDayWithTasks {
    pub day: PlanDay,
    pub tasks: Vec<PlanTaskWithResources>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanWithCurriculum {
    pub plan: Plan,
    pub days: Vec<PlanDayWithTasks>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanFilter {
    pub status: Option<PlanStatus>,
    pub area_id: Option<String>,
    pub include_deleted: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlanInput {
    pub title: String,
    pub description: Option<String>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub status: Option<PlanStatus>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlanInput {
    pub id: String,
    pub expected_version: i32,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub goal_id: Option<Option<String>>,
    pub status: Option<PlanStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlanDayInput {
    pub plan_id: String,
    pub day_number: Option<i32>,
    pub title: String,
    pub description: Option<String>,
    pub phase_title: Option<String>,
    pub phase_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlanDayInput {
    pub id: String,
    pub expected_version: i32,
    pub day_number: Option<i32>,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub phase_title: Option<Option<String>>,
    pub phase_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReorderPlanDaysInput {
    pub plan_id: String,
    pub ordered_day_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlanTaskInput {
    pub plan_day_id: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub planned_start: Option<String>,
    pub planned_end: Option<String>,
    pub estimated_minutes: Option<i32>,
    pub notes: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlanTaskInput {
    pub id: String,
    pub expected_version: i32,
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
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReorderPlanTasksInput {
    pub plan_day_id: String,
    pub ordered_task_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlanTaskResourceInput {
    pub plan_task_id: String,
    pub title: String,
    pub url: String,
    pub resource_type: Option<PlanResourceType>,
    pub notes: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlanTaskResourceInput {
    pub id: String,
    pub expected_version: i32,
    pub title: Option<String>,
    pub url: Option<String>,
    pub resource_type: Option<PlanResourceType>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub notes: Option<Option<String>>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReorderPlanTaskResourcesInput {
    pub plan_task_id: String,
    pub ordered_resource_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EnrollmentStatus {
    Active,
    Paused,
    Completed,
    Abandoned,
}

impl EnrollmentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "completed" => Ok(Self::Completed),
            "abandoned" => Ok(Self::Abandoned),
            _ => Err(AppError::Validation(format!(
                "Invalid enrollment status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Active,
    Closed,
}

impl SessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Closed => "closed",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "closed" => Ok(Self::Closed),
            _ => Err(AppError::Validation(format!(
                "Invalid session status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Progression,
    Revisit,
}

impl SessionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Progression => "progression",
            Self::Revisit => "revisit",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "progression" => Ok(Self::Progression),
            "revisit" => Ok(Self::Revisit),
            _ => Err(AppError::Validation(format!(
                "Invalid session kind: {value}"
            ))),
        }
    }
}

/// Plan enrollment entity mapped to `plan_enrollments`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanEnrollment {
    pub id: String,
    pub plan_id: String,
    pub status: EnrollmentStatus,
    pub current_day_number: i32,
    pub started_at: String,
    pub paused_at: Option<String>,
    pub completed_at: Option<String>,
    pub abandoned_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Plan-day execution session entity mapped to `plan_day_sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanDaySession {
    pub id: String,
    pub plan_id: String,
    pub enrollment_id: String,
    pub plan_day_id: String,
    pub day_number: i32,
    pub status: SessionStatus,
    pub session_kind: SessionKind,
    pub opened_date: String,
    pub closed_at: Option<String>,
    pub notes: Option<String>,
    pub snapshot_plan_title: Option<String>,
    pub snapshot_day_title: Option<String>,
    pub snapshot_phase_title: Option<String>,
    pub snapshot_phase_order: Option<i32>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Immutable learning resource snapshot mapped to `plan_execution_resources`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanExecutionResource {
    pub id: String,
    pub task_execution_id: String,
    pub source_resource_id: Option<String>,
    pub title: String,
    pub url: String,
    pub resource_type: PlanResourceType,
    pub notes: Option<String>,
    pub sort_order: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTaskExecutionDetail {
    pub task: TaskExecution,
    pub resources: Vec<PlanExecutionResource>,
    pub total_time_seconds: i32,
    pub has_active_timer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanSessionDetail {
    pub session: PlanDaySession,
    pub enrollment: PlanEnrollment,
    pub tasks: Vec<PlanTaskExecutionDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanEnrollmentSummary {
    pub enrollment: PlanEnrollment,
    pub plan_title: String,
    pub plan_status: PlanStatus,
    pub total_days: i32,
    pub active_session: Option<PlanDaySession>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JumpToPlanDayInput {
    pub enrollment_id: String,
    pub expected_version: i32,
    pub target_day_number: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RevisitPlanDayInput {
    pub enrollment_id: String,
    pub expected_version: i32,
    pub target_day_number: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClosePlanDaySessionInput {
    pub session_id: String,
    pub expected_version: i32,
    pub cancel_unfinished: bool,
    pub notes: Option<String>,
}

impl Plan {
    pub fn new(id: String, input: CreatePlanInput, now_iso: String) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Plan title")?;
        Ok(Self {
            id,
            title,
            description: normalize_optional_text(input.description),
            area_id: normalize_optional_text(input.area_id),
            project_id: normalize_optional_text(input.project_id),
            goal_id: normalize_optional_text(input.goal_id),
            status: input.status.unwrap_or(PlanStatus::Draft),
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdatePlanInput, now_iso: String) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Cannot edit a deleted plan; restore it first".into(),
            ));
        }
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Plan title")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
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
        if let Some(status) = input.status {
            self.status = status;
        }
        self.updated_at = now_iso;
        self.version += 1;
        Ok(self)
    }
}

impl PlanDay {
    pub fn new(
        id: String,
        input: CreatePlanDayInput,
        resolved_day_number: i32,
        now_iso: String,
    ) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Plan day title")?;
        if resolved_day_number < 1 {
            return Err(AppError::Validation(
                "Plan day_number must be at least 1".into(),
            ));
        }
        let phase_order = input.phase_order.unwrap_or(0);
        if phase_order < 0 {
            return Err(AppError::Validation(
                "Plan phase_order cannot be negative".into(),
            ));
        }
        Ok(Self {
            id,
            plan_id: input.plan_id,
            day_number: resolved_day_number,
            title,
            description: normalize_optional_text(input.description),
            phase_title: normalize_optional_text(input.phase_title),
            phase_order,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdatePlanDayInput, now_iso: String) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Cannot edit a deleted plan day; restore it first".into(),
            ));
        }
        if let Some(day_number) = input.day_number {
            if day_number < 1 {
                return Err(AppError::Validation(
                    "Plan day_number must be at least 1".into(),
                ));
            }
            self.day_number = day_number;
        }
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Plan day title")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(phase_title) = input.phase_title {
            self.phase_title = normalize_optional_text(phase_title);
        }
        if let Some(phase_order) = input.phase_order {
            if phase_order < 0 {
                return Err(AppError::Validation(
                    "Plan phase_order cannot be negative".into(),
                ));
            }
            self.phase_order = phase_order;
        }
        self.updated_at = now_iso;
        self.version += 1;
        Ok(self)
    }
}

impl PlanTask {
    pub fn new(
        id: String,
        input: CreatePlanTaskInput,
        resolved_sort_order: i32,
        now_iso: String,
    ) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Plan task title")?;
        let planned_start = validate_optional_time(input.planned_start.as_deref())?;
        let planned_end = validate_optional_time(input.planned_end.as_deref())?;
        validate_planned_time_range(planned_start.as_deref(), planned_end.as_deref())?;
        validate_optional_estimate(input.estimated_minutes)?;
        Ok(Self {
            id,
            plan_day_id: input.plan_day_id,
            title,
            description: normalize_optional_text(input.description),
            priority: input.priority.unwrap_or(Priority::Medium),
            planned_start,
            planned_end,
            estimated_minutes: input.estimated_minutes,
            notes: normalize_optional_text(input.notes),
            sort_order: resolved_sort_order,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdatePlanTaskInput, now_iso: String) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Cannot edit a deleted plan task; restore it first".into(),
            ));
        }
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Plan task title")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(priority) = input.priority {
            self.priority = priority;
        }
        if let Some(start) = input.planned_start {
            self.planned_start = validate_optional_time(start.as_deref())?;
        }
        if let Some(end) = input.planned_end {
            self.planned_end = validate_optional_time(end.as_deref())?;
        }
        validate_planned_time_range(self.planned_start.as_deref(), self.planned_end.as_deref())?;
        if let Some(estimate) = input.estimated_minutes {
            validate_optional_estimate(estimate)?;
            self.estimated_minutes = estimate;
        }
        if let Some(notes) = input.notes {
            self.notes = normalize_optional_text(notes);
        }
        if let Some(sort_order) = input.sort_order {
            self.sort_order = sort_order;
        }
        self.updated_at = now_iso;
        self.version += 1;
        Ok(self)
    }
}

impl PlanTaskResource {
    pub fn new(
        id: String,
        input: CreatePlanTaskResourceInput,
        resolved_sort_order: i32,
        now_iso: String,
    ) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Resource title")?;
        let url = validate_non_empty(&input.url, "Resource URL")?;
        Ok(Self {
            id,
            plan_task_id: input.plan_task_id,
            title,
            url,
            resource_type: input.resource_type.unwrap_or(PlanResourceType::Link),
            notes: normalize_optional_text(input.notes),
            sort_order: resolved_sort_order,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(
        mut self,
        input: UpdatePlanTaskResourceInput,
        now_iso: String,
    ) -> AppResult<Self> {
        if self.deleted_at.is_some() {
            return Err(AppError::Validation(
                "Cannot edit a deleted resource; restore it first".into(),
            ));
        }
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Resource title")?;
        }
        if let Some(url) = input.url {
            self.url = validate_non_empty(&url, "Resource URL")?;
        }
        if let Some(rt) = input.resource_type {
            self.resource_type = rt;
        }
        if let Some(notes) = input.notes {
            self.notes = normalize_optional_text(notes);
        }
        if let Some(sort_order) = input.sort_order {
            self.sort_order = sort_order;
        }
        self.updated_at = now_iso;
        self.version += 1;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_plan_day_task_and_resource_creation() {
        let err = Plan::new(
            "p1".into(),
            CreatePlanInput {
                title: "   ".into(),
                description: None,
                area_id: None,
                project_id: None,
                goal_id: None,
                status: None,
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        let err = PlanDay::new(
            "d1".into(),
            CreatePlanDayInput {
                plan_id: "p1".into(),
                day_number: Some(0),
                title: "Day 1".into(),
                description: None,
                phase_title: None,
                phase_order: None,
            },
            0,
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        let err = PlanTask::new(
            "t1".into(),
            CreatePlanTaskInput {
                plan_day_id: "d1".into(),
                title: "Read chapter 1".into(),
                description: None,
                priority: None,
                planned_start: Some("11:00".into()),
                planned_end: Some("10:00".into()),
                estimated_minutes: None,
                notes: None,
                sort_order: None,
            },
            0,
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        let err = PlanTaskResource::new(
            "r1".into(),
            CreatePlanTaskResourceInput {
                plan_task_id: "t1".into(),
                title: "Rust Book".into(),
                url: "  ".into(),
                resource_type: None,
                notes: None,
                sort_order: None,
            },
            0,
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
    }
}

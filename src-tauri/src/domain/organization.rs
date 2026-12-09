use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::calendar::validate_local_date;
use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::Priority;
use crate::domain::task::{deserialize_patch_field, normalize_optional_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AreaStatus {
    Active,
    Archived,
}

impl AreaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid area status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    NotStarted,
    Active,
    Completed,
    Paused,
    Abandoned,
}

impl GoalStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Paused => "paused",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "not_started" => Ok(Self::NotStarted),
            "active" => Ok(Self::Active),
            "completed" => Ok(Self::Completed),
            "paused" => Ok(Self::Paused),
            "abandoned" => Ok(Self::Abandoned),
            _ => Err(AppError::Validation(format!(
                "Invalid goal status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum GoalProgressType {
    Milestones,
    ProjectBased,
    Numeric,
    Manual,
}

impl GoalProgressType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Milestones => "milestones",
            Self::ProjectBased => "project_based",
            Self::Numeric => "numeric",
            Self::Manual => "manual",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "milestones" => Ok(Self::Milestones),
            "project_based" => Ok(Self::ProjectBased),
            "numeric" => Ok(Self::Numeric),
            "manual" => Ok(Self::Manual),
            _ => Err(AppError::Validation(format!(
                "Invalid goal progress_type: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum MilestoneStatus {
    Todo,
    InProgress,
    Done,
    Cancelled,
}

impl MilestoneStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "todo" => Ok(Self::Todo),
            "in_progress" => Ok(Self::InProgress),
            "done" => Ok(Self::Done),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(AppError::Validation(format!(
                "Invalid milestone status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Planned,
    Active,
    OnHold,
    Completed,
    Archived,
}

impl ProjectStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::OnHold => "on_hold",
            Self::Completed => "completed",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "planned" => Ok(Self::Planned),
            "active" => Ok(Self::Active),
            "on_hold" => Ok(Self::OnHold),
            "completed" => Ok(Self::Completed),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid project status: {value}"
            ))),
        }
    }
}

fn validate_non_empty(raw: &str, label: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{label} cannot be empty.")));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_date_str(raw: Option<String>, label: &str) -> AppResult<Option<String>> {
    match raw {
        None => Ok(None),
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                validate_local_date(trimmed, label).map_err(|_| {
                    AppError::Validation(format!("{label} must be in YYYY-MM-DD format."))
                })?;
                Ok(Some(trimmed.to_string()))
            }
        }
    }
}

fn validate_date_range(start: Option<&str>, target: Option<&str>) -> AppResult<()> {
    if let (Some(s), Some(t)) = (start, target)
        && t < s
    {
        return Err(AppError::Validation(
            "target_date cannot be earlier than start_date.".into(),
        ));
    }
    Ok(())
}

fn validate_goal_values(
    progress_type: GoalProgressType,
    target_value: Option<f64>,
    current_value: Option<f64>,
) -> AppResult<()> {
    if let Some(tv) = target_value
        && (!tv.is_finite() || tv <= 0.0)
    {
        return Err(AppError::Validation(
            "target_value must be a finite number greater than 0.".into(),
        ));
    }
    if let Some(cv) = current_value {
        if !cv.is_finite() || cv < 0.0 {
            return Err(AppError::Validation(
                "current_value must be a finite number >= 0.".into(),
            ));
        }
        if progress_type == GoalProgressType::Manual && cv > 100.0 {
            return Err(AppError::Validation(
                "Manual goal progress current_value must be between 0 and 100.".into(),
            ));
        }
    }
    if progress_type == GoalProgressType::Numeric && target_value.is_none() {
        return Err(AppError::Validation(
            "Numeric goals require target_value > 0.".into(),
        ));
    }
    Ok(())
}

/// Area of life entity mapped to `areas`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: i32,
    pub status: AreaStatus,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateAreaInput {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAreaInput {
    pub id: String,
    pub expected_version: i32,
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub color: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub icon: Option<Option<String>>,
    pub sort_order: Option<i32>,
    pub status: Option<AreaStatus>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AreaFilter {
    pub status: Option<AreaStatus>,
    pub include_deleted: Option<bool>,
}

impl Area {
    pub fn new(id: String, input: CreateAreaInput, now_iso: String) -> AppResult<Self> {
        Ok(Self {
            id,
            name: validate_non_empty(&input.name, "Area name")?,
            description: normalize_optional_text(input.description),
            color: normalize_optional_text(input.color),
            icon: normalize_optional_text(input.icon),
            sort_order: input.sort_order.unwrap_or(0),
            status: AreaStatus::Active,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdateAreaInput, now_iso: String) -> AppResult<Self> {
        if let Some(name) = input.name {
            self.name = validate_non_empty(&name, "Area name")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(color) = input.color {
            self.color = normalize_optional_text(color);
        }
        if let Some(icon) = input.icon {
            self.icon = normalize_optional_text(icon);
        }
        if let Some(sort_order) = input.sort_order {
            self.sort_order = sort_order;
        }
        if let Some(status) = input.status {
            self.status = status;
        }
        self.updated_at = now_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.name != other.name
            || self.description != other.description
            || self.color != other.color
            || self.icon != other.icon
            || self.sort_order != other.sort_order
            || self.status != other.status
    }
}

/// Goal entity mapped to `goals`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    pub area_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: GoalStatus,
    pub progress_type: GoalProgressType,
    pub target_value: Option<f64>,
    pub current_value: Option<f64>,
    pub unit: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateGoalInput {
    pub title: String,
    pub description: Option<String>,
    pub area_id: Option<String>,
    pub status: Option<GoalStatus>,
    pub progress_type: Option<GoalProgressType>,
    pub target_value: Option<f64>,
    pub current_value: Option<f64>,
    pub unit: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGoalInput {
    pub id: String,
    pub expected_version: i32,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    pub status: Option<GoalStatus>,
    pub progress_type: Option<GoalProgressType>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<f64>)]
    pub target_value: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<f64>)]
    pub current_value: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub unit: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub start_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub target_date: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GoalFilter {
    pub area_id: Option<String>,
    pub status: Option<GoalStatus>,
    pub include_deleted: Option<bool>,
}

impl Goal {
    pub fn new(id: String, input: CreateGoalInput, now_iso: String) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Goal title")?;
        let progress_type = input.progress_type.unwrap_or(GoalProgressType::Milestones);
        let status = input.status.unwrap_or(GoalStatus::NotStarted);
        let start_date = validate_optional_date_str(input.start_date, "start_date")?;
        let target_date = validate_optional_date_str(input.target_date, "target_date")?;
        validate_date_range(start_date.as_deref(), target_date.as_deref())?;
        validate_goal_values(progress_type, input.target_value, input.current_value)?;

        let completed_at = if status == GoalStatus::Completed {
            Some(now_iso.clone())
        } else {
            None
        };

        Ok(Self {
            id,
            area_id: normalize_optional_text(input.area_id),
            title,
            description: normalize_optional_text(input.description),
            status,
            progress_type,
            target_value: input.target_value,
            current_value: input.current_value,
            unit: normalize_optional_text(input.unit),
            start_date,
            target_date,
            completed_at,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdateGoalInput, now_iso: String) -> AppResult<Self> {
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Goal title")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_text(area_id);
        }
        if let Some(status) = input.status {
            if status == GoalStatus::Completed && self.status != GoalStatus::Completed {
                self.completed_at = Some(now_iso.clone());
            } else if status != GoalStatus::Completed {
                self.completed_at = None;
            }
            self.status = status;
        }
        if let Some(pt) = input.progress_type {
            self.progress_type = pt;
        }
        if let Some(tv) = input.target_value {
            self.target_value = tv;
        }
        if let Some(cv) = input.current_value {
            self.current_value = cv;
        }
        if let Some(unit) = input.unit {
            self.unit = normalize_optional_text(unit);
        }
        if let Some(sd) = input.start_date {
            self.start_date = validate_optional_date_str(sd, "start_date")?;
        }
        if let Some(td) = input.target_date {
            self.target_date = validate_optional_date_str(td, "target_date")?;
        }
        validate_date_range(self.start_date.as_deref(), self.target_date.as_deref())?;
        validate_goal_values(self.progress_type, self.target_value, self.current_value)?;
        self.updated_at = now_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.area_id != other.area_id
            || self.title != other.title
            || self.description != other.description
            || self.status != other.status
            || self.progress_type != other.progress_type
            || self.target_value != other.target_value
            || self.current_value != other.current_value
            || self.unit != other.unit
            || self.start_date != other.start_date
            || self.target_date != other.target_date
    }
}

/// Milestone entity mapped to `milestones`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Milestone {
    pub id: String,
    pub goal_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: MilestoneStatus,
    pub target_date: Option<String>,
    pub completed_at: Option<String>,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateMilestoneInput {
    pub goal_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: Option<MilestoneStatus>,
    pub target_date: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMilestoneInput {
    pub id: String,
    pub expected_version: i32,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    pub status: Option<MilestoneStatus>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub target_date: Option<Option<String>>,
    pub sort_order: Option<i32>,
}

impl Milestone {
    pub fn new(id: String, input: CreateMilestoneInput, now_iso: String) -> AppResult<Self> {
        let title = validate_non_empty(&input.title, "Milestone title")?;
        let status = input.status.unwrap_or(MilestoneStatus::Todo);
        let target_date = validate_optional_date_str(input.target_date, "target_date")?;
        let completed_at = if status == MilestoneStatus::Done {
            Some(now_iso.clone())
        } else {
            None
        };
        Ok(Self {
            id,
            goal_id: input.goal_id,
            title,
            description: normalize_optional_text(input.description),
            status,
            target_date,
            completed_at,
            sort_order: input.sort_order.unwrap_or(0),
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdateMilestoneInput, now_iso: String) -> AppResult<Self> {
        if let Some(title) = input.title {
            self.title = validate_non_empty(&title, "Milestone title")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(status) = input.status {
            if status == MilestoneStatus::Done && self.status != MilestoneStatus::Done {
                self.completed_at = Some(now_iso.clone());
            } else if status != MilestoneStatus::Done {
                self.completed_at = None;
            }
            self.status = status;
        }
        if let Some(td) = input.target_date {
            self.target_date = validate_optional_date_str(td, "target_date")?;
        }
        if let Some(sort_order) = input.sort_order {
            self.sort_order = sort_order;
        }
        self.updated_at = now_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.title != other.title
            || self.description != other.description
            || self.status != other.status
            || self.target_date != other.target_date
            || self.sort_order != other.sort_order
    }
}

/// Project entity mapped to `projects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub area_id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub status: ProjectStatus,
    pub priority: Priority,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub area_id: Option<String>,
    pub status: Option<ProjectStatus>,
    pub priority: Option<Priority>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectInput {
    pub id: String,
    pub expected_version: i32,
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    pub status: Option<ProjectStatus>,
    pub priority: Option<Priority>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub start_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub target_date: Option<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFilter {
    pub area_id: Option<String>,
    pub status: Option<ProjectStatus>,
    pub include_deleted: Option<bool>,
}

impl Project {
    pub fn new(id: String, input: CreateProjectInput, now_iso: String) -> AppResult<Self> {
        let name = validate_non_empty(&input.name, "Project name")?;
        let status = input.status.unwrap_or(ProjectStatus::Planned);
        let priority = input.priority.unwrap_or(Priority::Medium);
        let start_date = validate_optional_date_str(input.start_date, "start_date")?;
        let target_date = validate_optional_date_str(input.target_date, "target_date")?;
        validate_date_range(start_date.as_deref(), target_date.as_deref())?;

        let completed_at = if status == ProjectStatus::Completed {
            Some(now_iso.clone())
        } else {
            None
        };

        Ok(Self {
            id,
            area_id: normalize_optional_text(input.area_id),
            name,
            description: normalize_optional_text(input.description),
            status,
            priority,
            start_date,
            target_date,
            completed_at,
            created_at: now_iso.clone(),
            updated_at: now_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(mut self, input: UpdateProjectInput, now_iso: String) -> AppResult<Self> {
        if let Some(name) = input.name {
            self.name = validate_non_empty(&name, "Project name")?;
        }
        if let Some(desc) = input.description {
            self.description = normalize_optional_text(desc);
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_text(area_id);
        }
        if let Some(status) = input.status {
            if status == ProjectStatus::Completed && self.status != ProjectStatus::Completed {
                self.completed_at = Some(now_iso.clone());
            } else if status != ProjectStatus::Completed {
                self.completed_at = None;
            }
            self.status = status;
        }
        if let Some(priority) = input.priority {
            self.priority = priority;
        }
        if let Some(sd) = input.start_date {
            self.start_date = validate_optional_date_str(sd, "start_date")?;
        }
        if let Some(td) = input.target_date {
            self.target_date = validate_optional_date_str(td, "target_date")?;
        }
        validate_date_range(self.start_date.as_deref(), self.target_date.as_deref())?;
        self.updated_at = now_iso;
        Ok(self)
    }

    pub fn has_domain_changes(&self, other: &Self) -> bool {
        self.area_id != other.area_id
            || self.name != other.name
            || self.description != other.description
            || self.status != other.status
            || self.priority != other.priority
            || self.start_date != other.start_date
            || self.target_date != other.target_date
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GoalProgressSummary {
    pub progress_type: GoalProgressType,
    pub percentage: f64,
    pub completed_units: i32,
    pub total_units: i32,
    pub current_value: Option<f64>,
    pub target_value: Option<f64>,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GoalWithDetails {
    pub goal: Goal,
    pub progress: GoalProgressSummary,
    pub milestones: Vec<Milestone>,
    pub linked_projects: Vec<Project>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWithDetails {
    pub project: Project,
    pub linked_goals: Vec<Goal>,
}

/// Pure, deterministic goal progress calculator across all four approved modes.
pub fn compute_goal_progress(
    goal: &Goal,
    milestones: &[Milestone],
    linked_projects: &[Project],
) -> GoalProgressSummary {
    match goal.progress_type {
        GoalProgressType::Milestones => {
            let eligible: Vec<&Milestone> = milestones
                .iter()
                .filter(|m| m.deleted_at.is_none() && m.status != MilestoneStatus::Cancelled)
                .collect();
            let total = eligible.len() as i32;
            let done = eligible
                .iter()
                .filter(|m| m.status == MilestoneStatus::Done)
                .count() as i32;
            let pct = if total == 0 {
                0.0
            } else {
                (f64::from(done) / f64::from(total)) * 100.0
            };
            GoalProgressSummary {
                progress_type: GoalProgressType::Milestones,
                percentage: pct,
                completed_units: done,
                total_units: total,
                current_value: None,
                target_value: None,
                unit: None,
            }
        }
        GoalProgressType::ProjectBased => {
            let eligible: Vec<&Project> = linked_projects
                .iter()
                .filter(|p| p.deleted_at.is_none() && p.status != ProjectStatus::Archived)
                .collect();
            let total = eligible.len() as i32;
            let completed = eligible
                .iter()
                .filter(|p| p.status == ProjectStatus::Completed)
                .count() as i32;
            let pct = if total == 0 {
                0.0
            } else {
                (f64::from(completed) / f64::from(total)) * 100.0
            };
            GoalProgressSummary {
                progress_type: GoalProgressType::ProjectBased,
                percentage: pct,
                completed_units: completed,
                total_units: total,
                current_value: None,
                target_value: None,
                unit: None,
            }
        }
        GoalProgressType::Numeric => {
            let cv = goal.current_value.unwrap_or(0.0);
            let tv = goal.target_value.unwrap_or(1.0);
            let pct = if tv <= 0.0 {
                0.0
            } else {
                ((cv / tv) * 100.0).clamp(0.0, 100.0)
            };
            GoalProgressSummary {
                progress_type: GoalProgressType::Numeric,
                percentage: pct,
                completed_units: 0,
                total_units: 0,
                current_value: Some(cv),
                target_value: goal.target_value,
                unit: goal.unit.clone(),
            }
        }
        GoalProgressType::Manual => {
            let pct = goal.current_value.unwrap_or(0.0).clamp(0.0, 100.0);
            GoalProgressSummary {
                progress_type: GoalProgressType::Manual,
                percentage: pct,
                completed_units: 0,
                total_units: 0,
                current_value: Some(pct),
                target_value: Some(100.0),
                unit: Some("%".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_goal(progress_type: GoalProgressType) -> Goal {
        Goal::new(
            "g-1".into(),
            CreateGoalInput {
                title: "Ship M7".into(),
                progress_type: Some(progress_type),
                target_value: if progress_type == GoalProgressType::Numeric {
                    Some(100.0)
                } else {
                    None
                },
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap()
    }

    #[test]
    fn validates_names_dates_and_goal_bounds() {
        let bad_area = Area::new(
            "a-1".into(),
            CreateAreaInput {
                name: "   ".into(),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_area, Err(AppError::Validation(_))));

        let bad_dates = Goal::new(
            "g-1".into(),
            CreateGoalInput {
                title: "Goal".into(),
                start_date: Some("2026-12-20".into()),
                target_date: Some("2026-12-10".into()),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_dates, Err(AppError::Validation(_))));

        let bad_manual = Goal::new(
            "g-1".into(),
            CreateGoalInput {
                title: "Manual".into(),
                progress_type: Some(GoalProgressType::Manual),
                current_value: Some(105.0),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_manual, Err(AppError::Validation(_))));
    }

    #[test]
    fn computes_goal_progress_across_all_four_modes_and_zero_denominators() {
        // 1. Milestones: excludes cancelled and soft-deleted; zero denominator -> 0%
        let g_ms = make_goal(GoalProgressType::Milestones);
        assert_eq!(compute_goal_progress(&g_ms, &[], &[]).percentage, 0.0);

        let m_done = Milestone::new(
            "m-1".into(),
            CreateMilestoneInput {
                goal_id: "g-1".into(),
                title: "M1".into(),
                status: Some(MilestoneStatus::Done),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap();
        let m_todo = Milestone::new(
            "m-2".into(),
            CreateMilestoneInput {
                goal_id: "g-1".into(),
                title: "M2".into(),
                status: Some(MilestoneStatus::Todo),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap();
        let m_cancelled = Milestone::new(
            "m-3".into(),
            CreateMilestoneInput {
                goal_id: "g-1".into(),
                title: "M3".into(),
                status: Some(MilestoneStatus::Cancelled),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        )
        .unwrap();
        let mut m_deleted = m_todo.clone();
        m_deleted.id = "m-4".into();
        m_deleted.deleted_at = Some("2026-12-10T01:00:00.000Z".into());

        let ms_progress =
            compute_goal_progress(&g_ms, &[m_done, m_todo, m_cancelled, m_deleted], &[]);
        assert_eq!(ms_progress.completed_units, 1);
        assert_eq!(ms_progress.total_units, 2);
        assert!((ms_progress.percentage - 50.0).abs() < 1e-9);

        // 2. Project-based: excludes archived & soft-deleted; includes planned/active/on_hold/completed
        let g_proj = make_goal(GoalProgressType::ProjectBased);
        assert_eq!(compute_goal_progress(&g_proj, &[], &[]).percentage, 0.0);

        let make_proj = |id: &str, status: ProjectStatus, deleted: bool| {
            let mut p = Project::new(
                id.into(),
                CreateProjectInput {
                    name: id.into(),
                    status: Some(status),
                    ..Default::default()
                },
                "2026-12-10T00:00:00.000Z".into(),
            )
            .unwrap();
            if deleted {
                p.deleted_at = Some("2026-12-10T01:00:00.000Z".into());
            }
            p
        };
        let projects = vec![
            make_proj("p1", ProjectStatus::Completed, false),
            make_proj("p2", ProjectStatus::Planned, false),
            make_proj("p3", ProjectStatus::Active, false),
            make_proj("p4", ProjectStatus::OnHold, false),
            make_proj("p5", ProjectStatus::Archived, false),
            make_proj("p6", ProjectStatus::Completed, true),
        ];
        let proj_progress = compute_goal_progress(&g_proj, &[], &projects);
        assert_eq!(proj_progress.completed_units, 1);
        assert_eq!(proj_progress.total_units, 4);
        assert!((proj_progress.percentage - 25.0).abs() < 1e-9);

        // 3. Numeric: 0 -> 0%, equal -> 100%, > target -> capped at 100%
        let mut g_num = make_goal(GoalProgressType::Numeric);
        g_num.current_value = Some(0.0);
        assert!((compute_goal_progress(&g_num, &[], &[]).percentage - 0.0).abs() < 1e-9);
        g_num.current_value = Some(100.0);
        assert!((compute_goal_progress(&g_num, &[], &[]).percentage - 100.0).abs() < 1e-9);
        g_num.current_value = Some(150.0);
        let num_progress = compute_goal_progress(&g_num, &[], &[]);
        assert!((num_progress.percentage - 100.0).abs() < 1e-9);
        assert_eq!(g_num.status, GoalStatus::NotStarted);

        // 4. Manual: 0 -> 0%, 100 -> 100%, out-of-range rejected
        let mut g_man = make_goal(GoalProgressType::Manual);
        g_man.current_value = Some(0.0);
        assert!((compute_goal_progress(&g_man, &[], &[]).percentage - 0.0).abs() < 1e-9);
        g_man.current_value = Some(42.5);
        assert!((compute_goal_progress(&g_man, &[], &[]).percentage - 42.5).abs() < 1e-9);
        g_man.current_value = Some(100.0);
        assert!((compute_goal_progress(&g_man, &[], &[]).percentage - 100.0).abs() < 1e-9);

        let bad_neg_manual = Goal::new(
            "g-neg".into(),
            CreateGoalInput {
                title: "Neg".into(),
                progress_type: Some(GoalProgressType::Manual),
                current_value: Some(-1.0),
                ..Default::default()
            },
            "2026-12-10T00:00:00.000Z".into(),
        );
        assert!(matches!(bad_neg_manual, Err(AppError::Validation(_))));
    }
}

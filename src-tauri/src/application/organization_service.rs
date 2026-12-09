use std::sync::Arc;

use rusqlite::Connection;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::organization::{
    Area, AreaFilter, AreaStatus, CreateAreaInput, CreateGoalInput, CreateMilestoneInput,
    CreateProjectInput, Goal, GoalFilter, GoalWithDetails, Milestone, Project, ProjectFilter,
    ProjectStatus, ProjectWithDetails, UpdateAreaInput, UpdateGoalInput, UpdateMilestoneInput,
    UpdateProjectInput, compute_goal_progress,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, organization_repo, settings_repo};

/// Validates that any newly assigned `area_id`, `project_id`, or `goal_id` refers to
/// an existing, non-deleted, and (for Areas/Projects) non-archived entity.
pub(crate) fn validate_relationship_targets(
    conn: &Connection,
    area_id: Option<&str>,
    project_id: Option<&str>,
    goal_id: Option<&str>,
) -> AppResult<()> {
    if let Some(aid) = area_id {
        let area = organization_repo::get_area(conn, aid, false).map_err(|e| match e {
            AppError::NotFound(_) => {
                AppError::Validation("Referenced area does not exist or is deleted.".into())
            }
            other => other,
        })?;
        if area.status == AreaStatus::Archived {
            return Err(AppError::Validation(
                "Cannot link to an archived area.".into(),
            ));
        }
    }
    if let Some(pid) = project_id {
        let project = organization_repo::get_project(conn, pid, false).map_err(|e| match e {
            AppError::NotFound(_) => {
                AppError::Validation("Referenced project does not exist or is deleted.".into())
            }
            other => other,
        })?;
        if project.status == ProjectStatus::Archived {
            return Err(AppError::Validation(
                "Cannot link to an archived project.".into(),
            ));
        }
    }
    if let Some(gid) = goal_id {
        organization_repo::get_goal(conn, gid, false).map_err(|e| match e {
            AppError::NotFound(_) => {
                AppError::Validation("Referenced goal does not exist or is deleted.".into())
            }
            other => other,
        })?;
    }
    Ok(())
}

/// Application service for Areas, Goals, Milestones, Projects, and `goal_projects` links.
pub struct OrganizationService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl OrganizationService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_activity(
        &self,
        tx: &rusqlite::Transaction<'_>,
        entity_type: ActivityEntityType,
        entity_id: &str,
        event_type: &str,
        old_value: Option<String>,
        new_value: Option<String>,
        occurred_at: &str,
        device_id: &str,
    ) -> AppResult<()> {
        activity_event_repo::insert(
            tx,
            &ActivityEvent {
                id: self.ids.next_id().to_string(),
                entity_type: entity_type.as_str().to_string(),
                entity_id: entity_id.to_string(),
                event_type: event_type.to_string(),
                old_value,
                new_value,
                occurred_at: occurred_at.to_string(),
                device_id: device_id.to_string(),
            },
        )
    }

    // --- Areas ---

    pub fn create_area(&self, input: CreateAreaInput) -> AppResult<Area> {
        let id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let area = Area::new(id, input, now_iso.clone())?;
            organization_repo::insert_area(tx, &area)?;
            self.record_activity(
                tx,
                ActivityEntityType::Area,
                &area.id,
                "created",
                None,
                Some(area.name.clone()),
                &now_iso,
                &device_id,
            )?;
            Ok(area)
        })
    }

    pub fn get_area(&self, id: &str) -> AppResult<Area> {
        self.db
            .read(|tx| organization_repo::get_area(tx, id, false))
    }

    pub fn list_areas(&self, filter: AreaFilter) -> AppResult<Vec<Area>> {
        self.db
            .read(|tx| organization_repo::list_areas(tx, &filter))
    }

    pub fn update_area(&self, input: UpdateAreaInput) -> AppResult<Area> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_area(tx, &input.id, false)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(
                    "Area was modified concurrently.".into(),
                ));
            }
            let expected_version = input.expected_version;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Ok(existing);
            }
            let saved = organization_repo::update_area(tx, &updated, expected_version)?;
            let event_type = if existing.status != saved.status {
                if saved.status == AreaStatus::Archived {
                    "archived"
                } else {
                    "unarchived"
                }
            } else {
                "updated"
            };
            self.record_activity(
                tx,
                ActivityEntityType::Area,
                &saved.id,
                event_type,
                Some(existing.status.as_str().to_string()),
                Some(saved.status.as_str().to_string()),
                &now_iso,
                &device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_area(&self, id: &str, expected_version: i32) -> AppResult<Area> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_area(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Area was modified concurrently.".into(),
                ));
            }
            let deleted = organization_repo::soft_delete_area(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Area,
                &deleted.id,
                "deleted",
                Some(deleted.name.clone()),
                None,
                &now_iso,
                &device_id,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_area(&self, id: &str, expected_version: i32) -> AppResult<Area> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_area(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Area is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Area was modified concurrently.".into(),
                ));
            }
            let restored = organization_repo::restore_area(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Area,
                &restored.id,
                "restored",
                None,
                Some(restored.name.clone()),
                &now_iso,
                &device_id,
            )?;
            Ok(restored)
        })
    }

    // --- Goals ---

    fn build_goal_details(conn: &Connection, goal: Goal) -> AppResult<GoalWithDetails> {
        let milestones = organization_repo::list_milestones_for_goal(conn, &goal.id, false)?;
        let linked_projects = organization_repo::list_projects_for_goal(conn, &goal.id)?;
        let progress = compute_goal_progress(&goal, &milestones, &linked_projects);
        Ok(GoalWithDetails {
            goal,
            progress,
            milestones,
            linked_projects,
        })
    }

    pub fn create_goal(&self, input: CreateGoalInput) -> AppResult<GoalWithDetails> {
        let id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let goal = Goal::new(id, input, now_iso.clone())?;
            validate_relationship_targets(tx, goal.area_id.as_deref(), None, None)?;
            organization_repo::insert_goal(tx, &goal)?;
            self.record_activity(
                tx,
                ActivityEntityType::Goal,
                &goal.id,
                "created",
                None,
                Some(goal.title.clone()),
                &now_iso,
                &device_id,
            )?;
            Self::build_goal_details(tx, goal)
        })
    }

    pub fn get_goal(&self, id: &str) -> AppResult<GoalWithDetails> {
        self.db.read(|tx| {
            let goal = organization_repo::get_goal(tx, id, false)?;
            Self::build_goal_details(tx, goal)
        })
    }

    pub fn list_goals(&self, filter: GoalFilter) -> AppResult<Vec<GoalWithDetails>> {
        self.db.read(|tx| {
            let goals = organization_repo::list_goals(tx, &filter)?;
            let mut out = Vec::with_capacity(goals.len());
            for g in goals {
                out.push(Self::build_goal_details(tx, g)?);
            }
            Ok(out)
        })
    }

    pub fn update_goal(&self, input: UpdateGoalInput) -> AppResult<GoalWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_goal(tx, &input.id, false)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(
                    "Goal was modified concurrently.".into(),
                ));
            }
            let expected_version = input.expected_version;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Self::build_goal_details(tx, existing);
            }
            if updated.area_id != existing.area_id {
                validate_relationship_targets(tx, updated.area_id.as_deref(), None, None)?;
            }
            let saved = organization_repo::update_goal(tx, &updated, expected_version)?;
            let event_type = if existing.status != saved.status {
                saved.status.as_str()
            } else {
                "updated"
            };
            self.record_activity(
                tx,
                ActivityEntityType::Goal,
                &saved.id,
                event_type,
                Some(existing.status.as_str().to_string()),
                Some(saved.status.as_str().to_string()),
                &now_iso,
                &device_id,
            )?;
            Self::build_goal_details(tx, saved)
        })
    }

    pub fn delete_goal(&self, id: &str, expected_version: i32) -> AppResult<Goal> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_goal(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Goal was modified concurrently.".into(),
                ));
            }
            let deleted = organization_repo::soft_delete_goal(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Goal,
                &deleted.id,
                "deleted",
                Some(deleted.title.clone()),
                None,
                &now_iso,
                &device_id,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_goal(&self, id: &str, expected_version: i32) -> AppResult<GoalWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_goal(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Goal is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Goal was modified concurrently.".into(),
                ));
            }
            let restored = organization_repo::restore_goal(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Goal,
                &restored.id,
                "restored",
                None,
                Some(restored.title.clone()),
                &now_iso,
                &device_id,
            )?;
            Self::build_goal_details(tx, restored)
        })
    }

    // --- Milestones ---

    pub fn create_milestone(&self, input: CreateMilestoneInput) -> AppResult<Milestone> {
        let id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            validate_relationship_targets(tx, None, None, Some(&input.goal_id))?;
            let ms = Milestone::new(id, input, now_iso.clone())?;
            organization_repo::insert_milestone(tx, &ms)?;
            self.record_activity(
                tx,
                ActivityEntityType::Milestone,
                &ms.id,
                "created",
                None,
                Some(ms.title.clone()),
                &now_iso,
                &device_id,
            )?;
            Ok(ms)
        })
    }

    pub fn list_milestones_for_goal(
        &self,
        goal_id: &str,
        include_deleted: bool,
    ) -> AppResult<Vec<Milestone>> {
        self.db
            .read(|tx| organization_repo::list_milestones_for_goal(tx, goal_id, include_deleted))
    }

    pub fn update_milestone(&self, input: UpdateMilestoneInput) -> AppResult<Milestone> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_milestone(tx, &input.id, false)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(
                    "Milestone was modified concurrently.".into(),
                ));
            }
            let expected_version = input.expected_version;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Ok(existing);
            }
            let saved = organization_repo::update_milestone(tx, &updated, expected_version)?;
            let event_type = if existing.status != saved.status {
                saved.status.as_str()
            } else {
                "updated"
            };
            self.record_activity(
                tx,
                ActivityEntityType::Milestone,
                &saved.id,
                event_type,
                Some(existing.status.as_str().to_string()),
                Some(saved.status.as_str().to_string()),
                &now_iso,
                &device_id,
            )?;
            Ok(saved)
        })
    }

    pub fn delete_milestone(&self, id: &str, expected_version: i32) -> AppResult<Milestone> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_milestone(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Milestone was modified concurrently.".into(),
                ));
            }
            let deleted =
                organization_repo::soft_delete_milestone(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Milestone,
                &deleted.id,
                "deleted",
                Some(deleted.title.clone()),
                None,
                &now_iso,
                &device_id,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_milestone(&self, id: &str, expected_version: i32) -> AppResult<Milestone> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_milestone(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Milestone is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Milestone was modified concurrently.".into(),
                ));
            }
            // Ensure parent goal exists and is not deleted
            validate_relationship_targets(tx, None, None, Some(&existing.goal_id))?;
            let restored =
                organization_repo::restore_milestone(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Milestone,
                &restored.id,
                "restored",
                None,
                Some(restored.title.clone()),
                &now_iso,
                &device_id,
            )?;
            Ok(restored)
        })
    }

    // --- Projects & goal_projects ---

    fn build_project_details(conn: &Connection, project: Project) -> AppResult<ProjectWithDetails> {
        let linked_goals = organization_repo::list_goals_for_project(conn, &project.id)?;
        Ok(ProjectWithDetails {
            project,
            linked_goals,
        })
    }

    pub fn create_project(&self, input: CreateProjectInput) -> AppResult<ProjectWithDetails> {
        let id = self.ids.next_id().to_string();
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let project = Project::new(id, input, now_iso.clone())?;
            validate_relationship_targets(tx, project.area_id.as_deref(), None, None)?;
            organization_repo::insert_project(tx, &project)?;
            self.record_activity(
                tx,
                ActivityEntityType::Project,
                &project.id,
                "created",
                None,
                Some(project.name.clone()),
                &now_iso,
                &device_id,
            )?;
            Self::build_project_details(tx, project)
        })
    }

    pub fn get_project(&self, id: &str) -> AppResult<ProjectWithDetails> {
        self.db.read(|tx| {
            let project = organization_repo::get_project(tx, id, false)?;
            Self::build_project_details(tx, project)
        })
    }

    pub fn list_projects(&self, filter: ProjectFilter) -> AppResult<Vec<ProjectWithDetails>> {
        self.db.read(|tx| {
            let projects = organization_repo::list_projects(tx, &filter)?;
            let mut out = Vec::with_capacity(projects.len());
            for p in projects {
                out.push(Self::build_project_details(tx, p)?);
            }
            Ok(out)
        })
    }

    pub fn update_project(&self, input: UpdateProjectInput) -> AppResult<ProjectWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_project(tx, &input.id, false)?;
            if existing.version != input.expected_version {
                return Err(AppError::Validation(
                    "Project was modified concurrently.".into(),
                ));
            }
            let expected_version = input.expected_version;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;
            if !existing.has_domain_changes(&updated) {
                return Self::build_project_details(tx, existing);
            }
            if updated.area_id != existing.area_id {
                validate_relationship_targets(tx, updated.area_id.as_deref(), None, None)?;
            }
            let saved = organization_repo::update_project(tx, &updated, expected_version)?;
            let event_type = if existing.status != saved.status {
                saved.status.as_str()
            } else {
                "updated"
            };
            self.record_activity(
                tx,
                ActivityEntityType::Project,
                &saved.id,
                event_type,
                Some(existing.status.as_str().to_string()),
                Some(saved.status.as_str().to_string()),
                &now_iso,
                &device_id,
            )?;
            Self::build_project_details(tx, saved)
        })
    }

    pub fn delete_project(&self, id: &str, expected_version: i32) -> AppResult<Project> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_project(tx, id, false)?;
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Project was modified concurrently.".into(),
                ));
            }
            let deleted =
                organization_repo::soft_delete_project(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Project,
                &deleted.id,
                "deleted",
                Some(deleted.name.clone()),
                None,
                &now_iso,
                &device_id,
            )?;
            Ok(deleted)
        })
    }

    pub fn restore_project(
        &self,
        id: &str,
        expected_version: i32,
    ) -> AppResult<ProjectWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let existing = organization_repo::get_project(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Project is not deleted.".into()));
            }
            if existing.version != expected_version {
                return Err(AppError::Validation(
                    "Project was modified concurrently.".into(),
                ));
            }
            let restored = organization_repo::restore_project(tx, id, expected_version, &now_iso)?;
            self.record_activity(
                tx,
                ActivityEntityType::Project,
                &restored.id,
                "restored",
                None,
                Some(restored.name.clone()),
                &now_iso,
                &device_id,
            )?;
            Self::build_project_details(tx, restored)
        })
    }

    pub fn link_goal_project(&self, goal_id: &str, project_id: &str) -> AppResult<GoalWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            validate_relationship_targets(tx, None, Some(project_id), Some(goal_id))?;
            let inserted = organization_repo::link_goal_project(tx, goal_id, project_id, &now_iso)?;
            if inserted {
                self.record_activity(
                    tx,
                    ActivityEntityType::Goal,
                    goal_id,
                    "linked_project",
                    None,
                    Some(project_id.to_string()),
                    &now_iso,
                    &device_id,
                )?;
                self.record_activity(
                    tx,
                    ActivityEntityType::Project,
                    project_id,
                    "linked_goal",
                    None,
                    Some(goal_id.to_string()),
                    &now_iso,
                    &device_id,
                )?;
            }
            let goal = organization_repo::get_goal(tx, goal_id, false)?;
            Self::build_goal_details(tx, goal)
        })
    }

    pub fn unlink_goal_project(
        &self,
        goal_id: &str,
        project_id: &str,
    ) -> AppResult<GoalWithDetails> {
        self.db.transaction(|tx| {
            let now_iso = self.clock.now_utc_iso();
            let device_id = settings_repo::get(tx)?.device_id;
            let removed = organization_repo::unlink_goal_project(tx, goal_id, project_id)?;
            if removed {
                self.record_activity(
                    tx,
                    ActivityEntityType::Goal,
                    goal_id,
                    "unlinked_project",
                    Some(project_id.to_string()),
                    None,
                    &now_iso,
                    &device_id,
                )?;
                self.record_activity(
                    tx,
                    ActivityEntityType::Project,
                    project_id,
                    "unlinked_goal",
                    Some(goal_id.to_string()),
                    None,
                    &now_iso,
                    &device_id,
                )?;
            }
            let goal = organization_repo::get_goal(tx, goal_id, false)?;
            Self::build_goal_details(tx, goal)
        })
    }

    pub fn list_organization_activity(
        &self,
        entity_type: ActivityEntityType,
        entity_id: &str,
    ) -> AppResult<Vec<ActivityEvent>> {
        self.db
            .read(|tx| activity_event_repo::list_for_entity(tx, entity_type.as_str(), entity_id))
    }
}

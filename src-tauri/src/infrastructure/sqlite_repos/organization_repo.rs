use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::organization::{
    Area, AreaFilter, AreaStatus, Goal, GoalFilter, GoalProgressType, GoalStatus, Milestone,
    MilestoneStatus, Project, ProjectFilter, ProjectStatus,
};
use crate::domain::settings::Priority;
use crate::infrastructure::error_map::map_sqlite_error;

const AREA_COLS: &str = "id, name, description, color, icon, sort_order, status, created_at, updated_at, deleted_at, version";
const GOAL_COLS: &str = "id, area_id, title, description, status, progress_type, target_value, current_value, unit, start_date, target_date, completed_at, created_at, updated_at, deleted_at, version";
const MILESTONE_COLS: &str = "id, goal_id, title, description, status, target_date, completed_at, sort_order, created_at, updated_at, deleted_at, version";
const PROJECT_COLS: &str = "id, area_id, name, description, status, priority, start_date, target_date, completed_at, created_at, updated_at, deleted_at, version";

fn row_to_area(row: &Row<'_>) -> rusqlite::Result<AppResult<Area>> {
    let id: String = row.get(0)?;
    let name: String = row.get(1)?;
    let description: Option<String> = row.get(2)?;
    let color: Option<String> = row.get(3)?;
    let icon: Option<String> = row.get(4)?;
    let sort_order: i32 = row.get(5)?;
    let status_raw: String = row.get(6)?;
    let created_at: String = row.get(7)?;
    let updated_at: String = row.get(8)?;
    let deleted_at: Option<String> = row.get(9)?;
    let version: i32 = row.get(10)?;
    Ok(AreaStatus::from_db(&status_raw).map(|status| Area {
        id,
        name,
        description,
        color,
        icon,
        sort_order,
        status,
        created_at,
        updated_at,
        deleted_at,
        version,
    }))
}

fn row_to_goal(row: &Row<'_>) -> rusqlite::Result<AppResult<Goal>> {
    let id: String = row.get(0)?;
    let area_id: Option<String> = row.get(1)?;
    let title: String = row.get(2)?;
    let description: Option<String> = row.get(3)?;
    let status_raw: String = row.get(4)?;
    let pt_raw: String = row.get(5)?;
    let target_value: Option<f64> = row.get(6)?;
    let current_value: Option<f64> = row.get(7)?;
    let unit: Option<String> = row.get(8)?;
    let start_date: Option<String> = row.get(9)?;
    let target_date: Option<String> = row.get(10)?;
    let completed_at: Option<String> = row.get(11)?;
    let created_at: String = row.get(12)?;
    let updated_at: String = row.get(13)?;
    let deleted_at: Option<String> = row.get(14)?;
    let version: i32 = row.get(15)?;
    Ok((|| {
        Ok(Goal {
            id,
            area_id,
            title,
            description,
            status: GoalStatus::from_db(&status_raw)?,
            progress_type: GoalProgressType::from_db(&pt_raw)?,
            target_value,
            current_value,
            unit,
            start_date,
            target_date,
            completed_at,
            created_at,
            updated_at,
            deleted_at,
            version,
        })
    })())
}

fn row_to_milestone(row: &Row<'_>) -> rusqlite::Result<AppResult<Milestone>> {
    let id: String = row.get(0)?;
    let goal_id: String = row.get(1)?;
    let title: String = row.get(2)?;
    let description: Option<String> = row.get(3)?;
    let status_raw: String = row.get(4)?;
    let target_date: Option<String> = row.get(5)?;
    let completed_at: Option<String> = row.get(6)?;
    let sort_order: i32 = row.get(7)?;
    let created_at: String = row.get(8)?;
    let updated_at: String = row.get(9)?;
    let deleted_at: Option<String> = row.get(10)?;
    let version: i32 = row.get(11)?;
    Ok(
        MilestoneStatus::from_db(&status_raw).map(|status| Milestone {
            id,
            goal_id,
            title,
            description,
            status,
            target_date,
            completed_at,
            sort_order,
            created_at,
            updated_at,
            deleted_at,
            version,
        }),
    )
}

fn row_to_project(row: &Row<'_>) -> rusqlite::Result<AppResult<Project>> {
    let id: String = row.get(0)?;
    let area_id: Option<String> = row.get(1)?;
    let name: String = row.get(2)?;
    let description: Option<String> = row.get(3)?;
    let status_raw: String = row.get(4)?;
    let prio_raw: String = row.get(5)?;
    let start_date: Option<String> = row.get(6)?;
    let target_date: Option<String> = row.get(7)?;
    let completed_at: Option<String> = row.get(8)?;
    let created_at: String = row.get(9)?;
    let updated_at: String = row.get(10)?;
    let deleted_at: Option<String> = row.get(11)?;
    let version: i32 = row.get(12)?;
    Ok((|| {
        Ok(Project {
            id,
            area_id,
            name,
            description,
            status: ProjectStatus::from_db(&status_raw)?,
            priority: Priority::from_db(&prio_raw)?,
            start_date,
            target_date,
            completed_at,
            created_at,
            updated_at,
            deleted_at,
            version,
        })
    })())
}

// --- Areas ---

pub fn insert_area(tx: &Transaction<'_>, area: &Area) -> AppResult<()> {
    tx.execute(
        "INSERT INTO areas (
            id, name, description, color, icon, sort_order, status,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            area.id,
            area.name,
            area.description,
            area.color,
            area.icon,
            area.sort_order,
            area.status.as_str(),
            area.created_at,
            area.updated_at,
            area.deleted_at,
            area.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn get_area(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Area> {
    let sql = if include_deleted {
        format!("SELECT {AREA_COLS} FROM areas WHERE id = ?1")
    } else {
        format!("SELECT {AREA_COLS} FROM areas WHERE id = ?1 AND deleted_at IS NULL")
    };
    let row = conn
        .query_row(&sql, params![id], row_to_area)
        .optional()
        .map_err(map_sqlite_error)?;
    match row {
        Some(res) => res,
        None => Err(AppError::NotFound("Area not found.".into())),
    }
}

pub fn list_areas(conn: &Connection, filter: &AreaFilter) -> AppResult<Vec<Area>> {
    let mut sql = format!("SELECT {AREA_COLS} FROM areas WHERE 1=1");
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if !filter.include_deleted.unwrap_or(false) {
        sql.push_str(" AND deleted_at IS NULL");
    }
    if let Some(status) = filter.status {
        values.push(status.as_str().to_string().into());
        sql.push_str(&format!(" AND status = ?{}", values.len()));
    }
    sql.push_str(" ORDER BY sort_order ASC, name ASC, id ASC");
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(values), row_to_area)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_area(tx: &Transaction<'_>, area: &Area, expected_version: i32) -> AppResult<Area> {
    let affected = tx
        .execute(
            "UPDATE areas
             SET name = ?1, description = ?2, color = ?3, icon = ?4,
                 sort_order = ?5, status = ?6, updated_at = ?7, version = version + 1
             WHERE id = ?8 AND deleted_at IS NULL AND version = ?9",
            params![
                area.name,
                area.description,
                area.color,
                area.icon,
                area.sort_order,
                area.status.as_str(),
                area.updated_at,
                area.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Area not found or modified concurrently.".into(),
        ));
    }
    get_area(tx, &area.id, true)
}

pub fn soft_delete_area(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Area> {
    let affected = tx
        .execute(
            "UPDATE areas
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Area not found, already deleted, or modified concurrently.".into(),
        ));
    }
    get_area(tx, id, true)
}

pub fn restore_area(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Area> {
    let affected = tx
        .execute(
            "UPDATE areas
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Area not found, not deleted, or modified concurrently.".into(),
        ));
    }
    get_area(tx, id, false)
}

// --- Goals ---

pub fn insert_goal(tx: &Transaction<'_>, goal: &Goal) -> AppResult<()> {
    tx.execute(
        "INSERT INTO goals (
            id, area_id, title, description, status, progress_type,
            target_value, current_value, unit, start_date, target_date,
            completed_at, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            goal.id,
            goal.area_id,
            goal.title,
            goal.description,
            goal.status.as_str(),
            goal.progress_type.as_str(),
            goal.target_value,
            goal.current_value,
            goal.unit,
            goal.start_date,
            goal.target_date,
            goal.completed_at,
            goal.created_at,
            goal.updated_at,
            goal.deleted_at,
            goal.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn get_goal(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Goal> {
    let sql = if include_deleted {
        format!("SELECT {GOAL_COLS} FROM goals WHERE id = ?1")
    } else {
        format!("SELECT {GOAL_COLS} FROM goals WHERE id = ?1 AND deleted_at IS NULL")
    };
    let row = conn
        .query_row(&sql, params![id], row_to_goal)
        .optional()
        .map_err(map_sqlite_error)?;
    match row {
        Some(res) => res,
        None => Err(AppError::NotFound("Goal not found.".into())),
    }
}

pub fn list_goals(conn: &Connection, filter: &GoalFilter) -> AppResult<Vec<Goal>> {
    let mut sql = format!("SELECT {GOAL_COLS} FROM goals WHERE 1=1");
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if !filter.include_deleted.unwrap_or(false) {
        sql.push_str(" AND deleted_at IS NULL");
    }
    if let Some(area_id) = &filter.area_id {
        values.push(area_id.clone().into());
        sql.push_str(&format!(" AND area_id = ?{}", values.len()));
    }
    if let Some(status) = filter.status {
        values.push(status.as_str().to_string().into());
        sql.push_str(&format!(" AND status = ?{}", values.len()));
    }
    sql.push_str(" ORDER BY created_at DESC, id ASC");
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(values), row_to_goal)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_goal(tx: &Transaction<'_>, goal: &Goal, expected_version: i32) -> AppResult<Goal> {
    let affected = tx
        .execute(
            "UPDATE goals
             SET area_id = ?1, title = ?2, description = ?3, status = ?4,
                 progress_type = ?5, target_value = ?6, current_value = ?7, unit = ?8,
                 start_date = ?9, target_date = ?10, completed_at = ?11,
                 updated_at = ?12, version = version + 1
             WHERE id = ?13 AND deleted_at IS NULL AND version = ?14",
            params![
                goal.area_id,
                goal.title,
                goal.description,
                goal.status.as_str(),
                goal.progress_type.as_str(),
                goal.target_value,
                goal.current_value,
                goal.unit,
                goal.start_date,
                goal.target_date,
                goal.completed_at,
                goal.updated_at,
                goal.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Goal not found or modified concurrently.".into(),
        ));
    }
    get_goal(tx, &goal.id, true)
}

pub fn soft_delete_goal(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Goal> {
    let affected = tx
        .execute(
            "UPDATE goals
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Goal not found, already deleted, or modified concurrently.".into(),
        ));
    }
    get_goal(tx, id, true)
}

pub fn restore_goal(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Goal> {
    let affected = tx
        .execute(
            "UPDATE goals
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Goal not found, not deleted, or modified concurrently.".into(),
        ));
    }
    get_goal(tx, id, false)
}

// --- Milestones ---

pub fn insert_milestone(tx: &Transaction<'_>, ms: &Milestone) -> AppResult<()> {
    tx.execute(
        "INSERT INTO milestones (
            id, goal_id, title, description, status, target_date,
            completed_at, sort_order, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            ms.id,
            ms.goal_id,
            ms.title,
            ms.description,
            ms.status.as_str(),
            ms.target_date,
            ms.completed_at,
            ms.sort_order,
            ms.created_at,
            ms.updated_at,
            ms.deleted_at,
            ms.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn get_milestone(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Milestone> {
    let sql = if include_deleted {
        format!("SELECT {MILESTONE_COLS} FROM milestones WHERE id = ?1")
    } else {
        format!("SELECT {MILESTONE_COLS} FROM milestones WHERE id = ?1 AND deleted_at IS NULL")
    };
    let row = conn
        .query_row(&sql, params![id], row_to_milestone)
        .optional()
        .map_err(map_sqlite_error)?;
    match row {
        Some(res) => res,
        None => Err(AppError::NotFound("Milestone not found.".into())),
    }
}

pub fn list_milestones_for_goal(
    conn: &Connection,
    goal_id: &str,
    include_deleted: bool,
) -> AppResult<Vec<Milestone>> {
    let sql = if include_deleted {
        format!(
            "SELECT {MILESTONE_COLS} FROM milestones WHERE goal_id = ?1
             ORDER BY sort_order ASC, created_at ASC, id ASC"
        )
    } else {
        format!(
            "SELECT {MILESTONE_COLS} FROM milestones WHERE goal_id = ?1 AND deleted_at IS NULL
             ORDER BY sort_order ASC, created_at ASC, id ASC"
        )
    };
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![goal_id], row_to_milestone)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_milestone(
    tx: &Transaction<'_>,
    ms: &Milestone,
    expected_version: i32,
) -> AppResult<Milestone> {
    let affected = tx
        .execute(
            "UPDATE milestones
             SET title = ?1, description = ?2, status = ?3, target_date = ?4,
                 completed_at = ?5, sort_order = ?6, updated_at = ?7, version = version + 1
             WHERE id = ?8 AND deleted_at IS NULL AND version = ?9",
            params![
                ms.title,
                ms.description,
                ms.status.as_str(),
                ms.target_date,
                ms.completed_at,
                ms.sort_order,
                ms.updated_at,
                ms.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Milestone not found or modified concurrently.".into(),
        ));
    }
    get_milestone(tx, &ms.id, true)
}

pub fn soft_delete_milestone(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Milestone> {
    let affected = tx
        .execute(
            "UPDATE milestones
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Milestone not found, already deleted, or modified concurrently.".into(),
        ));
    }
    get_milestone(tx, id, true)
}

pub fn restore_milestone(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Milestone> {
    let affected = tx
        .execute(
            "UPDATE milestones
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Milestone not found, not deleted, or modified concurrently.".into(),
        ));
    }
    get_milestone(tx, id, false)
}

// --- Projects ---

pub fn insert_project(tx: &Transaction<'_>, project: &Project) -> AppResult<()> {
    tx.execute(
        "INSERT INTO projects (
            id, area_id, name, description, status, priority,
            start_date, target_date, completed_at, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            project.id,
            project.area_id,
            project.name,
            project.description,
            project.status.as_str(),
            project.priority.as_str(),
            project.start_date,
            project.target_date,
            project.completed_at,
            project.created_at,
            project.updated_at,
            project.deleted_at,
            project.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn get_project(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Project> {
    let sql = if include_deleted {
        format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?1")
    } else {
        format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?1 AND deleted_at IS NULL")
    };
    let row = conn
        .query_row(&sql, params![id], row_to_project)
        .optional()
        .map_err(map_sqlite_error)?;
    match row {
        Some(res) => res,
        None => Err(AppError::NotFound("Project not found.".into())),
    }
}

pub fn list_projects(conn: &Connection, filter: &ProjectFilter) -> AppResult<Vec<Project>> {
    let mut sql = format!("SELECT {PROJECT_COLS} FROM projects WHERE 1=1");
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if !filter.include_deleted.unwrap_or(false) {
        sql.push_str(" AND deleted_at IS NULL");
    }
    if let Some(area_id) = &filter.area_id {
        values.push(area_id.clone().into());
        sql.push_str(&format!(" AND area_id = ?{}", values.len()));
    }
    if let Some(status) = filter.status {
        values.push(status.as_str().to_string().into());
        sql.push_str(&format!(" AND status = ?{}", values.len()));
    }
    sql.push_str(" ORDER BY created_at DESC, id ASC");
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(values), row_to_project)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_project(
    tx: &Transaction<'_>,
    project: &Project,
    expected_version: i32,
) -> AppResult<Project> {
    let affected = tx
        .execute(
            "UPDATE projects
             SET area_id = ?1, name = ?2, description = ?3, status = ?4,
                 priority = ?5, start_date = ?6, target_date = ?7, completed_at = ?8,
                 updated_at = ?9, version = version + 1
             WHERE id = ?10 AND deleted_at IS NULL AND version = ?11",
            params![
                project.area_id,
                project.name,
                project.description,
                project.status.as_str(),
                project.priority.as_str(),
                project.start_date,
                project.target_date,
                project.completed_at,
                project.updated_at,
                project.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Project not found or modified concurrently.".into(),
        ));
    }
    get_project(tx, &project.id, true)
}

pub fn soft_delete_project(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Project> {
    let affected = tx
        .execute(
            "UPDATE projects
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Project not found, already deleted, or modified concurrently.".into(),
        ));
    }
    get_project(tx, id, true)
}

pub fn restore_project(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Project> {
    let affected = tx
        .execute(
            "UPDATE projects
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Project not found, not deleted, or modified concurrently.".into(),
        ));
    }
    get_project(tx, id, false)
}

// --- Goal-Project Links ---

/// Inserts a `(goal_id, project_id)` link idempotently. Returns `true` if a new row was inserted.
pub fn link_goal_project(
    tx: &Transaction<'_>,
    goal_id: &str,
    project_id: &str,
    now_iso: &str,
) -> AppResult<bool> {
    let affected = tx
        .execute(
            "INSERT OR IGNORE INTO goal_projects (goal_id, project_id, created_at)
             VALUES (?1, ?2, ?3)",
            params![goal_id, project_id, now_iso],
        )
        .map_err(map_sqlite_error)?;
    Ok(affected > 0)
}

/// Removes a `(goal_id, project_id)` link idempotently. Returns `true` if a row was removed.
pub fn unlink_goal_project(
    tx: &Transaction<'_>,
    goal_id: &str,
    project_id: &str,
) -> AppResult<bool> {
    let affected = tx
        .execute(
            "DELETE FROM goal_projects WHERE goal_id = ?1 AND project_id = ?2",
            params![goal_id, project_id],
        )
        .map_err(map_sqlite_error)?;
    Ok(affected > 0)
}

pub fn list_projects_for_goal(conn: &Connection, goal_id: &str) -> AppResult<Vec<Project>> {
    let sql = format!(
        "SELECT {} FROM projects p
         INNER JOIN goal_projects gp ON gp.project_id = p.id
         WHERE gp.goal_id = ?1 AND p.deleted_at IS NULL
         ORDER BY p.created_at DESC, p.id ASC",
        PROJECT_COLS
            .split(", ")
            .map(|c| format!("p.{c}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![goal_id], row_to_project)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn list_goals_for_project(conn: &Connection, project_id: &str) -> AppResult<Vec<Goal>> {
    let sql = format!(
        "SELECT {} FROM goals g
         INNER JOIN goal_projects gp ON gp.goal_id = g.id
         WHERE gp.project_id = ?1 AND g.deleted_at IS NULL
         ORDER BY g.created_at DESC, g.id ASC",
        GOAL_COLS
            .split(", ")
            .map(|c| format!("g.{c}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![project_id], row_to_goal)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

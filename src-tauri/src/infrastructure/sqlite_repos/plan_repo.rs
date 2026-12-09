use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter, types::Value};

use crate::domain::error::{AppError, AppResult};
use crate::domain::plan::{
    EnrollmentStatus, Plan, PlanDay, PlanDaySession, PlanEnrollment, PlanEnrollmentSummary,
    PlanExecutionResource, PlanFilter, PlanResourceType, PlanStatus, PlanTask, PlanTaskResource,
    SessionKind, SessionStatus,
};
use crate::domain::settings::{Priority, RolloverPolicy};
use crate::domain::task::{TaskExecution, TaskSource, TaskStatus};
use crate::infrastructure::error_map::map_sqlite_error;

fn map_plan_row(row: &Row<'_>) -> rusqlite::Result<Plan> {
    let status_raw: String = row.get(6)?;
    let status = PlanStatus::from_db(&status_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(Plan {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        area_id: row.get(3)?,
        project_id: row.get(4)?,
        goal_id: row.get(5)?,
        status,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        deleted_at: row.get(9)?,
        version: row.get(10)?,
    })
}

fn map_plan_day_row(row: &Row<'_>) -> rusqlite::Result<PlanDay> {
    Ok(PlanDay {
        id: row.get(0)?,
        plan_id: row.get(1)?,
        day_number: row.get(2)?,
        title: row.get(3)?,
        description: row.get(4)?,
        phase_title: row.get(5)?,
        phase_order: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        deleted_at: row.get(9)?,
        version: row.get(10)?,
    })
}

fn map_plan_task_row(row: &Row<'_>) -> rusqlite::Result<PlanTask> {
    let priority_raw: String = row.get(4)?;
    let priority = Priority::from_db(&priority_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(PlanTask {
        id: row.get(0)?,
        plan_day_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        priority,
        planned_start: row.get(5)?,
        planned_end: row.get(6)?,
        estimated_minutes: row.get(7)?,
        notes: row.get(8)?,
        sort_order: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        deleted_at: row.get(12)?,
        version: row.get(13)?,
    })
}

fn map_resource_row(row: &Row<'_>) -> rusqlite::Result<PlanTaskResource> {
    let rt_raw: String = row.get(4)?;
    let resource_type = PlanResourceType::from_db(&rt_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(PlanTaskResource {
        id: row.get(0)?,
        plan_task_id: row.get(1)?,
        title: row.get(2)?,
        url: row.get(3)?,
        resource_type,
        notes: row.get(5)?,
        sort_order: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        deleted_at: row.get(9)?,
        version: row.get(10)?,
    })
}

pub fn insert_plan(conn: &Connection, plan: &Plan) -> AppResult<Plan> {
    conn.execute(
        "INSERT INTO plans (
            id, title, description, area_id, project_id, goal_id, status,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            plan.id,
            plan.title,
            plan.description,
            plan.area_id,
            plan.project_id,
            plan.goal_id,
            plan.status.as_str(),
            plan.created_at,
            plan.updated_at,
            plan.deleted_at,
            plan.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_plan(conn, &plan.id, true)
}

pub fn get_plan(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Plan> {
    let sql = if include_deleted {
        "SELECT id, title, description, area_id, project_id, goal_id, status,
                created_at, updated_at, deleted_at, version
         FROM plans WHERE id = ?1"
    } else {
        "SELECT id, title, description, area_id, project_id, goal_id, status,
                created_at, updated_at, deleted_at, version
         FROM plans WHERE id = ?1 AND deleted_at IS NULL"
    };
    conn.query_row(sql, params![id], map_plan_row)
        .optional()
        .map_err(map_sqlite_error)?
        .ok_or_else(|| AppError::NotFound(format!("Plan '{id}' not found")))
}

pub fn list_plans(conn: &Connection, filter: &PlanFilter) -> AppResult<Vec<Plan>> {
    let mut clauses = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL".to_string());
    }
    if let Some(status) = filter.status {
        values.push(Value::Text(status.as_str().to_string()));
        clauses.push(format!("status = ?{}", values.len()));
    }
    if let Some(area_id) = &filter.area_id {
        values.push(Value::Text(area_id.clone()));
        clauses.push(format!("area_id = ?{}", values.len()));
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
        "SELECT id, title, description, area_id, project_id, goal_id, status,
                created_at, updated_at, deleted_at, version
         FROM plans
         {where_sql}
         ORDER BY created_at DESC, id DESC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params_from_iter(values), map_plan_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn update_plan(conn: &Connection, expected_version: i32, plan: &Plan) -> AppResult<Plan> {
    let changed = conn
        .execute(
            "UPDATE plans
             SET title = ?1, description = ?2, area_id = ?3, project_id = ?4, goal_id = ?5,
                 status = ?6, updated_at = ?7, version = ?8
             WHERE id = ?9 AND version = ?10 AND deleted_at IS NULL",
            params![
                plan.title,
                plan.description,
                plan.area_id,
                plan.project_id,
                plan.goal_id,
                plan.status.as_str(),
                plan.updated_at,
                plan.version,
                plan.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan '{}' was modified or deleted concurrently",
            plan.id
        )));
    }
    get_plan(conn, &plan.id, false)
}

pub fn has_live_enrollment(conn: &Connection, plan_id: &str) -> AppResult<bool> {
    let exists: i32 = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM plan_enrollments
                WHERE plan_id = ?1 AND status IN ('active', 'paused') AND deleted_at IS NULL
            )",
            params![plan_id],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(exists != 0)
}

pub fn soft_delete_plan(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Plan> {
    let changed = conn
        .execute(
            "UPDATE plans
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan '{id}' was modified or already deleted"
        )));
    }
    get_plan(conn, id, true)
}

pub fn restore_plan(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<Plan> {
    let changed = conn
        .execute(
            "UPDATE plans
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NOT NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan '{id}' was modified or is not deleted"
        )));
    }
    get_plan(conn, id, false)
}

pub fn next_day_number(conn: &Connection, plan_id: &str) -> AppResult<i32> {
    conn.query_row(
        "SELECT COALESCE(MAX(day_number), 0) + 1
         FROM plan_days
         WHERE plan_id = ?1 AND deleted_at IS NULL",
        params![plan_id],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

pub fn insert_plan_day(conn: &Connection, day: &PlanDay) -> AppResult<PlanDay> {
    conn.execute(
        "INSERT INTO plan_days (
            id, plan_id, day_number, title, description, phase_title, phase_order,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            day.id,
            day.plan_id,
            day.day_number,
            day.title,
            day.description,
            day.phase_title,
            day.phase_order,
            day.created_at,
            day.updated_at,
            day.deleted_at,
            day.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_plan_day(conn, &day.id, true)
}

pub fn get_plan_day(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<PlanDay> {
    let sql = if include_deleted {
        "SELECT id, plan_id, day_number, title, description, phase_title, phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_days WHERE id = ?1"
    } else {
        "SELECT id, plan_id, day_number, title, description, phase_title, phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_days WHERE id = ?1 AND deleted_at IS NULL"
    };
    conn.query_row(sql, params![id], map_plan_day_row)
        .optional()
        .map_err(map_sqlite_error)?
        .ok_or_else(|| AppError::NotFound(format!("Plan day '{id}' not found")))
}

pub fn list_plan_days(
    conn: &Connection,
    plan_id: &str,
    include_deleted: bool,
) -> AppResult<Vec<PlanDay>> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        "AND deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT id, plan_id, day_number, title, description, phase_title, phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_days
         WHERE plan_id = ?1 {deleted_clause}
         ORDER BY day_number ASC, created_at ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![plan_id], map_plan_day_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn update_plan_day(
    conn: &Connection,
    expected_version: i32,
    day: &PlanDay,
) -> AppResult<PlanDay> {
    let changed = conn
        .execute(
            "UPDATE plan_days
             SET day_number = ?1, title = ?2, description = ?3, phase_title = ?4,
                 phase_order = ?5, updated_at = ?6, version = ?7
             WHERE id = ?8 AND version = ?9 AND deleted_at IS NULL",
            params![
                day.day_number,
                day.title,
                day.description,
                day.phase_title,
                day.phase_order,
                day.updated_at,
                day.version,
                day.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan day '{}' was modified or deleted concurrently",
            day.id
        )));
    }
    get_plan_day(conn, &day.id, false)
}

pub fn soft_delete_plan_day(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanDay> {
    let changed = conn
        .execute(
            "UPDATE plan_days
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan day '{id}' was modified or already deleted"
        )));
    }
    get_plan_day(conn, id, true)
}

pub fn restore_plan_day(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanDay> {
    let changed = conn
        .execute(
            "UPDATE plan_days
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NOT NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan day '{id}' was modified or is not deleted"
        )));
    }
    get_plan_day(conn, id, false)
}

/// Atomically renumbers active `plan_days` for `plan_id` to `1..=N` using a two-phase offset
/// above `MAX(day_number)` to satisfy `CHECK (day_number >= 1)` and `ux_plan_days_plan_day_number`.
pub fn reorder_plan_days(
    conn: &Connection,
    plan_id: &str,
    ordered_day_ids: &[String],
    now_iso: &str,
) -> AppResult<Vec<PlanDay>> {
    let active_days = list_plan_days(conn, plan_id, false)?;
    let expected_ids: HashSet<&str> = active_days.iter().map(|d| d.id.as_str()).collect();
    let provided_ids: HashSet<&str> = ordered_day_ids.iter().map(String::as_str).collect();

    if ordered_day_ids.len() != active_days.len() || provided_ids != expected_ids {
        return Err(AppError::Validation(
            "ordered_day_ids must contain every active plan day exactly once".into(),
        ));
    }

    let max_day: i32 = active_days.iter().map(|d| d.day_number).max().unwrap_or(0);
    let offset = max_day + ordered_day_ids.len() as i32 + 100;

    for (idx, day_id) in ordered_day_ids.iter().enumerate() {
        conn.execute(
            "UPDATE plan_days SET day_number = ?1 WHERE id = ?2 AND plan_id = ?3 AND deleted_at IS NULL",
            params![offset + idx as i32 + 1, day_id, plan_id],
        )
        .map_err(map_sqlite_error)?;
    }

    for (idx, day_id) in ordered_day_ids.iter().enumerate() {
        conn.execute(
            "UPDATE plan_days
             SET day_number = ?1, updated_at = ?2, version = version + 1
             WHERE id = ?3 AND plan_id = ?4 AND deleted_at IS NULL",
            params![idx as i32 + 1, now_iso, day_id, plan_id],
        )
        .map_err(map_sqlite_error)?;
    }

    list_plan_days(conn, plan_id, false)
}

pub fn next_task_sort_order(conn: &Connection, plan_day_id: &str) -> AppResult<i32> {
    conn.query_row(
        "SELECT COALESCE(MAX(sort_order) + 1, 0)
         FROM plan_tasks
         WHERE plan_day_id = ?1 AND deleted_at IS NULL",
        params![plan_day_id],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

pub fn insert_plan_task(conn: &Connection, task: &PlanTask) -> AppResult<PlanTask> {
    conn.execute(
        "INSERT INTO plan_tasks (
            id, plan_day_id, title, description, priority, planned_start, planned_end,
            estimated_minutes, notes, sort_order, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            task.id,
            task.plan_day_id,
            task.title,
            task.description,
            task.priority.as_str(),
            task.planned_start,
            task.planned_end,
            task.estimated_minutes,
            task.notes,
            task.sort_order,
            task.created_at,
            task.updated_at,
            task.deleted_at,
            task.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_plan_task(conn, &task.id, true)
}

pub fn get_plan_task(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<PlanTask> {
    let sql = if include_deleted {
        "SELECT id, plan_day_id, title, description, priority, planned_start, planned_end,
                estimated_minutes, notes, sort_order, created_at, updated_at, deleted_at, version
         FROM plan_tasks WHERE id = ?1"
    } else {
        "SELECT id, plan_day_id, title, description, priority, planned_start, planned_end,
                estimated_minutes, notes, sort_order, created_at, updated_at, deleted_at, version
         FROM plan_tasks WHERE id = ?1 AND deleted_at IS NULL"
    };
    conn.query_row(sql, params![id], map_plan_task_row)
        .optional()
        .map_err(map_sqlite_error)?
        .ok_or_else(|| AppError::NotFound(format!("Plan task '{id}' not found")))
}

pub fn list_plan_tasks(
    conn: &Connection,
    plan_day_id: &str,
    include_deleted: bool,
) -> AppResult<Vec<PlanTask>> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        "AND deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT id, plan_day_id, title, description, priority, planned_start, planned_end,
                estimated_minutes, notes, sort_order, created_at, updated_at, deleted_at, version
         FROM plan_tasks
         WHERE plan_day_id = ?1 {deleted_clause}
         ORDER BY sort_order ASC, created_at ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![plan_day_id], map_plan_task_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn update_plan_task(
    conn: &Connection,
    expected_version: i32,
    task: &PlanTask,
) -> AppResult<PlanTask> {
    let changed = conn
        .execute(
            "UPDATE plan_tasks
             SET title = ?1, description = ?2, priority = ?3, planned_start = ?4,
                 planned_end = ?5, estimated_minutes = ?6, notes = ?7, sort_order = ?8,
                 updated_at = ?9, version = ?10
             WHERE id = ?11 AND version = ?12 AND deleted_at IS NULL",
            params![
                task.title,
                task.description,
                task.priority.as_str(),
                task.planned_start,
                task.planned_end,
                task.estimated_minutes,
                task.notes,
                task.sort_order,
                task.updated_at,
                task.version,
                task.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task '{}' was modified or deleted concurrently",
            task.id
        )));
    }
    get_plan_task(conn, &task.id, false)
}

pub fn soft_delete_plan_task(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanTask> {
    let changed = conn
        .execute(
            "UPDATE plan_tasks
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task '{id}' was modified or already deleted"
        )));
    }
    get_plan_task(conn, id, true)
}

pub fn restore_plan_task(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanTask> {
    let changed = conn
        .execute(
            "UPDATE plan_tasks
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NOT NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task '{id}' was modified or is not deleted"
        )));
    }
    get_plan_task(conn, id, false)
}

pub fn reorder_plan_tasks(
    conn: &Connection,
    plan_day_id: &str,
    ordered_task_ids: &[String],
    now_iso: &str,
) -> AppResult<Vec<PlanTask>> {
    let active = list_plan_tasks(conn, plan_day_id, false)?;
    let expected_ids: HashSet<&str> = active.iter().map(|t| t.id.as_str()).collect();
    let provided_ids: HashSet<&str> = ordered_task_ids.iter().map(String::as_str).collect();

    if ordered_task_ids.len() != active.len() || provided_ids != expected_ids {
        return Err(AppError::Validation(
            "ordered_task_ids must contain every active plan task in the day exactly once".into(),
        ));
    }

    for (idx, task_id) in ordered_task_ids.iter().enumerate() {
        conn.execute(
            "UPDATE plan_tasks
             SET sort_order = ?1, updated_at = ?2, version = version + 1
             WHERE id = ?3 AND plan_day_id = ?4 AND deleted_at IS NULL",
            params![idx as i32, now_iso, task_id, plan_day_id],
        )
        .map_err(map_sqlite_error)?;
    }

    list_plan_tasks(conn, plan_day_id, false)
}

pub fn next_resource_sort_order(conn: &Connection, plan_task_id: &str) -> AppResult<i32> {
    conn.query_row(
        "SELECT COALESCE(MAX(sort_order) + 1, 0)
         FROM plan_task_resources
         WHERE plan_task_id = ?1 AND deleted_at IS NULL",
        params![plan_task_id],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

pub fn insert_resource(conn: &Connection, res: &PlanTaskResource) -> AppResult<PlanTaskResource> {
    conn.execute(
        "INSERT INTO plan_task_resources (
            id, plan_task_id, title, url, resource_type, notes, sort_order,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            res.id,
            res.plan_task_id,
            res.title,
            res.url,
            res.resource_type.as_str(),
            res.notes,
            res.sort_order,
            res.created_at,
            res.updated_at,
            res.deleted_at,
            res.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_resource(conn, &res.id, true)
}

pub fn get_resource(
    conn: &Connection,
    id: &str,
    include_deleted: bool,
) -> AppResult<PlanTaskResource> {
    let sql = if include_deleted {
        "SELECT id, plan_task_id, title, url, resource_type, notes, sort_order,
                created_at, updated_at, deleted_at, version
         FROM plan_task_resources WHERE id = ?1"
    } else {
        "SELECT id, plan_task_id, title, url, resource_type, notes, sort_order,
                created_at, updated_at, deleted_at, version
         FROM plan_task_resources WHERE id = ?1 AND deleted_at IS NULL"
    };
    conn.query_row(sql, params![id], map_resource_row)
        .optional()
        .map_err(map_sqlite_error)?
        .ok_or_else(|| AppError::NotFound(format!("Plan task resource '{id}' not found")))
}

pub fn list_resources(
    conn: &Connection,
    plan_task_id: &str,
    include_deleted: bool,
) -> AppResult<Vec<PlanTaskResource>> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        "AND deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT id, plan_task_id, title, url, resource_type, notes, sort_order,
                created_at, updated_at, deleted_at, version
         FROM plan_task_resources
         WHERE plan_task_id = ?1 {deleted_clause}
         ORDER BY sort_order ASC, created_at ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![plan_task_id], map_resource_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn update_resource(
    conn: &Connection,
    expected_version: i32,
    res: &PlanTaskResource,
) -> AppResult<PlanTaskResource> {
    let changed = conn
        .execute(
            "UPDATE plan_task_resources
             SET title = ?1, url = ?2, resource_type = ?3, notes = ?4, sort_order = ?5,
                 updated_at = ?6, version = ?7
             WHERE id = ?8 AND version = ?9 AND deleted_at IS NULL",
            params![
                res.title,
                res.url,
                res.resource_type.as_str(),
                res.notes,
                res.sort_order,
                res.updated_at,
                res.version,
                res.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task resource '{}' was modified or deleted concurrently",
            res.id
        )));
    }
    get_resource(conn, &res.id, false)
}

pub fn soft_delete_resource(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanTaskResource> {
    let changed = conn
        .execute(
            "UPDATE plan_task_resources
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task resource '{id}' was modified or already deleted"
        )));
    }
    get_resource(conn, id, true)
}

pub fn restore_resource(
    conn: &Connection,
    id: &str,
    expected_version: i32,
    now_iso: &str,
) -> AppResult<PlanTaskResource> {
    let changed = conn
        .execute(
            "UPDATE plan_task_resources
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND version = ?3 AND deleted_at IS NOT NULL",
            params![now_iso, id, expected_version],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan task resource '{id}' was modified or is not deleted"
        )));
    }
    get_resource(conn, id, false)
}

pub fn reorder_resources(
    conn: &Connection,
    plan_task_id: &str,
    ordered_resource_ids: &[String],
    now_iso: &str,
) -> AppResult<Vec<PlanTaskResource>> {
    let active = list_resources(conn, plan_task_id, false)?;
    let expected_ids: HashSet<&str> = active.iter().map(|r| r.id.as_str()).collect();
    let provided_ids: HashSet<&str> = ordered_resource_ids.iter().map(String::as_str).collect();

    if ordered_resource_ids.len() != active.len() || provided_ids != expected_ids {
        return Err(AppError::Validation(
            "ordered_resource_ids must contain every active resource on the task exactly once"
                .into(),
        ));
    }

    for (idx, resource_id) in ordered_resource_ids.iter().enumerate() {
        conn.execute(
            "UPDATE plan_task_resources
             SET sort_order = ?1, updated_at = ?2, version = version + 1
             WHERE id = ?3 AND plan_task_id = ?4 AND deleted_at IS NULL",
            params![idx as i32, now_iso, resource_id, plan_task_id],
        )
        .map_err(map_sqlite_error)?;
    }

    list_resources(conn, plan_task_id, false)
}

// --- Phase 3: Enrollments, Sessions & Execution Snapshots ---

fn map_enrollment_row(row: &Row<'_>) -> rusqlite::Result<PlanEnrollment> {
    let status_raw: String = row.get(2)?;
    let status = EnrollmentStatus::from_db(&status_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            2,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(PlanEnrollment {
        id: row.get(0)?,
        plan_id: row.get(1)?,
        status,
        current_day_number: row.get(3)?,
        started_at: row.get(4)?,
        paused_at: row.get(5)?,
        completed_at: row.get(6)?,
        abandoned_at: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        deleted_at: row.get(10)?,
        version: row.get(11)?,
    })
}

fn map_session_row(row: &Row<'_>) -> rusqlite::Result<PlanDaySession> {
    let status_raw: String = row.get(5)?;
    let status = SessionStatus::from_db(&status_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            5,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    let kind_raw: String = row.get(6)?;
    let session_kind = SessionKind::from_db(&kind_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(PlanDaySession {
        id: row.get(0)?,
        plan_id: row.get(1)?,
        enrollment_id: row.get(2)?,
        plan_day_id: row.get(3)?,
        day_number: row.get(4)?,
        status,
        session_kind,
        opened_date: row.get(7)?,
        closed_at: row.get(8)?,
        notes: row.get(9)?,
        snapshot_plan_title: row.get(10)?,
        snapshot_day_title: row.get(11)?,
        snapshot_phase_title: row.get(12)?,
        snapshot_phase_order: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
        deleted_at: row.get(16)?,
        version: row.get(17)?,
    })
}

fn map_execution_resource_row(row: &Row<'_>) -> rusqlite::Result<PlanExecutionResource> {
    let rt_raw: String = row.get(5)?;
    let resource_type = PlanResourceType::from_db(&rt_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            5,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;
    Ok(PlanExecutionResource {
        id: row.get(0)?,
        task_execution_id: row.get(1)?,
        source_resource_id: row.get(2)?,
        title: row.get(3)?,
        url: row.get(4)?,
        resource_type,
        notes: row.get(6)?,
        sort_order: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn map_task_execution_row(r: &Row<'_>) -> rusqlite::Result<TaskExecution> {
    let source_raw: String = r.get(1)?;
    let status_raw: String = r.get(4)?;
    let priority_raw: String = r.get(5)?;
    let rollover_raw: String = r.get(12)?;
    let to_err = |col, msg: String| {
        rusqlite::Error::FromSqlConversionFailure(
            col,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, msg)),
        )
    };
    Ok(TaskExecution {
        id: r.get(0)?,
        source: TaskSource::from_db(&source_raw).map_err(|e| to_err(1, e.to_string()))?,
        title: r.get(2)?,
        description: r.get(3)?,
        status: TaskStatus::from_db(&status_raw).map_err(|e| to_err(4, e.to_string()))?,
        priority: Priority::from_db(&priority_raw).map_err(|e| to_err(5, e.to_string()))?,
        scheduled_date: r.get(6)?,
        original_date: r.get(7)?,
        planned_start: r.get(8)?,
        planned_end: r.get(9)?,
        estimated_minutes: r.get(10)?,
        notes: r.get(11)?,
        rollover_policy: RolloverPolicy::from_db(&rollover_raw)
            .map_err(|e| to_err(12, e.to_string()))?,
        sort_order: r.get(13)?,
        completed_at: r.get(14)?,
        cancelled_at: r.get(15)?,
        recurring_task_id: r.get(16)?,
        plan_task_id: r.get(17)?,
        plan_day_session_id: r.get(18)?,
        area_id: r.get(19)?,
        project_id: r.get(20)?,
        goal_id: r.get(21)?,
        snapshot_plan_name: r.get(22)?,
        snapshot_day_number: r.get(23)?,
        snapshot_phase_title: r.get(24)?,
        created_at: r.get(25)?,
        updated_at: r.get(26)?,
        deleted_at: r.get(27)?,
        version: r.get(28)?,
    })
}

pub fn find_first_active_day_number(conn: &Connection, plan_id: &str) -> AppResult<Option<i32>> {
    conn.query_row(
        "SELECT MIN(day_number) FROM plan_days WHERE plan_id = ?1 AND deleted_at IS NULL",
        params![plan_id],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

pub fn find_next_active_day_number(
    conn: &Connection,
    plan_id: &str,
    after_day_number: i32,
) -> AppResult<Option<i32>> {
    conn.query_row(
        "SELECT MIN(day_number)
         FROM plan_days
         WHERE plan_id = ?1 AND day_number > ?2 AND deleted_at IS NULL",
        params![plan_id, after_day_number],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

pub fn get_plan_day_by_number(
    conn: &Connection,
    plan_id: &str,
    day_number: i32,
) -> AppResult<PlanDay> {
    conn.query_row(
        "SELECT id, plan_id, day_number, title, description, phase_title, phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_days
         WHERE plan_id = ?1 AND day_number = ?2 AND deleted_at IS NULL",
        params![plan_id, day_number],
        map_plan_day_row,
    )
    .optional()
    .map_err(map_sqlite_error)?
    .ok_or_else(|| {
        AppError::NotFound(format!(
            "Active plan day {day_number} not found for plan '{plan_id}'"
        ))
    })
}

pub fn insert_enrollment(conn: &Connection, e: &PlanEnrollment) -> AppResult<PlanEnrollment> {
    conn.execute(
        "INSERT INTO plan_enrollments (
            id, plan_id, status, current_day_number, started_at, paused_at,
            completed_at, abandoned_at, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            e.id,
            e.plan_id,
            e.status.as_str(),
            e.current_day_number,
            e.started_at,
            e.paused_at,
            e.completed_at,
            e.abandoned_at,
            e.created_at,
            e.updated_at,
            e.deleted_at,
            e.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_enrollment(conn, &e.id)
}

pub fn get_enrollment(conn: &Connection, id: &str) -> AppResult<PlanEnrollment> {
    conn.query_row(
        "SELECT id, plan_id, status, current_day_number, started_at, paused_at,
                completed_at, abandoned_at, created_at, updated_at, deleted_at, version
         FROM plan_enrollments
         WHERE id = ?1 AND deleted_at IS NULL",
        params![id],
        map_enrollment_row,
    )
    .optional()
    .map_err(map_sqlite_error)?
    .ok_or_else(|| AppError::NotFound(format!("Plan enrollment '{id}' not found")))
}

pub fn update_enrollment(
    conn: &Connection,
    expected_version: i32,
    e: &PlanEnrollment,
) -> AppResult<PlanEnrollment> {
    let changed = conn
        .execute(
            "UPDATE plan_enrollments
             SET status = ?1, current_day_number = ?2, paused_at = ?3,
                 completed_at = ?4, abandoned_at = ?5, updated_at = ?6, version = ?7
             WHERE id = ?8 AND version = ?9 AND deleted_at IS NULL",
            params![
                e.status.as_str(),
                e.current_day_number,
                e.paused_at,
                e.completed_at,
                e.abandoned_at,
                e.updated_at,
                e.version,
                e.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan enrollment '{}' was modified concurrently",
            e.id
        )));
    }
    get_enrollment(conn, &e.id)
}

pub fn list_enrollment_summaries(
    conn: &Connection,
    plan_id: Option<&str>,
) -> AppResult<Vec<PlanEnrollmentSummary>> {
    let (where_sql, params_vec): (&str, Vec<Value>) = match plan_id {
        Some(pid) => (
            "WHERE e.deleted_at IS NULL AND e.plan_id = ?1",
            vec![Value::Text(pid.to_string())],
        ),
        None => ("WHERE e.deleted_at IS NULL", Vec::new()),
    };

    let sql = format!(
        "SELECT e.id, e.plan_id, e.status, e.current_day_number, e.started_at, e.paused_at,
                e.completed_at, e.abandoned_at, e.created_at, e.updated_at, e.deleted_at, e.version,
                p.title, p.status,
                (SELECT COUNT(*) FROM plan_days d WHERE d.plan_id = e.plan_id AND d.deleted_at IS NULL) AS total_days
         FROM plan_enrollments e
         JOIN plans p ON p.id = e.plan_id
         {where_sql}
         ORDER BY e.started_at DESC, e.id DESC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params_from_iter(params_vec), |r| {
            let enrollment = map_enrollment_row(r)?;
            let plan_title: String = r.get(12)?;
            let plan_status_raw: String = r.get(13)?;
            let plan_status = PlanStatus::from_db(&plan_status_raw).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    13,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        e.to_string(),
                    )),
                )
            })?;
            let total_days: i32 = r.get(14)?;
            Ok((enrollment, plan_title, plan_status, total_days))
        })
        .map_err(map_sqlite_error)?;

    let active_sessions = list_active_sessions(conn)?;
    let mut active_by_enrollment: HashMap<String, PlanDaySession> = active_sessions
        .into_iter()
        .map(|s| (s.enrollment_id.clone(), s))
        .collect();

    let mut out = Vec::new();
    for item in rows {
        let (enrollment, plan_title, plan_status, total_days) = item.map_err(map_sqlite_error)?;
        let active_session = active_by_enrollment.remove(&enrollment.id);
        out.push(PlanEnrollmentSummary {
            enrollment,
            plan_title,
            plan_status,
            total_days,
            active_session,
        });
    }
    Ok(out)
}

pub fn insert_session(conn: &Connection, s: &PlanDaySession) -> AppResult<PlanDaySession> {
    conn.execute(
        "INSERT INTO plan_day_sessions (
            id, plan_id, enrollment_id, plan_day_id, day_number, status, session_kind,
            opened_date, closed_at, notes,
            snapshot_plan_title, snapshot_day_title, snapshot_phase_title, snapshot_phase_order,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            s.id,
            s.plan_id,
            s.enrollment_id,
            s.plan_day_id,
            s.day_number,
            s.status.as_str(),
            s.session_kind.as_str(),
            s.opened_date,
            s.closed_at,
            s.notes,
            s.snapshot_plan_title,
            s.snapshot_day_title,
            s.snapshot_phase_title,
            s.snapshot_phase_order,
            s.created_at,
            s.updated_at,
            s.deleted_at,
            s.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    get_session(conn, &s.id)
}

pub fn get_session(conn: &Connection, id: &str) -> AppResult<PlanDaySession> {
    conn.query_row(
        "SELECT id, plan_id, enrollment_id, plan_day_id, day_number, status, session_kind,
                opened_date, closed_at, notes,
                snapshot_plan_title, snapshot_day_title, snapshot_phase_title, snapshot_phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_day_sessions
         WHERE id = ?1 AND deleted_at IS NULL",
        params![id],
        map_session_row,
    )
    .optional()
    .map_err(map_sqlite_error)?
    .ok_or_else(|| AppError::NotFound(format!("Plan day session '{id}' not found")))
}

pub fn get_active_session_for_enrollment(
    conn: &Connection,
    enrollment_id: &str,
) -> AppResult<Option<PlanDaySession>> {
    conn.query_row(
        "SELECT id, plan_id, enrollment_id, plan_day_id, day_number, status, session_kind,
                opened_date, closed_at, notes,
                snapshot_plan_title, snapshot_day_title, snapshot_phase_title, snapshot_phase_order,
                created_at, updated_at, deleted_at, version
         FROM plan_day_sessions
         WHERE enrollment_id = ?1 AND status = 'active' AND deleted_at IS NULL",
        params![enrollment_id],
        map_session_row,
    )
    .optional()
    .map_err(map_sqlite_error)
}

pub fn list_active_sessions(conn: &Connection) -> AppResult<Vec<PlanDaySession>> {
    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.plan_id, s.enrollment_id, s.plan_day_id, s.day_number, s.status, s.session_kind,
                    s.opened_date, s.closed_at, s.notes,
                    s.snapshot_plan_title, s.snapshot_day_title, s.snapshot_phase_title, s.snapshot_phase_order,
                    s.created_at, s.updated_at, s.deleted_at, s.version
             FROM plan_day_sessions s
             JOIN plan_enrollments e ON e.id = s.enrollment_id
             WHERE s.status = 'active' AND s.deleted_at IS NULL
               AND e.status = 'active' AND e.deleted_at IS NULL
             ORDER BY s.opened_date ASC, s.created_at ASC, s.id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map([], map_session_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_sessions_for_enrollment(
    conn: &Connection,
    enrollment_id: &str,
) -> AppResult<Vec<PlanDaySession>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, plan_id, enrollment_id, plan_day_id, day_number, status, session_kind,
                    opened_date, closed_at, notes,
                    snapshot_plan_title, snapshot_day_title, snapshot_phase_title, snapshot_phase_order,
                    created_at, updated_at, deleted_at, version
             FROM plan_day_sessions
             WHERE enrollment_id = ?1 AND deleted_at IS NULL
             ORDER BY created_at DESC, id DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![enrollment_id], map_session_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn has_closed_progression_session_for_day(
    conn: &Connection,
    enrollment_id: &str,
    day_number: i32,
) -> AppResult<bool> {
    let exists: i32 = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM plan_day_sessions
                WHERE enrollment_id = ?1 AND day_number = ?2
                  AND status = 'closed' AND session_kind = 'progression' AND deleted_at IS NULL
            )",
            params![enrollment_id, day_number],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(exists != 0)
}

pub fn has_any_closed_session_for_day(
    conn: &Connection,
    enrollment_id: &str,
    day_number: i32,
) -> AppResult<bool> {
    let exists: i32 = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM plan_day_sessions
                WHERE enrollment_id = ?1 AND day_number = ?2
                  AND status = 'closed' AND deleted_at IS NULL
            )",
            params![enrollment_id, day_number],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(exists != 0)
}

pub fn close_session(
    conn: &Connection,
    expected_version: i32,
    s: &PlanDaySession,
) -> AppResult<PlanDaySession> {
    let changed = conn
        .execute(
            "UPDATE plan_day_sessions
             SET status = 'closed', closed_at = ?1, notes = ?2, updated_at = ?3, version = ?4
             WHERE id = ?5 AND version = ?6 AND status = 'active' AND deleted_at IS NULL",
            params![
                s.closed_at,
                s.notes,
                s.updated_at,
                s.version,
                s.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Plan day session '{}' was modified or already closed",
            s.id
        )));
    }
    get_session(conn, &s.id)
}

pub fn insert_plan_task_execution(conn: &Connection, task: &TaskExecution) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_executions (
            id, source, title, description, status, priority,
            scheduled_date, original_date, planned_start, planned_end,
            estimated_minutes, notes, rollover_policy, sort_order,
            completed_at, cancelled_at, recurring_task_id, plan_task_id,
            plan_day_session_id, area_id, project_id, goal_id,
            snapshot_plan_name, snapshot_day_number, snapshot_phase_title,
            created_at, updated_at, deleted_at, version
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10,
            ?11, ?12, ?13, ?14,
            ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22,
            ?23, ?24, ?25,
            ?26, ?27, ?28, ?29
        )",
        params![
            task.id,
            task.source.as_str(),
            task.title,
            task.description,
            task.status.as_str(),
            task.priority.as_str(),
            task.scheduled_date,
            task.original_date,
            task.planned_start,
            task.planned_end,
            task.estimated_minutes,
            task.notes,
            task.rollover_policy.as_str(),
            task.sort_order,
            task.completed_at,
            task.cancelled_at,
            task.recurring_task_id,
            task.plan_task_id,
            task.plan_day_session_id,
            task.area_id,
            task.project_id,
            task.goal_id,
            task.snapshot_plan_name,
            task.snapshot_day_number,
            task.snapshot_phase_title,
            task.created_at,
            task.updated_at,
            task.deleted_at,
            task.version,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn insert_execution_resource(conn: &Connection, res: &PlanExecutionResource) -> AppResult<()> {
    conn.execute(
        "INSERT INTO plan_execution_resources (
            id, task_execution_id, source_resource_id, title, url, resource_type,
            notes, sort_order, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            res.id,
            res.task_execution_id,
            res.source_resource_id,
            res.title,
            res.url,
            res.resource_type.as_str(),
            res.notes,
            res.sort_order,
            res.created_at,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn list_session_task_executions(
    conn: &Connection,
    session_id: &str,
) -> AppResult<Vec<TaskExecution>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, source, title, description, status, priority,
                    scheduled_date, original_date, planned_start, planned_end,
                    estimated_minutes, notes, rollover_policy, sort_order,
                    completed_at, cancelled_at, recurring_task_id, plan_task_id,
                    plan_day_session_id, area_id, project_id, goal_id,
                    snapshot_plan_name, snapshot_day_number, snapshot_phase_title,
                    created_at, updated_at, deleted_at, version
             FROM task_executions
             WHERE plan_day_session_id = ?1 AND source = 'plan' AND deleted_at IS NULL
             ORDER BY sort_order ASC, created_at ASC, id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![session_id], map_task_execution_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_execution_resources_for_session(
    conn: &Connection,
    session_id: &str,
) -> AppResult<Vec<PlanExecutionResource>> {
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.task_execution_id, r.source_resource_id, r.title, r.url,
                    r.resource_type, r.notes, r.sort_order, r.created_at
             FROM plan_execution_resources r
             JOIN task_executions te ON te.id = r.task_execution_id
             WHERE te.plan_day_session_id = ?1 AND te.source = 'plan' AND te.deleted_at IS NULL
             ORDER BY r.sort_order ASC, r.created_at ASC, r.id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![session_id], map_execution_resource_row)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_time_totals_for_session(
    conn: &Connection,
    session_id: &str,
) -> AppResult<(HashMap<String, i32>, HashSet<String>)> {
    let mut stmt = conn
        .prepare(
            "SELECT l.task_execution_id,
                    COALESCE(SUM(CASE WHEN l.end_at IS NOT NULL THEN l.duration_seconds ELSE 0 END), 0),
                    MAX(CASE WHEN l.end_at IS NULL THEN 1 ELSE 0 END)
             FROM task_time_logs l
             JOIN task_executions te ON te.id = l.task_execution_id
             WHERE te.plan_day_session_id = ?1
               AND te.source = 'plan'
               AND te.deleted_at IS NULL
               AND l.deleted_at IS NULL
             GROUP BY l.task_execution_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![session_id], |r| {
            let task_id: String = r.get(0)?;
            let total_secs: i32 = r.get(1)?;
            let has_active: i32 = r.get(2)?;
            Ok((task_id, total_secs, has_active != 0))
        })
        .map_err(map_sqlite_error)?;

    let mut totals = HashMap::new();
    let mut active_ids = HashSet::new();
    for item in rows {
        let (task_id, total_secs, is_active) = item.map_err(map_sqlite_error)?;
        totals.insert(task_id.clone(), total_secs);
        if is_active {
            active_ids.insert(task_id);
        }
    }
    Ok((totals, active_ids))
}

pub fn update_plan_task_execution_status_in_tx(
    conn: &Connection,
    task_id: &str,
    expected_version: i32,
    status: TaskStatus,
    completed_at: Option<&str>,
    cancelled_at: Option<&str>,
    now_iso: &str,
) -> AppResult<TaskExecution> {
    let changed = conn
        .execute(
            "UPDATE task_executions
             SET status = ?1, completed_at = ?2, cancelled_at = ?3,
                 updated_at = ?4, version = version + 1
             WHERE id = ?5 AND version = ?6 AND source = 'plan' AND deleted_at IS NULL",
            params![
                status.as_str(),
                completed_at,
                cancelled_at,
                now_iso,
                task_id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::Validation(format!(
            "Task execution '{task_id}' was modified concurrently"
        )));
    }
    get_plan_task_execution(conn, task_id)
}

pub fn get_plan_task_execution(conn: &Connection, task_id: &str) -> AppResult<TaskExecution> {
    conn.query_row(
        "SELECT id, source, title, description, status, priority,
                scheduled_date, original_date, planned_start, planned_end,
                estimated_minutes, notes, rollover_policy, sort_order,
                completed_at, cancelled_at, recurring_task_id, plan_task_id,
                plan_day_session_id, area_id, project_id, goal_id,
                snapshot_plan_name, snapshot_day_number, snapshot_phase_title,
                created_at, updated_at, deleted_at, version
         FROM task_executions WHERE id = ?1 AND deleted_at IS NULL",
        params![task_id],
        map_task_execution_row,
    )
    .optional()
    .map_err(map_sqlite_error)?
    .ok_or_else(|| AppError::NotFound(format!("Task execution '{task_id}' not found")))
}

/// Verifies inside the current transaction that a `plan` task execution belongs to an active,
/// non-deleted `plan_day_session`. Non-plan tasks are unaffected.
pub fn ensure_plan_task_session_active(conn: &Connection, task: &TaskExecution) -> AppResult<()> {
    if task.source != crate::domain::task::TaskSource::Plan {
        return Ok(());
    }
    let session_id = task.plan_day_session_id.as_deref().ok_or_else(|| {
        AppError::Validation("Plan task execution is missing its parent session.".into())
    })?;
    let row = conn
        .query_row(
            "SELECT status, deleted_at FROM plan_day_sessions WHERE id = ?1",
            params![session_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()
        .map_err(map_sqlite_error)?;
    match row {
        None => Err(AppError::NotFound(format!(
            "Plan day session '{session_id}' not found."
        ))),
        Some((_, Some(_))) => Err(AppError::InvalidTransition(
            "Cannot modify a task belonging to a deleted plan session.".into(),
        )),
        Some((status, None)) if status != "active" => Err(AppError::InvalidTransition(
            "Cannot modify a task or time log belonging to a closed plan session.".into(),
        )),
        Some((_, None)) => Ok(()),
    }
}

/// Returns `true` if any live (`active` or `paused`) enrollment for `plan_id` currently has
/// `current_day_number == day_number`.
pub fn has_live_enrollment_on_day(
    conn: &Connection,
    plan_id: &str,
    day_number: i32,
) -> AppResult<bool> {
    conn.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM plan_enrollments
            WHERE plan_id = ?1
              AND deleted_at IS NULL
              AND status IN ('active', 'paused')
              AND current_day_number = ?2
        )",
        params![plan_id, day_number],
        |r| r.get(0),
    )
    .map_err(map_sqlite_error)
}

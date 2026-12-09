use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};

use crate::domain::error::{AppError, AppResult};
use crate::domain::settings::{Priority, RolloverPolicy};
use crate::domain::task::{TaskExecution, TaskFilter, TaskSource, TaskStatus};
use crate::infrastructure::error_map::map_sqlite_error;

const TASK_SELECT_COLUMNS: &str = "
    id, source, title, description, status, priority,
    scheduled_date, original_date, planned_start, planned_end,
    estimated_minutes, notes, rollover_policy, sort_order,
    completed_at, cancelled_at, recurring_task_id, plan_task_id,
    plan_day_session_id, area_id, project_id, goal_id,
    snapshot_plan_name, snapshot_day_number, snapshot_phase_title,
    created_at, updated_at, deleted_at, version
";

/// Inserts a new manual task execution row.
pub fn insert_manual(tx: &Transaction<'_>, task: &TaskExecution) -> AppResult<TaskExecution> {
    if task.source != TaskSource::Manual {
        return Err(AppError::Validation(
            "Only manual tasks can be inserted via manual task repository.".into(),
        ));
    }

    tx.execute(
        "INSERT INTO task_executions (
            id, source, title, description, status, priority,
            scheduled_date, original_date, planned_start, planned_end,
            estimated_minutes, notes, rollover_policy, sort_order,
            completed_at, cancelled_at,
            area_id, project_id, goal_id,
            created_at, updated_at, deleted_at, version
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10,
            ?11, ?12, ?13, ?14,
            ?15, ?16,
            ?17, ?18, ?19,
            ?20, ?21, ?22, ?23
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
            task.area_id,
            task.project_id,
            task.goal_id,
            task.created_at,
            task.updated_at,
            task.deleted_at,
            task.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get(tx, &task.id, false)
}

/// Reads a single task execution by ID.
pub fn get(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<TaskExecution> {
    let sql = if include_deleted {
        format!("SELECT {TASK_SELECT_COLUMNS} FROM task_executions WHERE id = ?1")
    } else {
        format!(
            "SELECT {TASK_SELECT_COLUMNS} FROM task_executions WHERE id = ?1 AND deleted_at IS NULL"
        )
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let row = stmt
        .query_row(params![id], RawTaskRow::from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Task not found.".into())
            }
            other => map_sqlite_error(other),
        })?;

    row.into_domain()
}

/// Lists task executions matching `filter` using parameterized SQL.
pub fn list(conn: &Connection, filter: &TaskFilter) -> AppResult<Vec<TaskExecution>> {
    let mut clauses: Vec<&'static str> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL");
    }
    if let Some(status) = filter.status {
        clauses.push("status = ?");
        values.push(Value::Text(status.as_str().to_string()));
    }
    if let Some(ref date) = filter.scheduled_date {
        clauses.push("scheduled_date = ?");
        values.push(Value::Text(date.clone()));
    }
    if let Some(ref from_date) = filter.scheduled_date_from {
        clauses.push("scheduled_date >= ?");
        values.push(Value::Text(from_date.clone()));
    }
    if let Some(ref to_date) = filter.scheduled_date_to {
        clauses.push("scheduled_date <= ?");
        values.push(Value::Text(to_date.clone()));
    }
    if let Some(source) = filter.source {
        clauses.push("source = ?");
        values.push(Value::Text(source.as_str().to_string()));
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };

    let sql = format!(
        "SELECT {TASK_SELECT_COLUMNS}
         FROM task_executions
         {where_sql}
         ORDER BY scheduled_date IS NULL, scheduled_date ASC, sort_order ASC, created_at ASC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params_from_iter(values), RawTaskRow::from_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

/// Lists active incomplete manual tasks scheduled strictly before `logical_today`.
pub fn list_overdue_manual_candidates(
    conn: &Connection,
    logical_today: &str,
) -> AppResult<Vec<TaskExecution>> {
    let sql = format!(
        "SELECT {TASK_SELECT_COLUMNS}
         FROM task_executions
         WHERE source = 'manual'
           AND deleted_at IS NULL
           AND status IN ('todo', 'in_progress')
           AND scheduled_date IS NOT NULL
           AND scheduled_date < ?1
         ORDER BY scheduled_date ASC, sort_order ASC, created_at ASC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params![logical_today], RawTaskRow::from_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

/// Updates an active manual task and increments `version` explicitly.
pub fn update_manual(tx: &Transaction<'_>, task: &TaskExecution) -> AppResult<TaskExecution> {
    let affected = tx
        .execute(
            "UPDATE task_executions SET
                title = ?1,
                description = ?2,
                status = ?3,
                priority = ?4,
                scheduled_date = ?5,
                original_date = ?6,
                planned_start = ?7,
                planned_end = ?8,
                estimated_minutes = ?9,
                notes = ?10,
                rollover_policy = ?11,
                sort_order = ?12,
                completed_at = ?13,
                cancelled_at = ?14,
                area_id = ?15,
                project_id = ?16,
                goal_id = ?17,
                updated_at = ?18,
                version = version + 1
             WHERE id = ?19 AND source = 'manual' AND deleted_at IS NULL AND version = ?20",
            params![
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
                task.area_id,
                task.project_id,
                task.goal_id,
                task.updated_at,
                task.id,
                task.version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Task could not be updated (missing, non-manual, deleted, or modified concurrently)."
                .into(),
        ));
    }

    get(tx, &task.id, false)
}

/// Transitions a `todo` task execution (`manual`, `recurring`, or `plan`) to `in_progress` when starting a timer.
pub fn update_status_for_timer_start(
    tx: &Transaction<'_>,
    task_id: &str,
    expected_version: i32,
    updated_at: &str,
) -> AppResult<TaskExecution> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET status = 'in_progress', updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3 AND status = 'todo'",
            params![updated_at, task_id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Task status could not be updated for timer start (missing, deleted, or modified concurrently)."
                .into(),
        ));
    }

    get(tx, task_id, false)
}

/// Soft-deletes an active manual task without removing historical audit rows.
pub fn soft_delete_manual(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND source = 'manual' AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Task could not be deleted (missing, non-manual, already deleted, or modified concurrently)."
                .into(),
        ));
    }
    Ok(())
}

/// Restores a soft-deleted manual task and increments `version`.
pub fn restore_manual(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<TaskExecution> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND source = 'manual' AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Task could not be restored (missing, non-manual, not deleted, or modified concurrently)."
                .into(),
        ));
    }
    get(tx, id, false)
}

/// Updates `sort_order` for an active manual task with optimistic `version = version + 1`.
pub fn update_sort_order_manual(
    tx: &Transaction<'_>,
    id: &str,
    sort_order: i32,
    expected_version: i32,
    updated_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET sort_order = ?1, updated_at = ?2, version = version + 1
             WHERE id = ?3 AND source = 'manual' AND deleted_at IS NULL AND version = ?4",
            params![sort_order, updated_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Task could not be reordered (missing, non-manual, deleted, or modified concurrently)."
                .into(),
        ));
    }
    Ok(())
}

/// Lists all active manual tasks in a schedule group (`scheduled_date` or unscheduled `NULL`).
pub fn list_active_manual_for_schedule_group(
    conn: &Connection,
    scheduled_date: Option<&str>,
) -> AppResult<Vec<TaskExecution>> {
    let sql = match scheduled_date {
        Some(_) => format!(
            "SELECT {TASK_SELECT_COLUMNS}
             FROM task_executions
             WHERE source = 'manual' AND deleted_at IS NULL AND scheduled_date = ?1
             ORDER BY sort_order ASC, created_at ASC"
        ),
        None => format!(
            "SELECT {TASK_SELECT_COLUMNS}
             FROM task_executions
             WHERE source = 'manual' AND deleted_at IS NULL AND scheduled_date IS NULL
             ORDER BY sort_order ASC, created_at ASC"
        ),
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = match scheduled_date {
        Some(date) => stmt.query_map(params![date], RawTaskRow::from_row),
        None => stmt.query_map([], RawTaskRow::from_row),
    }
    .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

/// Computes the next sort order for manual tasks on `scheduled_date` (or unscheduled tasks).
pub fn next_sort_order(conn: &Connection, scheduled_date: Option<&str>) -> AppResult<i32> {
    let max_order: Option<i32> = match scheduled_date {
        Some(date) => conn
            .query_row(
                "SELECT MAX(sort_order) FROM task_executions
                 WHERE scheduled_date = ?1 AND deleted_at IS NULL",
                params![date],
                |r| r.get(0),
            )
            .map_err(map_sqlite_error)?,
        None => conn
            .query_row(
                "SELECT MAX(sort_order) FROM task_executions
                 WHERE scheduled_date IS NULL AND deleted_at IS NULL",
                [],
                |r| r.get(0),
            )
            .map_err(map_sqlite_error)?,
    };

    Ok(max_order.map_or(0, |v| v + 1))
}

struct RawTaskRow {
    id: String,
    source: String,
    title: String,
    description: Option<String>,
    status: String,
    priority: String,
    scheduled_date: Option<String>,
    original_date: Option<String>,
    planned_start: Option<String>,
    planned_end: Option<String>,
    estimated_minutes: Option<i32>,
    notes: Option<String>,
    rollover_policy: String,
    sort_order: i32,
    completed_at: Option<String>,
    cancelled_at: Option<String>,
    recurring_task_id: Option<String>,
    plan_task_id: Option<String>,
    plan_day_session_id: Option<String>,
    area_id: Option<String>,
    project_id: Option<String>,
    goal_id: Option<String>,
    snapshot_plan_name: Option<String>,
    snapshot_day_number: Option<i32>,
    snapshot_phase_title: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    version: i32,
}

impl RawTaskRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            source: r.get(1)?,
            title: r.get(2)?,
            description: r.get(3)?,
            status: r.get(4)?,
            priority: r.get(5)?,
            scheduled_date: r.get(6)?,
            original_date: r.get(7)?,
            planned_start: r.get(8)?,
            planned_end: r.get(9)?,
            estimated_minutes: r.get(10)?,
            notes: r.get(11)?,
            rollover_policy: r.get(12)?,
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

    fn into_domain(self) -> AppResult<TaskExecution> {
        Ok(TaskExecution {
            id: self.id,
            source: TaskSource::from_db(&self.source)?,
            title: self.title,
            description: self.description,
            status: TaskStatus::from_db(&self.status)?,
            priority: Priority::from_db(&self.priority)?,
            scheduled_date: self.scheduled_date,
            original_date: self.original_date,
            planned_start: self.planned_start,
            planned_end: self.planned_end,
            estimated_minutes: self.estimated_minutes,
            notes: self.notes,
            rollover_policy: RolloverPolicy::from_db(&self.rollover_policy)?,
            sort_order: self.sort_order,
            completed_at: self.completed_at,
            cancelled_at: self.cancelled_at,
            recurring_task_id: self.recurring_task_id,
            plan_task_id: self.plan_task_id,
            plan_day_session_id: self.plan_day_session_id,
            area_id: self.area_id,
            project_id: self.project_id,
            goal_id: self.goal_id,
            snapshot_plan_name: self.snapshot_plan_name,
            snapshot_day_number: self.snapshot_day_number,
            snapshot_phase_title: self.snapshot_phase_title,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
            version: self.version,
        })
    }
}

use rusqlite::{Connection, Transaction, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::recurrence::{
    RecurrenceFrequency, RecurrenceRule, RecurrenceWeekday, RecurringSeriesView, RecurringTask,
    RecurringTaskStatus,
};
use crate::domain::settings::{MissedPolicy, Priority, RolloverPolicy};
use crate::domain::task::{TaskExecution, TaskSource, TaskStatus};
use crate::infrastructure::error_map::map_sqlite_error;

const TE_COLS: &str = "
    te.id, te.source, te.title, te.description, te.status, te.priority,
    te.scheduled_date, te.original_date, te.planned_start, te.planned_end,
    te.estimated_minutes, te.notes, te.rollover_policy, te.sort_order,
    te.completed_at, te.cancelled_at, te.recurring_task_id, te.plan_task_id,
    te.plan_day_session_id, te.area_id, te.project_id, te.goal_id,
    te.snapshot_plan_name, te.snapshot_day_number, te.snapshot_phase_title,
    te.created_at, te.updated_at, te.deleted_at, te.version
";

fn row_to_task_execution(
    r: &rusqlite::Row<'_>,
    offset: usize,
) -> rusqlite::Result<AppResult<TaskExecution>> {
    let source_str: String = r.get(offset + 1)?;
    let status_str: String = r.get(offset + 4)?;
    let priority_str: String = r.get(offset + 5)?;
    let rollover_str: String = r.get(offset + 12)?;

    let mapped = (|| -> AppResult<TaskExecution> {
        Ok(TaskExecution {
            id: r.get(offset).map_err(map_sqlite_error)?,
            source: TaskSource::from_db(&source_str)?,
            title: r.get(offset + 2).map_err(map_sqlite_error)?,
            description: r.get(offset + 3).map_err(map_sqlite_error)?,
            status: TaskStatus::from_db(&status_str)?,
            priority: Priority::from_db(&priority_str)?,
            scheduled_date: r.get(offset + 6).map_err(map_sqlite_error)?,
            original_date: r.get(offset + 7).map_err(map_sqlite_error)?,
            planned_start: r.get(offset + 8).map_err(map_sqlite_error)?,
            planned_end: r.get(offset + 9).map_err(map_sqlite_error)?,
            estimated_minutes: r.get(offset + 10).map_err(map_sqlite_error)?,
            notes: r.get(offset + 11).map_err(map_sqlite_error)?,
            rollover_policy: RolloverPolicy::from_db(&rollover_str)?,
            sort_order: r.get(offset + 13).map_err(map_sqlite_error)?,
            completed_at: r.get(offset + 14).map_err(map_sqlite_error)?,
            cancelled_at: r.get(offset + 15).map_err(map_sqlite_error)?,
            recurring_task_id: r.get(offset + 16).map_err(map_sqlite_error)?,
            plan_task_id: r.get(offset + 17).map_err(map_sqlite_error)?,
            plan_day_session_id: r.get(offset + 18).map_err(map_sqlite_error)?,
            area_id: r.get(offset + 19).map_err(map_sqlite_error)?,
            project_id: r.get(offset + 20).map_err(map_sqlite_error)?,
            goal_id: r.get(offset + 21).map_err(map_sqlite_error)?,
            snapshot_plan_name: r.get(offset + 22).map_err(map_sqlite_error)?,
            snapshot_day_number: r.get(offset + 23).map_err(map_sqlite_error)?,
            snapshot_phase_title: r.get(offset + 24).map_err(map_sqlite_error)?,
            created_at: r.get(offset + 25).map_err(map_sqlite_error)?,
            updated_at: r.get(offset + 26).map_err(map_sqlite_error)?,
            deleted_at: r.get(offset + 27).map_err(map_sqlite_error)?,
            version: r.get(offset + 28).map_err(map_sqlite_error)?,
        })
    })();

    Ok(mapped)
}

fn row_to_series(r: &rusqlite::Row<'_>) -> rusqlite::Result<AppResult<RecurringSeriesView>> {
    let priority_str: String = r.get(3)?;
    let status_str: String = r.get(11)?;
    let missed_str: String = r.get(12)?;
    let freq_str: String = r.get(18)?;
    let weekdays_json: Option<String> = r.get(20)?;
    let month_last_int: i64 = r.get(22)?;

    let mapped = (|| -> AppResult<RecurringSeriesView> {
        let weekdays: Vec<RecurrenceWeekday> = match weekdays_json {
            Some(ref raw) => serde_json::from_str(raw).map_err(|_| {
                AppError::Validation("Corrupt weekdays_json in recurrence_rules.".into())
            })?,
            None => Vec::new(),
        };

        let definition = RecurringTask {
            id: r.get(0).map_err(map_sqlite_error)?,
            title: r.get(1).map_err(map_sqlite_error)?,
            description: r.get(2).map_err(map_sqlite_error)?,
            priority: Priority::from_db(&priority_str)?,
            planned_start: r.get(4).map_err(map_sqlite_error)?,
            planned_end: r.get(5).map_err(map_sqlite_error)?,
            estimated_minutes: r.get(6).map_err(map_sqlite_error)?,
            notes: r.get(7).map_err(map_sqlite_error)?,
            area_id: r.get(8).map_err(map_sqlite_error)?,
            project_id: r.get(9).map_err(map_sqlite_error)?,
            goal_id: r.get(10).map_err(map_sqlite_error)?,
            status: RecurringTaskStatus::from_db(&status_str)?,
            missed_policy: MissedPolicy::from_db(&missed_str)?,
            created_at: r.get(13).map_err(map_sqlite_error)?,
            updated_at: r.get(14).map_err(map_sqlite_error)?,
            deleted_at: r.get(15).map_err(map_sqlite_error)?,
            version: r.get(16).map_err(map_sqlite_error)?,
        };

        let rule = RecurrenceRule {
            id: r.get(17).map_err(map_sqlite_error)?,
            recurring_task_id: definition.id.clone(),
            frequency: RecurrenceFrequency::from_db(&freq_str)?,
            interval_value: r.get(19).map_err(map_sqlite_error)?,
            weekdays,
            month_day: r.get(21).map_err(map_sqlite_error)?,
            month_last_day: month_last_int != 0,
            timezone: r.get(23).map_err(map_sqlite_error)?,
            start_date: r.get(24).map_err(map_sqlite_error)?,
            end_date: r.get(25).map_err(map_sqlite_error)?,
            max_occurrences: r.get(26).map_err(map_sqlite_error)?,
            catchup_cursor_date: r.get(27).map_err(map_sqlite_error)?,
            created_at: r.get(28).map_err(map_sqlite_error)?,
            updated_at: r.get(29).map_err(map_sqlite_error)?,
            version: r.get(30).map_err(map_sqlite_error)?,
        };

        Ok(RecurringSeriesView { definition, rule })
    })();

    Ok(mapped)
}

const SERIES_SELECT_COLS: &str = "
    rt.id, rt.title, rt.description, rt.priority, rt.planned_start, rt.planned_end,
    rt.estimated_minutes, rt.notes, rt.area_id, rt.project_id, rt.goal_id,
    rt.status, rt.missed_policy, rt.created_at, rt.updated_at, rt.deleted_at, rt.version,
    rr.id, rr.frequency, rr.interval_value, rr.weekdays_json, rr.month_day,
    rr.month_last_day, rr.timezone, rr.start_date, rr.end_date, rr.max_occurrences,
    rr.catchup_cursor_date, rr.created_at, rr.updated_at, rr.version
";

pub fn insert_definition_and_rule(
    tx: &Transaction<'_>,
    def: &RecurringTask,
    rule: &RecurrenceRule,
) -> AppResult<RecurringSeriesView> {
    tx.execute(
        "INSERT INTO recurring_tasks (
            id, title, description, priority, planned_start, planned_end,
            estimated_minutes, notes, area_id, project_id, goal_id,
            status, missed_policy, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            def.id,
            def.title,
            def.description,
            def.priority.as_str(),
            def.planned_start,
            def.planned_end,
            def.estimated_minutes,
            def.notes,
            def.area_id,
            def.project_id,
            def.goal_id,
            def.status.as_str(),
            def.missed_policy.as_str(),
            def.created_at,
            def.updated_at,
            def.deleted_at,
            def.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    let weekdays_json = if rule.weekdays.is_empty() {
        None
    } else {
        Some(
            serde_json::to_string(&rule.weekdays)
                .map_err(|_| AppError::Validation("Failed to serialize weekdays.".into()))?,
        )
    };

    tx.execute(
        "INSERT INTO recurrence_rules (
            id, recurring_task_id, frequency, interval_value, weekdays_json,
            month_day, month_last_day, timezone, start_date, end_date, max_occurrences,
            catchup_cursor_date, created_at, updated_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            rule.id,
            rule.recurring_task_id,
            rule.frequency.as_str(),
            rule.interval_value,
            weekdays_json,
            rule.month_day,
            i32::from(rule.month_last_day),
            rule.timezone,
            rule.start_date,
            rule.end_date,
            rule.max_occurrences,
            rule.catchup_cursor_date,
            rule.created_at,
            rule.updated_at,
            rule.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get_series(tx, &def.id, false)
}

pub fn get_series(
    conn: &Connection,
    recurring_task_id: &str,
    include_deleted: bool,
) -> AppResult<RecurringSeriesView> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        " AND rt.deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT {SERIES_SELECT_COLS}
         FROM recurring_tasks rt
         JOIN recurrence_rules rr ON rr.recurring_task_id = rt.id
         WHERE rt.id = ?1{deleted_clause}"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    stmt.query_row(params![recurring_task_id], row_to_series)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Recurring task series not found.".into())
            }
            other => map_sqlite_error(other),
        })?
}

pub fn list_series(
    conn: &Connection,
    include_deleted: bool,
    status_filter: Option<RecurringTaskStatus>,
) -> AppResult<Vec<RecurringSeriesView>> {
    let mut clauses = Vec::new();
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if !include_deleted {
        clauses.push("rt.deleted_at IS NULL");
    }
    if let Some(status) = status_filter {
        clauses.push("rt.status = ?");
        values.push(rusqlite::types::Value::Text(status.as_str().to_string()));
    }
    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
        "SELECT {SERIES_SELECT_COLS}
         FROM recurring_tasks rt
         JOIN recurrence_rules rr ON rr.recurring_task_id = rt.id
         {where_sql}
         ORDER BY rt.created_at ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(rusqlite::params_from_iter(values), row_to_series)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_definition(tx: &Transaction<'_>, def: &RecurringTask) -> AppResult<RecurringTask> {
    let affected = tx
        .execute(
            "UPDATE recurring_tasks
             SET title = ?1, description = ?2, priority = ?3,
                 planned_start = ?4, planned_end = ?5, estimated_minutes = ?6,
                 notes = ?7, status = ?8, missed_policy = ?9,
                 area_id = ?10, project_id = ?11, goal_id = ?12,
                 updated_at = ?13, version = version + 1
             WHERE id = ?14 AND deleted_at IS NULL AND version = ?15",
            params![
                def.title,
                def.description,
                def.priority.as_str(),
                def.planned_start,
                def.planned_end,
                def.estimated_minutes,
                def.notes,
                def.status.as_str(),
                def.missed_policy.as_str(),
                def.area_id,
                def.project_id,
                def.goal_id,
                def.updated_at,
                def.id,
                def.version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Recurring task could not be updated (missing, deleted, or modified concurrently)."
                .into(),
        ));
    }
    Ok(get_series(tx, &def.id, false)?.definition)
}

pub fn update_rule(tx: &Transaction<'_>, rule: &RecurrenceRule) -> AppResult<RecurrenceRule> {
    let weekdays_json = if rule.weekdays.is_empty() {
        None
    } else {
        Some(
            serde_json::to_string(&rule.weekdays)
                .map_err(|_| AppError::Validation("Failed to serialize weekdays.".into()))?,
        )
    };
    let affected = tx
        .execute(
            "UPDATE recurrence_rules
             SET frequency = ?1, interval_value = ?2, weekdays_json = ?3,
                 month_day = ?4, month_last_day = ?5, timezone = ?6,
                 start_date = ?7, end_date = ?8, max_occurrences = ?9,
                 catchup_cursor_date = ?10, updated_at = ?11, version = version + 1
             WHERE id = ?12 AND version = ?13",
            params![
                rule.frequency.as_str(),
                rule.interval_value,
                weekdays_json,
                rule.month_day,
                i32::from(rule.month_last_day),
                rule.timezone,
                rule.start_date,
                rule.end_date,
                rule.max_occurrences,
                rule.catchup_cursor_date,
                rule.updated_at,
                rule.id,
                rule.version,
            ],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::Validation(
            "Recurrence rule could not be updated (missing or modified concurrently).".into(),
        ));
    }
    Ok(get_series(tx, &rule.recurring_task_id, false)?.rule)
}

pub fn update_catchup_cursor(
    tx: &Transaction<'_>,
    rule_id: &str,
    cursor_date: &str,
    updated_at: &str,
) -> AppResult<()> {
    tx.execute(
        "UPDATE recurrence_rules
         SET catchup_cursor_date = ?1, updated_at = ?2, version = version + 1
         WHERE id = ?3",
        params![cursor_date, updated_at, rule_id],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn soft_delete_series(
    tx: &Transaction<'_>,
    recurring_task_id: &str,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE recurring_tasks
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL",
            params![deleted_at, recurring_task_id],
        )
        .map_err(map_sqlite_error)?;
    if affected == 0 {
        return Err(AppError::NotFound(
            "Recurring task series not found or already deleted.".into(),
        ));
    }
    Ok(())
}

/// Inserts a recurring occurrence idempotently using `ux_task_executions_recurring_origin`.
/// Returns `Ok(Some(task))` only when a new row was inserted, or `Ok(None)` if `(recurring_task_id, original_date)` already exists (including soft-deleted rows).
pub fn insert_occurrence_if_absent(
    tx: &Transaction<'_>,
    task: &TaskExecution,
) -> AppResult<Option<TaskExecution>> {
    let affected = tx
        .execute(
            "INSERT OR IGNORE INTO task_executions (
                id, source, title, description, status, priority,
                scheduled_date, original_date, planned_start, planned_end,
                estimated_minutes, notes, rollover_policy, sort_order,
                completed_at, cancelled_at, recurring_task_id, plan_task_id,
                plan_day_session_id, area_id, project_id, goal_id,
                snapshot_plan_name, snapshot_day_number, snapshot_phase_title,
                created_at, updated_at, deleted_at, version
            ) VALUES (
                ?1, 'recurring', ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9,
                ?10, ?11, 'never', ?12,
                NULL, NULL, ?13, NULL,
                NULL, ?14, ?15, ?16,
                NULL, NULL, NULL,
                ?17, ?18, NULL, 1
            )",
            params![
                task.id,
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
                task.sort_order,
                task.recurring_task_id,
                task.area_id,
                task.project_id,
                task.goal_id,
                task.created_at,
                task.updated_at,
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Ok(None);
    }

    Ok(Some(task.clone()))
}

pub fn list_missed_transition_candidates(
    conn: &Connection,
    logical_today: &str,
    limit: usize,
) -> AppResult<Vec<(TaskExecution, MissedPolicy)>> {
    let sql = format!(
        "SELECT {TE_COLS}, rt.missed_policy
         FROM task_executions te
         JOIN recurring_tasks rt ON rt.id = te.recurring_task_id
         WHERE te.source = 'recurring'
           AND te.deleted_at IS NULL
           AND rt.deleted_at IS NULL
           AND te.status IN ('todo', 'in_progress')
           AND te.scheduled_date < ?1
           AND rt.missed_policy IN ('keep_as_missed', 'skip')
         ORDER BY te.scheduled_date ASC, te.id ASC
         LIMIT ?2"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(
            params![logical_today, i64::try_from(limit).unwrap_or(100)],
            |r| {
                let te_res = row_to_task_execution(r, 0)?;
                let policy_str: String = r.get(29)?;
                Ok((te_res, policy_str))
            },
        )
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let (te_res, policy_str) = item.map_err(map_sqlite_error)?;
        out.push((te_res?, MissedPolicy::from_db(&policy_str)?));
    }
    Ok(out)
}

pub fn list_pending_ask_prompts(
    conn: &Connection,
    logical_today: &str,
    limit: usize,
) -> AppResult<Vec<TaskExecution>> {
    let sql = format!(
        "SELECT {TE_COLS}
         FROM task_executions te
         JOIN recurring_tasks rt ON rt.id = te.recurring_task_id
         WHERE te.source = 'recurring'
           AND te.deleted_at IS NULL
           AND rt.deleted_at IS NULL
           AND te.status IN ('todo', 'in_progress')
           AND te.scheduled_date < ?1
           AND rt.missed_policy = 'ask'
         ORDER BY te.scheduled_date ASC, te.id ASC
         LIMIT ?2"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(
            params![logical_today, i64::try_from(limit).unwrap_or(100)],
            |r| row_to_task_execution(r, 0),
        )
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

/// Lists future `todo` occurrences with NO `task_time_logs` rows whatsoever (regardless of `deleted_at` status).
pub fn list_future_work_free_todo_occurrences(
    conn: &Connection,
    recurring_task_id: &str,
    cutoff_date: &str,
) -> AppResult<Vec<TaskExecution>> {
    let sql = format!(
        "SELECT {TE_COLS}
         FROM task_executions te
         WHERE te.source = 'recurring'
           AND te.recurring_task_id = ?1
           AND te.deleted_at IS NULL
           AND te.scheduled_date >= ?2
           AND te.status = 'todo'
           AND NOT EXISTS (
               SELECT 1 FROM task_time_logs ttl
               WHERE ttl.task_execution_id = te.id
           )
         ORDER BY te.scheduled_date ASC, te.id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params![recurring_task_id, cutoff_date], |r| {
            row_to_task_execution(r, 0)
        })
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

/// Lists future `todo` occurrences classified by `original_date >= cutoff_date` with NO
/// `task_time_logs` rows whatsoever (regardless of `deleted_at` status).
pub fn list_future_work_free_todo_occurrences_by_origin(
    conn: &Connection,
    recurring_task_id: &str,
    cutoff_date: &str,
) -> AppResult<Vec<TaskExecution>> {
    let sql = format!(
        "SELECT {TE_COLS}
         FROM task_executions te
         WHERE te.source = 'recurring'
           AND te.recurring_task_id = ?1
           AND te.deleted_at IS NULL
           AND te.original_date >= ?2
           AND te.status = 'todo'
           AND NOT EXISTS (
               SELECT 1 FROM task_time_logs ttl
               WHERE ttl.task_execution_id = te.id
           )
         ORDER BY te.original_date ASC, te.id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params![recurring_task_id, cutoff_date], |r| {
            row_to_task_execution(r, 0)
        })
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

/// Lists active non-deleted occurrences for a recurring series.
pub fn list_occurrences_for_series(
    conn: &Connection,
    recurring_task_id: &str,
    include_deleted: bool,
) -> AppResult<Vec<TaskExecution>> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        " AND te.deleted_at IS NULL"
    };
    let sql = format!(
        "SELECT {TE_COLS}
         FROM task_executions te
         WHERE te.source = 'recurring'
           AND te.recurring_task_id = ?1{deleted_clause}
         ORDER BY te.scheduled_date ASC, te.original_date ASC, te.id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params![recurring_task_id], |r| row_to_task_execution(r, 0))
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_recurring_occurrence(
    tx: &Transaction<'_>,
    task: &TaskExecution,
) -> AppResult<TaskExecution> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET title = ?1,
                 description = ?2,
                 status = ?3,
                 priority = ?4,
                 scheduled_date = ?5,
                 planned_start = ?6,
                 planned_end = ?7,
                 estimated_minutes = ?8,
                 notes = ?9,
                 completed_at = ?10,
                 cancelled_at = ?11,
                 area_id = ?12,
                 project_id = ?13,
                 goal_id = ?14,
                 updated_at = ?15,
                 version = version + 1
             WHERE id = ?16 AND source = 'recurring' AND deleted_at IS NULL AND version = ?17",
            params![
                task.title,
                task.description,
                task.status.as_str(),
                task.priority.as_str(),
                task.scheduled_date,
                task.planned_start,
                task.planned_end,
                task.estimated_minutes,
                task.notes,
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
            "Recurring occurrence could not be updated (missing, non-recurring, deleted, or modified concurrently).".into(),
        ));
    }
    crate::infrastructure::sqlite_repos::task_repo::get(tx, &task.id, false)
}

pub fn soft_delete_recurring_occurrence(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND source = 'recurring' AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Recurring occurrence could not be deleted (missing, non-recurring, deleted, or modified concurrently).".into(),
        ));
    }
    Ok(())
}

pub fn restore_recurring_occurrence(
    tx: &Transaction<'_>,
    id: &str,
    updated_at: &str,
) -> AppResult<TaskExecution> {
    let affected = tx
        .execute(
            "UPDATE task_executions
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND source = 'recurring' AND deleted_at IS NOT NULL",
            params![updated_at, id],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Recurring occurrence could not be restored (missing, non-recurring, or not deleted)."
                .into(),
        ));
    }
    crate::infrastructure::sqlite_repos::task_repo::get(tx, id, false)
}

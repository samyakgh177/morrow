use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::time_log::{TaskTimeLog, TimeLogEntryType, ValidatedManualInterval};
use crate::infrastructure::error_map::map_sqlite_error;

const TIME_LOG_COLUMNS: &str = "
    id, task_execution_id, entry_type, start_at, end_at, duration_seconds,
    note, created_at, updated_at, deleted_at, version
";

struct RawTimeLogRow {
    id: String,
    task_execution_id: String,
    entry_type: String,
    start_at: String,
    end_at: Option<String>,
    duration_seconds: Option<i32>,
    note: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    version: i32,
}

impl RawTimeLogRow {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            task_execution_id: r.get(1)?,
            entry_type: r.get(2)?,
            start_at: r.get(3)?,
            end_at: r.get(4)?,
            duration_seconds: r.get(5)?,
            note: r.get(6)?,
            created_at: r.get(7)?,
            updated_at: r.get(8)?,
            deleted_at: r.get(9)?,
            version: r.get(10)?,
        })
    }

    fn into_domain(self) -> AppResult<TaskTimeLog> {
        Ok(TaskTimeLog {
            id: self.id,
            task_execution_id: self.task_execution_id,
            entry_type: TimeLogEntryType::from_db(&self.entry_type)?,
            start_at: self.start_at,
            end_at: self.end_at,
            duration_seconds: self.duration_seconds,
            note: self.note,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
            version: self.version,
        })
    }
}

/// Inserts a new `task_time_logs` row (active timer or manual time entry).
pub fn insert(tx: &Transaction<'_>, log: &TaskTimeLog) -> AppResult<TaskTimeLog> {
    tx.execute(
        "INSERT INTO task_time_logs (
            id, task_execution_id, entry_type, start_at, end_at, duration_seconds,
            note, created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            log.id,
            log.task_execution_id,
            log.entry_type.as_str(),
            log.start_at,
            log.end_at,
            log.duration_seconds,
            log.note,
            log.created_at,
            log.updated_at,
            log.deleted_at,
            log.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get(tx, &log.id)
}

/// Fetches a non-deleted time log by ID.
pub fn get(conn: &Connection, id: &str) -> AppResult<TaskTimeLog> {
    let sql = format!(
        "SELECT {TIME_LOG_COLUMNS} FROM task_time_logs WHERE id = ?1 AND deleted_at IS NULL"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let row = stmt
        .query_row(params![id], RawTimeLogRow::from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Time log entry not found.".into())
            }
            other => map_sqlite_error(other),
        })?;
    row.into_domain()
}

/// Returns the currently running global active timer, if any.
pub fn get_active(conn: &Connection) -> AppResult<Option<TaskTimeLog>> {
    let sql = format!(
        "SELECT {TIME_LOG_COLUMNS}
         FROM task_time_logs
         WHERE end_at IS NULL AND deleted_at IS NULL
         LIMIT 1"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let row = stmt
        .query_row([], RawTimeLogRow::from_row)
        .optional()
        .map_err(map_sqlite_error)?;
    row.map(RawTimeLogRow::into_domain).transpose()
}

/// Returns the active timer for a specific `task_execution_id`, if running.
pub fn get_active_for_task(
    conn: &Connection,
    task_execution_id: &str,
) -> AppResult<Option<TaskTimeLog>> {
    let sql = format!(
        "SELECT {TIME_LOG_COLUMNS}
         FROM task_time_logs
         WHERE task_execution_id = ?1 AND end_at IS NULL AND deleted_at IS NULL
         LIMIT 1"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let row = stmt
        .query_row(params![task_execution_id], RawTimeLogRow::from_row)
        .optional()
        .map_err(map_sqlite_error)?;
    row.map(RawTimeLogRow::into_domain).transpose()
}

/// Checks whether a candidate closed half-open interval `[start_at, end_at)` overlaps
/// any existing non-deleted non-empty log (excluding zero-duration logs where `end_at == start_at`).
pub fn has_overlap_for_closed_interval(
    conn: &Connection,
    start_at: &str,
    end_at: &str,
    exclude_id: Option<&str>,
) -> AppResult<bool> {
    let overlaps: i64 = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1
                FROM task_time_logs
                WHERE deleted_at IS NULL
                  AND (?1 IS NULL OR id != ?1)
                  AND start_at < ?3
                  AND (
                      end_at IS NULL
                      OR (end_at > start_at AND end_at > ?2)
                  )
            )",
            params![exclude_id, start_at, end_at],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(overlaps != 0)
}

/// Checks whether starting a timer at `start_at` (`[start_at, +inf)`) overlaps
/// any existing non-deleted non-empty closed log (excluding zero-duration logs).
pub fn has_overlap_for_timer_start(conn: &Connection, start_at: &str) -> AppResult<bool> {
    let overlaps: i64 = conn
        .query_row(
            "SELECT EXISTS(
                SELECT 1
                FROM task_time_logs
                WHERE deleted_at IS NULL
                  AND end_at IS NOT NULL
                  AND end_at > start_at
                  AND end_at > ?1
            )",
            params![start_at],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(overlaps != 0)
}

/// Stops an active timer row, recording `end_at`, `duration_seconds`, and incrementing `version`.
pub fn stop_timer(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    end_at: &str,
    duration_seconds: i32,
    note: Option<String>,
    updated_at: &str,
) -> AppResult<TaskTimeLog> {
    let affected = tx
        .execute(
            "UPDATE task_time_logs
             SET end_at = ?1,
                 duration_seconds = ?2,
                 note = ?3,
                 updated_at = ?4,
                 version = version + 1
             WHERE id = ?5
               AND entry_type = 'timer'
               AND end_at IS NULL
               AND deleted_at IS NULL
               AND version = ?6",
            params![
                end_at,
                duration_seconds,
                note,
                updated_at,
                id,
                expected_version
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Active timer could not be stopped (missing, already stopped, or modified concurrently)."
                .into(),
        ));
    }

    get(tx, id)
}

/// Updates a non-deleted manual time entry and increments `version`.
pub fn update_manual(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    interval: &ValidatedManualInterval,
    note: Option<String>,
    updated_at: &str,
) -> AppResult<TaskTimeLog> {
    let affected = tx
        .execute(
            "UPDATE task_time_logs
             SET start_at = ?1,
                 end_at = ?2,
                 duration_seconds = ?3,
                 note = ?4,
                 updated_at = ?5,
                 version = version + 1
             WHERE id = ?6
               AND entry_type = 'manual'
               AND deleted_at IS NULL
               AND version = ?7",
            params![
                interval.start_at_iso,
                interval.end_at_iso,
                interval.duration_seconds,
                note,
                updated_at,
                id,
                expected_version
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Manual time entry could not be updated (missing, non-manual, deleted, or modified concurrently)."
                .into(),
        ));
    }

    get(tx, id)
}

/// Soft-deletes a manual time entry and increments `version`.
pub fn soft_delete_manual(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE task_time_logs
             SET deleted_at = ?1,
                 updated_at = ?1,
                 version = version + 1
             WHERE id = ?2
               AND entry_type = 'manual'
               AND deleted_at IS NULL
               AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Manual time entry could not be deleted (missing, non-manual, deleted, or modified concurrently)."
                .into(),
        ));
    }

    Ok(())
}

/// Sums closed (non-deleted) `duration_seconds` for a task execution.
pub fn sum_closed_seconds_for_task(conn: &Connection, task_execution_id: &str) -> AppResult<i32> {
    let total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(duration_seconds), 0)
             FROM task_time_logs
             WHERE task_execution_id = ?1
               AND end_at IS NOT NULL
               AND deleted_at IS NULL",
            params![task_execution_id],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;
    i32::try_from(total).map_err(|_| {
        AppError::Validation("Accumulated task duration exceeds supported range.".into())
    })
}

/// Lists all non-deleted time logs for a task execution in reverse chronological order.
pub fn list_for_task(conn: &Connection, task_execution_id: &str) -> AppResult<Vec<TaskTimeLog>> {
    let sql = format!(
        "SELECT {TIME_LOG_COLUMNS}
         FROM task_time_logs
         WHERE task_execution_id = ?1 AND deleted_at IS NULL
         ORDER BY start_at DESC, rowid DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params![task_execution_id], RawTimeLogRow::from_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

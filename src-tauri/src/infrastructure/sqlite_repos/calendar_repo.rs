use rusqlite::{Connection, Row, Transaction, params};

use crate::domain::calendar::CalendarEvent;
use crate::domain::error::{AppError, AppResult};
use crate::infrastructure::error_map::map_sqlite_error;

const CALENDAR_SELECT_COLUMNS: &str = "
    id, title, description, all_day, start_at, end_at, start_date, end_date,
    location, color, reminder_minutes, area_id, project_id, goal_id,
    created_at, updated_at, deleted_at, version
";

fn map_calendar_row(r: &Row<'_>) -> rusqlite::Result<CalendarEvent> {
    let all_day_int: i64 = r.get(3)?;
    Ok(CalendarEvent {
        id: r.get(0)?,
        title: r.get(1)?,
        description: r.get(2)?,
        all_day: all_day_int != 0,
        start_at: r.get(4)?,
        end_at: r.get(5)?,
        start_date: r.get(6)?,
        end_date: r.get(7)?,
        location: r.get(8)?,
        color: r.get(9)?,
        reminder_minutes: r.get(10)?,
        area_id: r.get(11)?,
        project_id: r.get(12)?,
        goal_id: r.get(13)?,
        created_at: r.get(14)?,
        updated_at: r.get(15)?,
        deleted_at: r.get(16)?,
        version: r.get(17)?,
    })
}

/// Inserts a new standalone calendar event.
pub fn insert(tx: &Transaction<'_>, event: &CalendarEvent) -> AppResult<CalendarEvent> {
    tx.execute(
        "INSERT INTO calendar_events (
            id, title, description, all_day, start_at, end_at, start_date, end_date,
            location, color, reminder_minutes, area_id, project_id, goal_id,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            event.id,
            event.title,
            event.description,
            if event.all_day { 1 } else { 0 },
            event.start_at,
            event.end_at,
            event.start_date,
            event.end_date,
            event.location,
            event.color,
            event.reminder_minutes,
            event.area_id,
            event.project_id,
            event.goal_id,
            event.created_at,
            event.updated_at,
            event.deleted_at,
            event.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get(tx, &event.id, false)
}

/// Reads a single calendar event by ID.
pub fn get(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<CalendarEvent> {
    let sql = if include_deleted {
        format!("SELECT {CALENDAR_SELECT_COLUMNS} FROM calendar_events WHERE id = ?1")
    } else {
        format!(
            "SELECT {CALENDAR_SELECT_COLUMNS} FROM calendar_events WHERE id = ?1 AND deleted_at IS NULL"
        )
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    stmt.query_row(params![id], map_calendar_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Calendar event not found.".into())
            }
            other => map_sqlite_error(other),
        })
}

/// Lists calendar events overlapping either `[range_start_date, range_end_date]` (inclusive all-day)
/// or `[range_start_utc, range_end_utc)` (half-open timed).
pub fn list_in_range(
    conn: &Connection,
    range_start_date: &str,
    range_end_date: &str,
    range_start_utc: &str,
    range_end_utc: &str,
    include_deleted: bool,
) -> AppResult<Vec<CalendarEvent>> {
    let deleted_clause = if include_deleted {
        ""
    } else {
        "deleted_at IS NULL AND "
    };

    let sql = format!(
        "SELECT {CALENDAR_SELECT_COLUMNS}
         FROM calendar_events
         WHERE {deleted_clause}(
             (all_day = 1 AND start_date <= ?2 AND end_date >= ?1)
             OR
             (all_day = 0 AND (
                 (start_at < ?4 AND end_at > ?3)
                 OR (start_at = end_at AND start_at >= ?3 AND start_at < ?4)
             ))
         )
         ORDER BY all_day DESC, COALESCE(start_date, '') ASC, COALESCE(start_at, '') ASC, created_at ASC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(
            params![
                range_start_date,
                range_end_date,
                range_start_utc,
                range_end_utc
            ],
            map_calendar_row,
        )
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sqlite_error)?);
    }
    Ok(out)
}

/// Updates an active calendar event with optimistic `expected_version` and `version = version + 1`.
pub fn update(
    tx: &Transaction<'_>,
    event: &CalendarEvent,
    expected_version: i32,
) -> AppResult<CalendarEvent> {
    let rows = tx
        .execute(
            "UPDATE calendar_events SET
                title = ?1,
                description = ?2,
                start_at = ?3,
                end_at = ?4,
                start_date = ?5,
                end_date = ?6,
                location = ?7,
                color = ?8,
                reminder_minutes = ?9,
                area_id = ?10,
                project_id = ?11,
                goal_id = ?12,
                updated_at = ?13,
                version = version + 1
             WHERE id = ?14 AND deleted_at IS NULL AND version = ?15",
            params![
                event.title,
                event.description,
                event.start_at,
                event.end_at,
                event.start_date,
                event.end_date,
                event.location,
                event.color,
                event.reminder_minutes,
                event.area_id,
                event.project_id,
                event.goal_id,
                event.updated_at,
                event.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Calendar event was modified concurrently.".into(),
        ));
    }

    get(tx, &event.id, false)
}

/// Soft-deletes an active calendar event with optimistic `expected_version`.
pub fn soft_delete(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<CalendarEvent> {
    let rows = tx
        .execute(
            "UPDATE calendar_events
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Calendar event was modified concurrently.".into(),
        ));
    }

    get(tx, id, true)
}

/// Restores a soft-deleted calendar event with optimistic `expected_version`.
pub fn restore(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<CalendarEvent> {
    let rows = tx
        .execute(
            "UPDATE calendar_events
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Calendar event was modified concurrently.".into(),
        ));
    }

    get(tx, id, false)
}

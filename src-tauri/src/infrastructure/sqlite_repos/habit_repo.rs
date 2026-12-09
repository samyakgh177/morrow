use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};

use crate::domain::error::{AppError, AppResult};
use crate::domain::habit::{
    Habit, HabitFilter, HabitFrequency, HabitLog, HabitLogFilter, HabitLogStatus, HabitStatus,
    HabitTrackingType,
};
use crate::domain::recurrence::RecurrenceWeekday;
use crate::infrastructure::error_map::map_sqlite_error;

const HABIT_SELECT_COLUMNS: &str = "
    id, area_id, goal_id, project_id, name, description,
    tracking_type, frequency, target_count, target_value, min_threshold, unit,
    weekdays_json, rest_days_json, interval_value, start_date, end_date, reminder_time,
    status, created_at, updated_at, deleted_at, version
";

const HABIT_LOG_SELECT_COLUMNS: &str = "
    id, habit_id, log_date, status, numeric_value, duration_seconds, note,
    created_at, updated_at, deleted_at, version
";

fn parse_weekdays_json(raw: Option<String>) -> AppResult<Vec<RecurrenceWeekday>> {
    match raw {
        None => Ok(Vec::new()),
        Some(s) if s.trim().is_empty() => Ok(Vec::new()),
        Some(s) => serde_json::from_str::<Vec<RecurrenceWeekday>>(&s)
            .map_err(|_| AppError::Validation("Invalid habit weekdays JSON.".into())),
    }
}

fn serialize_weekdays_json(days: &[RecurrenceWeekday]) -> AppResult<Option<String>> {
    if days.is_empty() {
        Ok(None)
    } else {
        serde_json::to_string(days)
            .map(Some)
            .map_err(|_| AppError::Validation("Failed to serialize habit weekdays.".into()))
    }
}

fn map_habit_row(r: &Row<'_>) -> rusqlite::Result<AppResult<Habit>> {
    let tracking_str: String = r.get(6)?;
    let freq_str: String = r.get(7)?;
    let weekdays_raw: Option<String> = r.get(12)?;
    let rest_days_raw: Option<String> = r.get(13)?;
    let status_str: String = r.get(18)?;

    let res = (|| -> AppResult<Habit> {
        Ok(Habit {
            id: r.get(0).map_err(map_sqlite_error)?,
            area_id: r.get(1).map_err(map_sqlite_error)?,
            goal_id: r.get(2).map_err(map_sqlite_error)?,
            project_id: r.get(3).map_err(map_sqlite_error)?,
            name: r.get(4).map_err(map_sqlite_error)?,
            description: r.get(5).map_err(map_sqlite_error)?,
            tracking_type: HabitTrackingType::from_db(&tracking_str)?,
            frequency: HabitFrequency::from_db(&freq_str)?,
            target_count: r.get(8).map_err(map_sqlite_error)?,
            target_value: r.get(9).map_err(map_sqlite_error)?,
            min_threshold: r.get(10).map_err(map_sqlite_error)?,
            unit: r.get(11).map_err(map_sqlite_error)?,
            weekdays: parse_weekdays_json(weekdays_raw)?,
            rest_days: parse_weekdays_json(rest_days_raw)?,
            interval_value: r.get(14).map_err(map_sqlite_error)?,
            start_date: r.get(15).map_err(map_sqlite_error)?,
            end_date: r.get(16).map_err(map_sqlite_error)?,
            reminder_time: r.get(17).map_err(map_sqlite_error)?,
            status: HabitStatus::from_db(&status_str)?,
            created_at: r.get(19).map_err(map_sqlite_error)?,
            updated_at: r.get(20).map_err(map_sqlite_error)?,
            deleted_at: r.get(21).map_err(map_sqlite_error)?,
            version: r.get(22).map_err(map_sqlite_error)?,
        })
    })();

    Ok(res)
}

fn map_habit_log_row(r: &Row<'_>) -> rusqlite::Result<AppResult<HabitLog>> {
    let status_str: String = r.get(3)?;
    let res = (|| -> AppResult<HabitLog> {
        Ok(HabitLog {
            id: r.get(0).map_err(map_sqlite_error)?,
            habit_id: r.get(1).map_err(map_sqlite_error)?,
            log_date: r.get(2).map_err(map_sqlite_error)?,
            status: HabitLogStatus::from_db(&status_str)?,
            numeric_value: r.get(4).map_err(map_sqlite_error)?,
            duration_seconds: r.get(5).map_err(map_sqlite_error)?,
            note: r.get(6).map_err(map_sqlite_error)?,
            created_at: r.get(7).map_err(map_sqlite_error)?,
            updated_at: r.get(8).map_err(map_sqlite_error)?,
            deleted_at: r.get(9).map_err(map_sqlite_error)?,
            version: r.get(10).map_err(map_sqlite_error)?,
        })
    })();
    Ok(res)
}

pub fn insert_habit(tx: &Transaction<'_>, habit: &Habit) -> AppResult<Habit> {
    let weekdays_json = serialize_weekdays_json(&habit.weekdays)?;
    let rest_days_json = serialize_weekdays_json(&habit.rest_days)?;

    tx.execute(
        "INSERT INTO habits (
            id, area_id, goal_id, project_id, name, description,
            tracking_type, frequency, target_count, target_value, min_threshold, unit,
            weekdays_json, rest_days_json, interval_value, start_date, end_date, reminder_time,
            status, created_at, updated_at, deleted_at, version
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22, ?23
        )",
        params![
            habit.id,
            habit.area_id,
            habit.goal_id,
            habit.project_id,
            habit.name,
            habit.description,
            habit.tracking_type.as_str(),
            habit.frequency.as_str(),
            habit.target_count,
            habit.target_value,
            habit.min_threshold,
            habit.unit,
            weekdays_json,
            rest_days_json,
            habit.interval_value,
            habit.start_date,
            habit.end_date,
            habit.reminder_time,
            habit.status.as_str(),
            habit.created_at,
            habit.updated_at,
            habit.deleted_at,
            habit.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get_habit(tx, &habit.id, false)
}

pub fn get_habit(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Habit> {
    let sql = if include_deleted {
        format!("SELECT {HABIT_SELECT_COLUMNS} FROM habits WHERE id = ?1")
    } else {
        format!("SELECT {HABIT_SELECT_COLUMNS} FROM habits WHERE id = ?1 AND deleted_at IS NULL")
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    stmt.query_row(params![id], map_habit_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("Habit not found.".into()),
            other => map_sqlite_error(other),
        })?
}

pub fn list_habits(conn: &Connection, filter: &HabitFilter) -> AppResult<Vec<Habit>> {
    let mut clauses: Vec<&'static str> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL");
    }
    if let Some(status) = filter.status {
        clauses.push("status = ?");
        values.push(Value::Text(status.as_str().to_string()));
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };

    let sql = format!(
        "SELECT {HABIT_SELECT_COLUMNS}
         FROM habits
         {where_sql}
         ORDER BY created_at ASC, id ASC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params_from_iter(values), map_habit_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_habit(
    tx: &Transaction<'_>,
    habit: &Habit,
    expected_version: i32,
) -> AppResult<Habit> {
    let weekdays_json = serialize_weekdays_json(&habit.weekdays)?;
    let rest_days_json = serialize_weekdays_json(&habit.rest_days)?;

    let rows = tx
        .execute(
            "UPDATE habits SET
                area_id = ?1,
                goal_id = ?2,
                project_id = ?3,
                name = ?4,
                description = ?5,
                frequency = ?6,
                target_count = ?7,
                target_value = ?8,
                min_threshold = ?9,
                unit = ?10,
                weekdays_json = ?11,
                rest_days_json = ?12,
                interval_value = ?13,
                start_date = ?14,
                end_date = ?15,
                reminder_time = ?16,
                status = ?17,
                updated_at = ?18,
                version = version + 1
             WHERE id = ?19 AND deleted_at IS NULL AND version = ?20",
            params![
                habit.area_id,
                habit.goal_id,
                habit.project_id,
                habit.name,
                habit.description,
                habit.frequency.as_str(),
                habit.target_count,
                habit.target_value,
                habit.min_threshold,
                habit.unit,
                weekdays_json,
                rest_days_json,
                habit.interval_value,
                habit.start_date,
                habit.end_date,
                habit.reminder_time,
                habit.status.as_str(),
                habit.updated_at,
                habit.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit was modified concurrently.".into(),
        ));
    }

    get_habit(tx, &habit.id, false)
}

pub fn soft_delete_habit(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<Habit> {
    let rows = tx
        .execute(
            "UPDATE habits
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit was modified concurrently.".into(),
        ));
    }

    get_habit(tx, id, true)
}

pub fn restore_habit(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<Habit> {
    let rows = tx
        .execute(
            "UPDATE habits
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit was modified concurrently.".into(),
        ));
    }

    get_habit(tx, id, false)
}

pub fn insert_habit_log(tx: &Transaction<'_>, log: &HabitLog) -> AppResult<HabitLog> {
    tx.execute(
        "INSERT INTO habit_logs (
            id, habit_id, log_date, status, numeric_value, duration_seconds, note,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            log.id,
            log.habit_id,
            log.log_date,
            log.status.as_str(),
            log.numeric_value,
            log.duration_seconds,
            log.note,
            log.created_at,
            log.updated_at,
            log.deleted_at,
            log.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get_habit_log(tx, &log.id, false)
}

pub fn get_habit_log(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<HabitLog> {
    let sql = if include_deleted {
        format!("SELECT {HABIT_LOG_SELECT_COLUMNS} FROM habit_logs WHERE id = ?1")
    } else {
        format!(
            "SELECT {HABIT_LOG_SELECT_COLUMNS} FROM habit_logs WHERE id = ?1 AND deleted_at IS NULL"
        )
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    stmt.query_row(params![id], map_habit_log_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Habit log not found.".into())
            }
            other => map_sqlite_error(other),
        })?
}

pub fn list_active_logs_for_habit_date(
    conn: &Connection,
    habit_id: &str,
    log_date: &str,
) -> AppResult<Vec<HabitLog>> {
    let sql = format!(
        "SELECT {HABIT_LOG_SELECT_COLUMNS}
         FROM habit_logs
         WHERE habit_id = ?1 AND log_date = ?2 AND deleted_at IS NULL
         ORDER BY created_at ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![habit_id, log_date], map_habit_log_row)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn list_habit_logs(conn: &Connection, filter: &HabitLogFilter) -> AppResult<Vec<HabitLog>> {
    let mut clauses: Vec<&'static str> = vec!["habit_id = ?"];
    let mut values: Vec<Value> = vec![Value::Text(filter.habit_id.clone())];

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL");
    }
    if let Some(ref from) = filter.date_from {
        clauses.push("log_date >= ?");
        values.push(Value::Text(from.clone()));
    }
    if let Some(ref to) = filter.date_to {
        clauses.push("log_date <= ?");
        values.push(Value::Text(to.clone()));
    }

    let sql = format!(
        "SELECT {HABIT_LOG_SELECT_COLUMNS}
         FROM habit_logs
         WHERE {}
         ORDER BY log_date DESC, created_at DESC, id DESC",
        clauses.join(" AND ")
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params_from_iter(values), map_habit_log_row)
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sqlite_error)??);
    }
    Ok(out)
}

pub fn update_habit_log(
    tx: &Transaction<'_>,
    log: &HabitLog,
    expected_version: i32,
) -> AppResult<HabitLog> {
    let rows = tx
        .execute(
            "UPDATE habit_logs
             SET numeric_value = ?1, duration_seconds = ?2, note = ?3, updated_at = ?4, version = version + 1
             WHERE id = ?5 AND deleted_at IS NULL AND version = ?6",
            params![
                log.numeric_value,
                log.duration_seconds,
                log.note,
                log.updated_at,
                log.id,
                expected_version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit log was modified concurrently.".into(),
        ));
    }

    get_habit_log(tx, &log.id, false)
}

pub fn soft_delete_habit_log(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<HabitLog> {
    let rows = tx
        .execute(
            "UPDATE habit_logs
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit log was modified concurrently.".into(),
        ));
    }

    get_habit_log(tx, id, true)
}

pub fn restore_habit_log(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<HabitLog> {
    let rows = tx
        .execute(
            "UPDATE habit_logs
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if rows == 0 {
        return Err(AppError::Validation(
            "Habit log was modified concurrently.".into(),
        ));
    }

    get_habit_log(tx, id, false)
}

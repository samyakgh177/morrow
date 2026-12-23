use rusqlite::{Connection, Transaction, params};

use crate::domain::error::AppResult;
use crate::domain::task::{TaskEvent, TaskEventType};
use crate::infrastructure::error_map::map_sqlite_error;

/// Appends an immutable audit event row to `task_events`.
pub fn insert(tx: &Transaction<'_>, event: &TaskEvent) -> AppResult<()> {
    tx.prepare_cached(
        "INSERT INTO task_events (
            id, task_execution_id, event_type, old_value, new_value, occurred_at, device_id
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .map_err(map_sqlite_error)?
    .execute(params![
        event.id,
        event.task_execution_id,
        event.event_type.as_str(),
        event.old_value,
        event.new_value,
        event.occurred_at,
        event.device_id,
    ])
    .map_err(map_sqlite_error)?;
    Ok(())
}

/// Lists immutable audit events for a task execution in chronological order.
pub fn list_for_task(conn: &Connection, task_execution_id: &str) -> AppResult<Vec<TaskEvent>> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT id, task_execution_id, event_type, old_value, new_value, occurred_at, device_id
             FROM task_events
             WHERE task_execution_id = ?1
             ORDER BY occurred_at ASC, rowid ASC",
        )
        .map_err(map_sqlite_error)?;

    let mapped = stmt
        .query_map(params![task_execution_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    let mut events = Vec::new();
    for item in mapped {
        let (id, task_id, event_type_str, old_value, new_value, occurred_at, device_id) =
            item.map_err(map_sqlite_error)?;
        events.push(TaskEvent {
            id,
            task_execution_id: task_id,
            event_type: TaskEventType::from_db(&event_type_str)?,
            old_value,
            new_value,
            occurred_at,
            device_id,
        });
    }
    Ok(events)
}

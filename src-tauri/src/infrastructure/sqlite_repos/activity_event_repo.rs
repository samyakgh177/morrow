use rusqlite::{Connection, Transaction, params};

use crate::domain::activity::ActivityEvent;
use crate::domain::error::AppResult;
use crate::infrastructure::error_map::map_sqlite_error;

/// Appends an immutable cross-domain audit event row to `activity_events`.
pub fn insert(tx: &Transaction<'_>, event: &ActivityEvent) -> AppResult<()> {
    tx.execute(
        "INSERT INTO activity_events (
            id, entity_type, entity_id, event_type, old_value, new_value, occurred_at, device_id
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            event.id,
            event.entity_type,
            event.entity_id,
            event.event_type,
            event.old_value,
            event.new_value,
            event.occurred_at,
            event.device_id,
        ],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

/// Lists immutable audit events for `(entity_type, entity_id)` in chronological insertion order.
pub fn list_for_entity(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> AppResult<Vec<ActivityEvent>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, entity_type, entity_id, event_type, old_value, new_value, occurred_at, device_id
             FROM activity_events
             WHERE entity_type = ?1 AND entity_id = ?2
             ORDER BY occurred_at ASC, rowid ASC",
        )
        .map_err(map_sqlite_error)?;

    let mapped = stmt
        .query_map(params![entity_type, entity_id], |r| {
            Ok(ActivityEvent {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                event_type: r.get(3)?,
                old_value: r.get(4)?,
                new_value: r.get(5)?,
                occurred_at: r.get(6)?,
                device_id: r.get(7)?,
            })
        })
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        out.push(item.map_err(map_sqlite_error)?);
    }
    Ok(out)
}

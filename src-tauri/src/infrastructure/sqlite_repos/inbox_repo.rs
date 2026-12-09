use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};

use crate::domain::error::{AppError, AppResult};
use crate::domain::inbox::{
    ConvertedEntityType, InboxFilter, InboxItem, InboxItemType, InboxStatus,
};
use crate::domain::settings::Priority;
use crate::infrastructure::error_map::map_sqlite_error;

const INBOX_SELECT_COLUMNS: &str = "
    id, item_type, title, body, status,
    scheduled_date, priority,
    converted_entity_type, converted_entity_id,
    created_at, updated_at, deleted_at, version
";

/// Inserts a new Inbox item row.
pub fn insert(tx: &Transaction<'_>, item: &InboxItem) -> AppResult<InboxItem> {
    tx.execute(
        "INSERT INTO inbox_items (
            id, item_type, title, body, status,
            scheduled_date, priority,
            converted_entity_type, converted_entity_id,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            item.id,
            item.item_type.as_str(),
            item.title,
            item.body,
            item.status.as_str(),
            item.scheduled_date,
            item.priority.map(Priority::as_str),
            item.converted_entity_type.map(ConvertedEntityType::as_str),
            item.converted_entity_id,
            item.created_at,
            item.updated_at,
            item.deleted_at,
            item.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get(tx, &item.id, false)
}

/// Reads an Inbox item by ID.
pub fn get(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<InboxItem> {
    let sql = if include_deleted {
        format!("SELECT {INBOX_SELECT_COLUMNS} FROM inbox_items WHERE id = ?1")
    } else {
        format!(
            "SELECT {INBOX_SELECT_COLUMNS} FROM inbox_items WHERE id = ?1 AND deleted_at IS NULL"
        )
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let raw = stmt
        .query_row(params![id], RawInboxRow::from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Inbox item not found.".into())
            }
            other => map_sqlite_error(other),
        })?;

    raw.into_domain()
}

/// Lists Inbox items matching `filter` using parameterized SQL.
pub fn list(conn: &Connection, filter: &InboxFilter) -> AppResult<Vec<InboxItem>> {
    let mut clauses: Vec<&'static str> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL");
    }
    if let Some(status) = filter.status {
        clauses.push("status = ?");
        values.push(Value::Text(status.as_str().to_string()));
    }
    if let Some(item_type) = filter.item_type {
        clauses.push("item_type = ?");
        values.push(Value::Text(item_type.as_str().to_string()));
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };

    let sql = format!(
        "SELECT {INBOX_SELECT_COLUMNS}
         FROM inbox_items
         {where_sql}
         ORDER BY created_at DESC, id DESC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params_from_iter(values), RawInboxRow::from_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

/// Updates an active Inbox item with optimistic `version = version + 1`.
pub fn update(tx: &Transaction<'_>, item: &InboxItem) -> AppResult<InboxItem> {
    let affected = tx
        .execute(
            "UPDATE inbox_items SET
                item_type = ?1,
                title = ?2,
                body = ?3,
                status = ?4,
                scheduled_date = ?5,
                priority = ?6,
                converted_entity_type = ?7,
                converted_entity_id = ?8,
                updated_at = ?9,
                version = version + 1
             WHERE id = ?10 AND deleted_at IS NULL AND version = ?11",
            params![
                item.item_type.as_str(),
                item.title,
                item.body,
                item.status.as_str(),
                item.scheduled_date,
                item.priority.map(Priority::as_str),
                item.converted_entity_type.map(ConvertedEntityType::as_str),
                item.converted_entity_id,
                item.updated_at,
                item.id,
                item.version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Inbox item could not be updated (missing, deleted, or modified concurrently).".into(),
        ));
    }

    get(tx, &item.id, false)
}

/// Soft-deletes an active Inbox item while preserving capture history.
pub fn soft_delete(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE inbox_items
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Inbox item could not be deleted (missing, already deleted, or modified concurrently)."
                .into(),
        ));
    }
    Ok(())
}

/// Restores a soft-deleted Inbox item and increments `version`.
pub fn restore(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<InboxItem> {
    let affected = tx
        .execute(
            "UPDATE inbox_items
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Inbox item could not be restored (missing, not deleted, or modified concurrently)."
                .into(),
        ));
    }

    get(tx, id, false)
}

struct RawInboxRow {
    id: String,
    item_type: String,
    title: String,
    body: Option<String>,
    status: String,
    scheduled_date: Option<String>,
    priority: Option<String>,
    converted_entity_type: Option<String>,
    converted_entity_id: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    version: i32,
}

impl RawInboxRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            item_type: r.get(1)?,
            title: r.get(2)?,
            body: r.get(3)?,
            status: r.get(4)?,
            scheduled_date: r.get(5)?,
            priority: r.get(6)?,
            converted_entity_type: r.get(7)?,
            converted_entity_id: r.get(8)?,
            created_at: r.get(9)?,
            updated_at: r.get(10)?,
            deleted_at: r.get(11)?,
            version: r.get(12)?,
        })
    }

    fn into_domain(self) -> AppResult<InboxItem> {
        let priority = match self.priority {
            Some(ref p) => Some(Priority::from_db(p)?),
            None => None,
        };
        let converted_entity_type = match self.converted_entity_type {
            Some(ref t) => Some(ConvertedEntityType::from_db(t)?),
            None => None,
        };

        Ok(InboxItem {
            id: self.id,
            item_type: InboxItemType::from_db(&self.item_type)?,
            title: self.title,
            body: self.body,
            status: InboxStatus::from_db(&self.status)?,
            scheduled_date: self.scheduled_date,
            priority,
            converted_entity_type,
            converted_entity_id: self.converted_entity_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
            version: self.version,
        })
    }
}

use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};

use crate::domain::error::{AppError, AppResult};
use crate::domain::note::{Note, NoteFilter, NoteStatus};
use crate::infrastructure::error_map::map_sqlite_error;

const NOTE_SELECT_COLUMNS: &str = "
    id, title, body, status, is_pinned,
    area_id, project_id, goal_id, inbox_item_id, daily_review_id,
    created_at, updated_at, deleted_at, version
";

/// Inserts a new Markdown note row.
pub fn insert(tx: &Transaction<'_>, note: &Note) -> AppResult<Note> {
    tx.execute(
        "INSERT INTO notes (
            id, title, body, status, is_pinned,
            area_id, project_id, goal_id, inbox_item_id, daily_review_id,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            note.id,
            note.title,
            note.body,
            note.status.as_str(),
            i32::from(note.is_pinned),
            note.area_id,
            note.project_id,
            note.goal_id,
            note.inbox_item_id,
            note.daily_review_id,
            note.created_at,
            note.updated_at,
            note.deleted_at,
            note.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get(tx, &note.id, false)
}

/// Reads a single Markdown note by ID.
pub fn get(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<Note> {
    let sql = if include_deleted {
        format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes WHERE id = ?1")
    } else {
        format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes WHERE id = ?1 AND deleted_at IS NULL")
    };

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let raw = stmt
        .query_row(params![id], RawNoteRow::from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("Note not found.".into()),
            other => map_sqlite_error(other),
        })?;

    raw.into_domain()
}

/// Lists Markdown notes matching `filter` using parameterized SQL, pinned first.
pub fn list(conn: &Connection, filter: &NoteFilter) -> AppResult<Vec<Note>> {
    let mut clauses: Vec<&'static str> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if !filter.include_deleted.unwrap_or(false) {
        clauses.push("deleted_at IS NULL");
    }
    if let Some(status) = filter.status {
        clauses.push("status = ?");
        values.push(Value::Text(status.as_str().to_string()));
    }
    if let Some(is_pinned) = filter.is_pinned {
        clauses.push("is_pinned = ?");
        values.push(Value::Integer(i64::from(i32::from(is_pinned))));
    }
    if let Some(ref review_id) = filter.daily_review_id {
        let trimmed = review_id.trim();
        if !trimmed.is_empty() {
            clauses.push("daily_review_id = ?");
            values.push(Value::Text(trimmed.to_string()));
        }
    }
    if let Some(ref query) = filter.search {
        let trimmed = query.trim();
        if !trimmed.is_empty() {
            clauses.push("(instr(lower(title), lower(?)) > 0 OR instr(lower(body), lower(?)) > 0)");
            values.push(Value::Text(trimmed.to_string()));
            values.push(Value::Text(trimmed.to_string()));
        }
    }

    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };

    let sql = format!(
        "SELECT {NOTE_SELECT_COLUMNS}
         FROM notes
         {where_sql}
         ORDER BY is_pinned DESC, updated_at DESC, created_at DESC, id DESC"
    );

    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let mapped = stmt
        .query_map(params_from_iter(values), RawNoteRow::from_row)
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for item in mapped {
        let raw = item.map_err(map_sqlite_error)?;
        out.push(raw.into_domain()?);
    }
    Ok(out)
}

/// Updates an active Markdown note with optimistic `version = version + 1`.
pub fn update(tx: &Transaction<'_>, note: &Note) -> AppResult<Note> {
    let affected = tx
        .execute(
            "UPDATE notes SET
                title = ?1,
                body = ?2,
                status = ?3,
                is_pinned = ?4,
                area_id = ?5,
                project_id = ?6,
                goal_id = ?7,
                updated_at = ?8,
                version = version + 1
             WHERE id = ?9 AND deleted_at IS NULL AND version = ?10",
            params![
                note.title,
                note.body,
                note.status.as_str(),
                i32::from(note.is_pinned),
                note.area_id,
                note.project_id,
                note.goal_id,
                note.updated_at,
                note.id,
                note.version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Note could not be updated (missing, deleted, or modified concurrently).".into(),
        ));
    }

    get(tx, &note.id, false)
}

/// Soft-deletes an active Markdown note while preserving audit history.
pub fn soft_delete(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE notes
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Note could not be deleted (missing, already deleted, or modified concurrently)."
                .into(),
        ));
    }
    Ok(())
}

/// Restores a soft-deleted Markdown note and increments `version`.
pub fn restore(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    restored_at: &str,
) -> AppResult<Note> {
    let affected = tx
        .execute(
            "UPDATE notes
             SET deleted_at = NULL, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NOT NULL AND version = ?3",
            params![restored_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Note could not be restored (missing, not deleted, or modified concurrently).".into(),
        ));
    }

    get(tx, id, false)
}

/// Links an active note to a daily review with optimistic `version = version + 1`.
pub fn set_daily_review_link(
    tx: &Transaction<'_>,
    note_id: &str,
    daily_review_id: Option<&str>,
    expected_version: i32,
    updated_at: &str,
) -> AppResult<Note> {
    let affected = tx
        .execute(
            "UPDATE notes
             SET daily_review_id = ?1, updated_at = ?2, version = version + 1
             WHERE id = ?3 AND deleted_at IS NULL AND version = ?4",
            params![daily_review_id, updated_at, note_id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Note could not be updated (missing, deleted, or modified concurrently).".into(),
        ));
    }

    get(tx, note_id, false)
}

/// Clears `daily_review_id` on all active notes linked to `review_id` without deleting them.
pub fn clear_daily_review_links(tx: &Transaction<'_>, review_id: &str) -> AppResult<()> {
    tx.execute(
        "UPDATE notes SET daily_review_id = NULL WHERE daily_review_id = ?1",
        params![review_id],
    )
    .map_err(map_sqlite_error)?;
    Ok(())
}

struct RawNoteRow {
    id: String,
    title: String,
    body: String,
    status: String,
    is_pinned: i32,
    area_id: Option<String>,
    project_id: Option<String>,
    goal_id: Option<String>,
    inbox_item_id: Option<String>,
    daily_review_id: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    version: i32,
}

impl RawNoteRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            title: r.get(1)?,
            body: r.get(2)?,
            status: r.get(3)?,
            is_pinned: r.get(4)?,
            area_id: r.get(5)?,
            project_id: r.get(6)?,
            goal_id: r.get(7)?,
            inbox_item_id: r.get(8)?,
            daily_review_id: r.get(9)?,
            created_at: r.get(10)?,
            updated_at: r.get(11)?,
            deleted_at: r.get(12)?,
            version: r.get(13)?,
        })
    }

    fn into_domain(self) -> AppResult<Note> {
        Ok(Note {
            id: self.id,
            title: self.title,
            body: self.body,
            status: NoteStatus::from_db(&self.status)?,
            is_pinned: self.is_pinned != 0,
            area_id: self.area_id,
            project_id: self.project_id,
            goal_id: self.goal_id,
            inbox_item_id: self.inbox_item_id,
            daily_review_id: self.daily_review_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
            version: self.version,
        })
    }
}

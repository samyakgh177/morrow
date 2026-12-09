use rusqlite::{Connection, Row, Transaction, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::journal::DailyReview;
use crate::infrastructure::error_map::map_sqlite_error;

const SELECT_COLUMNS: &str = "
    id, review_date, went_well, to_improve, notes,
    created_at, updated_at, deleted_at, version
";

pub fn get_by_date(conn: &Connection, review_date: &str) -> AppResult<Option<DailyReview>> {
    let sql = format!(
        "SELECT {SELECT_COLUMNS}
         FROM daily_reviews
         WHERE review_date = ?1 AND deleted_at IS NULL"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    match stmt.query_row(params![review_date], RawDailyReviewRow::from_row) {
        Ok(raw) => Ok(Some(raw.into_domain())),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(other) => Err(map_sqlite_error(other)),
    }
}

pub fn get_by_id(conn: &Connection, id: &str, include_deleted: bool) -> AppResult<DailyReview> {
    let sql = if include_deleted {
        format!("SELECT {SELECT_COLUMNS} FROM daily_reviews WHERE id = ?1")
    } else {
        format!("SELECT {SELECT_COLUMNS} FROM daily_reviews WHERE id = ?1 AND deleted_at IS NULL")
    };
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let raw = stmt
        .query_row(params![id], RawDailyReviewRow::from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound("Daily review not found.".into())
            }
            other => map_sqlite_error(other),
        })?;
    Ok(raw.into_domain())
}

pub fn list_recent(conn: &Connection, limit: i32, offset: i32) -> AppResult<Vec<DailyReview>> {
    let bounded_limit = limit.clamp(1, 200);
    let bounded_offset = offset.max(0);
    let sql = format!(
        "SELECT {SELECT_COLUMNS}
         FROM daily_reviews
         WHERE deleted_at IS NULL
         ORDER BY review_date DESC, id DESC
         LIMIT ?1 OFFSET ?2"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(
            params![bounded_limit, bounded_offset],
            RawDailyReviewRow::from_row,
        )
        .map_err(map_sqlite_error)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item.map_err(map_sqlite_error)?.into_domain());
    }
    Ok(out)
}

pub fn insert(tx: &Transaction<'_>, review: &DailyReview) -> AppResult<DailyReview> {
    tx.execute(
        "INSERT INTO daily_reviews (
            id, review_date, went_well, to_improve, notes,
            created_at, updated_at, deleted_at, version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            review.id,
            review.review_date,
            review.went_well,
            review.to_improve,
            review.notes,
            review.created_at,
            review.updated_at,
            review.deleted_at,
            review.version,
        ],
    )
    .map_err(map_sqlite_error)?;

    get_by_id(tx, &review.id, false)
}

pub fn update(tx: &Transaction<'_>, review: &DailyReview) -> AppResult<DailyReview> {
    let affected = tx
        .execute(
            "UPDATE daily_reviews SET
                went_well = ?1,
                to_improve = ?2,
                notes = ?3,
                updated_at = ?4,
                version = version + 1
             WHERE id = ?5 AND deleted_at IS NULL AND version = ?6",
            params![
                review.went_well,
                review.to_improve,
                review.notes,
                review.updated_at,
                review.id,
                review.version,
            ],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Daily review was modified concurrently or deleted. Reload and try again.".into(),
        ));
    }

    get_by_id(tx, &review.id, false)
}

pub fn soft_delete(
    tx: &Transaction<'_>,
    id: &str,
    expected_version: i32,
    deleted_at: &str,
) -> AppResult<()> {
    let affected = tx
        .execute(
            "UPDATE daily_reviews
             SET deleted_at = ?1, updated_at = ?1, version = version + 1
             WHERE id = ?2 AND deleted_at IS NULL AND version = ?3",
            params![deleted_at, id, expected_version],
        )
        .map_err(map_sqlite_error)?;

    if affected == 0 {
        return Err(AppError::Validation(
            "Daily review could not be deleted (missing, already deleted, or modified concurrently)."
                .into(),
        ));
    }

    Ok(())
}

struct RawDailyReviewRow {
    id: String,
    review_date: String,
    went_well: Option<String>,
    to_improve: Option<String>,
    notes: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    version: i32,
}

impl RawDailyReviewRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            review_date: r.get(1)?,
            went_well: r.get(2)?,
            to_improve: r.get(3)?,
            notes: r.get(4)?,
            created_at: r.get(5)?,
            updated_at: r.get(6)?,
            deleted_at: r.get(7)?,
            version: r.get(8)?,
        })
    }

    fn into_domain(self) -> DailyReview {
        DailyReview {
            id: self.id,
            review_date: self.review_date,
            went_well: self.went_well,
            to_improve: self.to_improve,
            notes: self.notes,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
            version: self.version,
        }
    }
}

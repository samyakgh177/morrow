use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::domain::error::{AppError, AppResult};
use crate::infrastructure::error_map::map_sqlite_error;

/// Performs an online SQLite backup from an active connection (including WAL mode)
/// and verifies the resulting database via `PRAGMA integrity_check`.
pub fn run_online_backup(src_conn: &Connection, dest_path: &Path) -> AppResult<()> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::IoError(Some(Box::new(e))))?;
    }

    let mut dest_conn = Connection::open(dest_path).map_err(map_sqlite_error)?;
    {
        let backup =
            rusqlite::backup::Backup::new(src_conn, &mut dest_conn).map_err(map_sqlite_error)?;
        backup
            .run_to_completion(100, Duration::from_millis(5), None)
            .map_err(map_sqlite_error)?;
    }

    let integrity: String = dest_conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(map_sqlite_error)?;
    if integrity != "ok" {
        return Err(AppError::BackupInvalid(
            "Backup integrity verification failed.".into(),
        ));
    }

    Ok(())
}

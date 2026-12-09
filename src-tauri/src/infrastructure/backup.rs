use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OpenFlags};

use crate::domain::backup::{
    BackupCategory, BackupIntegrityStatus, BackupMetadata, build_backup_filename,
    select_backups_to_prune,
};
use crate::domain::error::{AppError, AppResult};
use crate::infrastructure::error_map::{map_io_error, map_sqlite_error};
use crate::infrastructure::migrations::expected_tables_for_schema_version;

// Required tables per schema version are derived authoritatively from `migrations.rs`.

#[derive(Debug, Clone)]
pub struct BackupInspection {
    pub schema_version: Option<i32>,
    pub integrity_status: BackupIntegrityStatus,
    pub integrity_message: Option<String>,
}

/// Performs an online SQLite backup from an active connection (including WAL mode)
/// and verifies the resulting database via `PRAGMA integrity_check`.
pub fn run_online_backup(src_conn: &Connection, dest_path: &Path) -> AppResult<()> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(map_io_error)?;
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

/// Inspects and verifies a backup file using a separate read-only SQLite connection.
pub fn inspect_backup_file(path: &Path, max_supported_schema_version: i32) -> BackupInspection {
    let Ok(meta) = fs::metadata(path) else {
        return BackupInspection {
            schema_version: None,
            integrity_status: BackupIntegrityStatus::Invalid,
            integrity_message: Some("Backup file does not exist or is unreadable.".into()),
        };
    };

    if !meta.is_file() || meta.len() == 0 {
        return BackupInspection {
            schema_version: None,
            integrity_status: BackupIntegrityStatus::Invalid,
            integrity_message: Some("Backup file is empty or not a regular file.".into()),
        };
    }

    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let Ok(conn) = Connection::open_with_flags(path, flags) else {
        return BackupInspection {
            schema_version: None,
            integrity_status: BackupIntegrityStatus::Invalid,
            integrity_message: Some("File could not be opened as a SQLite database.".into()),
        };
    };

    let integrity_res: Result<String, _> =
        conn.query_row("PRAGMA integrity_check", [], |row| row.get(0));
    match integrity_res {
        Ok(val) if val == "ok" => {}
        Ok(val) => {
            return BackupInspection {
                schema_version: None,
                integrity_status: BackupIntegrityStatus::Invalid,
                integrity_message: Some(format!("SQLite integrity check failed: {val}")),
            };
        }
        Err(_) => {
            return BackupInspection {
                schema_version: None,
                integrity_status: BackupIntegrityStatus::Invalid,
                integrity_message: Some("File is not a valid SQLite database.".into()),
            };
        }
    }

    let schema_version: i32 = match conn.query_row("PRAGMA user_version", [], |row| row.get(0)) {
        Ok(v) => v,
        Err(_) => {
            return BackupInspection {
                schema_version: None,
                integrity_status: BackupIntegrityStatus::Invalid,
                integrity_message: Some("Could not read backup schema version.".into()),
            };
        }
    };

    if schema_version <= 0 {
        return BackupInspection {
            schema_version: Some(schema_version),
            integrity_status: BackupIntegrityStatus::Invalid,
            integrity_message: Some("Backup has an uninitialized schema version.".into()),
        };
    }

    if schema_version > max_supported_schema_version {
        return BackupInspection {
            schema_version: Some(schema_version),
            integrity_status: BackupIntegrityStatus::IncompatibleSchema,
            integrity_message: Some(format!(
                "Backup schema version ({schema_version}) is newer than this version of Morrow ({max_supported_schema_version})."
            )),
        };
    }

    let expected_tables = match expected_tables_for_schema_version(schema_version) {
        Ok(t) => t,
        Err(_) => {
            return BackupInspection {
                schema_version: Some(schema_version),
                integrity_status: BackupIntegrityStatus::Invalid,
                integrity_message: Some("Could not determine expected schema tables.".into()),
            };
        }
    };

    for table in expected_tables {
        let exists: Result<i64, _> = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [&table],
            |row| row.get(0),
        );
        match exists {
            Ok(1) => {}
            _ => {
                return BackupInspection {
                    schema_version: Some(schema_version),
                    integrity_status: BackupIntegrityStatus::Invalid,
                    integrity_message: Some(format!(
                        "Backup (schema v{schema_version}) is missing required Morrow table '{table}'."
                    )),
                };
            }
        }
    }

    BackupInspection {
        schema_version: Some(schema_version),
        integrity_status: BackupIntegrityStatus::Valid,
        integrity_message: None,
    }
}

/// Resolves a collision-free backup filename and path inside `backups_dir`.
pub fn resolve_unique_backup_path(
    backups_dir: &Path,
    category: BackupCategory,
    now_utc: DateTime<Utc>,
    logical_date: Option<NaiveDate>,
) -> AppResult<(String, PathBuf)> {
    fs::create_dir_all(backups_dir).map_err(map_io_error)?;
    for idx in 0..1000 {
        let filename = build_backup_filename(category, now_utc, logical_date, idx);
        let path = backups_dir.join(&filename);
        if !path.exists() {
            return Ok((filename, path));
        }
    }
    Err(AppError::IoError(None))
}

/// Builds `BackupMetadata` from an existing backup file on disk.
pub fn read_backup_metadata(
    path: &Path,
    filename: &str,
    category: BackupCategory,
    max_supported_schema_version: i32,
) -> AppResult<BackupMetadata> {
    let fs_meta = fs::metadata(path).map_err(map_io_error)?;
    let created_at = fs_meta
        .created()
        .or_else(|_| fs_meta.modified())
        .map(DateTime::<Utc>::from)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_else(|_| Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    let inspection = inspect_backup_file(path, max_supported_schema_version);

    Ok(BackupMetadata {
        id: filename.to_string(),
        filename: filename.to_string(),
        category,
        created_at,
        size_bytes: fs_meta.len() as f64,
        schema_version: inspection.schema_version,
        integrity_status: inspection.integrity_status,
        integrity_message: inspection.integrity_message,
    })
}

/// Lists all recognized backup files in `backups_dir`, sorted newest-first.
pub fn list_backup_files(
    backups_dir: &Path,
    max_supported_schema_version: i32,
) -> AppResult<Vec<BackupMetadata>> {
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(backups_dir).map_err(map_io_error)?;
    let mut items = Vec::new();
    for entry in entries {
        let entry = entry.map_err(map_io_error)?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !filename.ends_with(".sqlite") {
            continue;
        }
        let Some(category) = BackupCategory::from_filename(filename) else {
            continue;
        };

        if let Ok(meta) =
            read_backup_metadata(&path, filename, category, max_supported_schema_version)
        {
            items.push(meta);
        }
    }

    items.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.filename.cmp(&a.filename))
    });

    Ok(items)
}

/// Creates a backup from `src_conn`, verifies it on a separate read-only connection,
/// and returns its metadata. Removes the file if verification fails.
pub fn create_verified_backup_from_conn(
    src_conn: &Connection,
    backups_dir: &Path,
    category: BackupCategory,
    now_utc: DateTime<Utc>,
    logical_date: Option<NaiveDate>,
    max_supported_schema_version: i32,
) -> AppResult<BackupMetadata> {
    let (filename, path) =
        resolve_unique_backup_path(backups_dir, category, now_utc, logical_date)?;

    if let Err(err) = run_online_backup(src_conn, &path) {
        let _ = fs::remove_file(&path);
        return Err(err);
    }

    let meta = read_backup_metadata(&path, &filename, category, max_supported_schema_version)?;
    if meta.integrity_status != BackupIntegrityStatus::Valid {
        let _ = fs::remove_file(&path);
        return Err(AppError::BackupInvalid(
            meta.integrity_message
                .unwrap_or_else(|| "Backup verification failed.".into()),
        ));
    }

    Ok(meta)
}

/// Prunes old backups for `category`, never deleting `manual-*` or `protected_filename`.
pub fn prune_category_backups(
    backups_dir: &Path,
    category: BackupCategory,
    keep_count: usize,
    max_supported_schema_version: i32,
    protected_filename: Option<&str>,
) -> AppResult<Vec<String>> {
    if !category.is_auto_pruned() {
        return Ok(Vec::new());
    }
    let backups = list_backup_files(backups_dir, max_supported_schema_version)?;
    let to_delete = select_backups_to_prune(&backups, category, keep_count);
    let mut deleted = Vec::new();
    for filename in to_delete {
        if protected_filename == Some(filename.as_str()) {
            continue;
        }
        let path = backups_dir.join(&filename);
        if fs::remove_file(&path).is_ok() {
            deleted.push(filename);
        }
    }
    Ok(deleted)
}

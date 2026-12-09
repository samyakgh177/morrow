use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, params};

use crate::domain::backup::{BackupCategory, BackupMetadata, SAFETY_BACKUP_RETENTION_COUNT};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::infrastructure::backup::{
    create_verified_backup_from_conn, prune_category_backups, run_online_backup,
};
use crate::infrastructure::error_map::{map_io_error, map_sqlite_error};
use crate::infrastructure::id::UuidV7Generator;
use crate::infrastructure::migrations::{
    LATEST_SCHEMA_VERSION, current_schema_version, run_migrations,
};

const PENDING_DEVICE_ID_SENTINEL: &str = "__PENDING_DEVICE_ID__";

/// Documented fallback IANA timezone when host timezone detection fails or is unrecognized.
pub const FALLBACK_TIMEZONE: &str = "UTC";

/// Detects the host operating system's local IANA timezone name.
pub fn detect_system_iana_timezone() -> Option<String> {
    iana_time_zone::get_timezone().ok()
}

/// Validates a detected timezone string against `chrono_tz::Tz`, falling back to `UTC`.
pub fn resolve_initial_timezone<F>(detector: F) -> String
where
    F: FnOnce() -> Option<String>,
{
    match detector() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.parse::<Tz>().is_ok() {
                trimmed.to_string()
            } else {
                FALLBACK_TIMEZONE.to_string()
            }
        }
        None => FALLBACK_TIMEZONE.to_string(),
    }
}

/// RAII guard restoring `PRAGMA query_only = OFF` when a read transaction finishes or unwinds.
struct QueryOnlyGuard<'a> {
    guard: MutexGuard<'a, Connection>,
}

impl<'a> QueryOnlyGuard<'a> {
    fn enter(guard: MutexGuard<'a, Connection>) -> AppResult<Self> {
        guard
            .execute_batch("PRAGMA query_only = ON;")
            .map_err(map_sqlite_error)?;
        Ok(Self { guard })
    }
}

impl Drop for QueryOnlyGuard<'_> {
    fn drop(&mut self) {
        let _ = self.guard.execute_batch("PRAGMA query_only = OFF;");
    }
}

/// Owns the single WAL-configured SQLite connection behind a mutex and exposes consistent
/// read-snapshot and write-transaction helpers.
pub struct Database {
    db_path: PathBuf,
    conn: Mutex<Connection>,
}

impl Database {
    /// Opens or initializes a WAL-mode SQLite database at `db_path` using host timezone detection.
    pub fn open(db_path: impl AsRef<Path>) -> AppResult<Self> {
        Self::open_with_timezone_detector(db_path, detect_system_iana_timezone)
    }

    /// Opens or initializes the database with an injectable timezone detector (for deterministic tests).
    pub fn open_with_timezone_detector<F>(
        db_path: impl AsRef<Path>,
        tz_detector: F,
    ) -> AppResult<Self>
    where
        F: FnOnce() -> Option<String>,
    {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(map_io_error)?;
        }

        let mut conn = Connection::open(&db_path).map_err(map_sqlite_error)?;
        configure_connection(&conn)?;
        create_pre_migration_backup_if_needed(&conn, &db_path)?;
        run_migrations(&mut conn)?;
        initialize_first_launch_settings(&conn, &UuidV7Generator, tz_detector)?;

        Ok(Self {
            db_path,
            conn: Mutex::new(conn),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.db_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("backups")
    }

    /// Acquires the database mutex and runs `f` inside a consistent read-only `DEFERRED` transaction.
    ///
    /// Callers must never re-enter `Database` methods from inside `f` (no nested locking).
    pub fn read<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Transaction<'_>) -> AppResult<T>,
    {
        let guard = self.conn.lock().map_err(|_| AppError::DbError(None))?;
        let mut read_guard = QueryOnlyGuard::enter(guard)?;
        let tx = read_guard
            .guard
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(map_sqlite_error)?;
        let res = f(&tx);
        match res {
            Ok(val) => {
                tx.finish().map_err(map_sqlite_error)?;
                Ok(val)
            }
            Err(err) => {
                let _ = tx.rollback();
                Err(err)
            }
        }
    }

    /// Acquires the database mutex and runs `f` inside an atomic `BEGIN IMMEDIATE` transaction.
    /// Commits only on `Ok`, rolls back on `Err` or unwind, and never permits nested `Database` locking.
    pub fn transaction<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Transaction<'_>) -> AppResult<T>,
    {
        let mut guard = self.conn.lock().map_err(|_| AppError::DbError(None))?;
        let tx = guard
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sqlite_error)?;
        match f(&tx) {
            Ok(val) => {
                tx.commit().map_err(map_sqlite_error)?;
                Ok(val)
            }
            Err(err) => {
                let _ = tx.rollback();
                Err(err)
            }
        }
    }

    /// Creates a consistent online backup of the active database while holding the mutex.
    pub fn create_online_backup(&self, dest_path: &Path) -> AppResult<()> {
        let guard = self.conn.lock().map_err(|_| AppError::DbError(None))?;
        run_online_backup(&guard, dest_path)
    }

    /// Creates and verifies a categorized online backup in `backups_dir` while holding the mutex.
    pub fn create_verified_backup(
        &self,
        category: BackupCategory,
        now_utc: DateTime<Utc>,
        logical_date: Option<NaiveDate>,
    ) -> AppResult<BackupMetadata> {
        let guard = self.conn.lock().map_err(|_| AppError::DbError(None))?;
        create_verified_backup_from_conn(
            &guard,
            &self.backups_dir(),
            category,
            now_utc,
            logical_date,
            LATEST_SCHEMA_VERSION,
        )
    }

    /// Replaces the live database in-place from a validated backup file while holding the
    /// connection mutex exclusively. Creates a verified `pre-restore-*` backup first and
    /// recovers from it automatically if any post-start failure occurs.
    pub fn replace_from_backup(
        &self,
        candidate_path: &Path,
        now_utc: DateTime<Utc>,
        simulate_post_replace_failure: bool,
    ) -> AppResult<(String, i32)> {
        let mut guard = self.conn.lock().map_err(|_| AppError::DbError(None))?;
        if !guard.is_autocommit() {
            return Err(AppError::BackupInvalid(
                "Cannot restore while a database transaction is active.".into(),
            ));
        }

        let backups_dir = self.backups_dir();
        let pre_restore_meta = create_verified_backup_from_conn(
            &guard,
            &backups_dir,
            BackupCategory::PreRestore,
            now_utc,
            None,
            LATEST_SCHEMA_VERSION,
        )?;
        let pre_restore_path = backups_dir.join(&pre_restore_meta.filename);

        let replace_outcome =
            perform_in_place_replace(&mut guard, candidate_path, simulate_post_replace_failure);

        match replace_outcome {
            Ok(schema_version) => {
                let _ = prune_category_backups(
                    &backups_dir,
                    BackupCategory::PreRestore,
                    SAFETY_BACKUP_RETENTION_COUNT,
                    LATEST_SCHEMA_VERSION,
                    Some(&pre_restore_meta.filename),
                );
                Ok((pre_restore_meta.id, schema_version))
            }
            Err(restore_err) => {
                if let Err(recovery_err) =
                    perform_in_place_replace(&mut guard, &pre_restore_path, false)
                {
                    return Err(AppError::BackupInvalid(format!(
                        "Restore failed ({restore_err}) and automatic recovery also failed ({recovery_err}). Your pre-restore backup is preserved at {}.",
                        pre_restore_meta.filename
                    )));
                }
                Err(AppError::BackupInvalid(format!(
                    "Restore failed and the live database was recovered from pre-restore backup {}: {restore_err}",
                    pre_restore_meta.filename
                )))
            }
        }
    }

    /// Exposes the underlying mutex for low-level integration tests of SQLite constraints.
    pub fn raw_connection_mutex(&self) -> &Mutex<Connection> {
        &self.conn
    }
}

fn perform_in_place_replace(
    dest_conn: &mut Connection,
    src_path: &Path,
    simulate_post_replace_failure: bool,
) -> AppResult<i32> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let src_conn = Connection::open_with_flags(src_path, flags).map_err(|_| {
        AppError::BackupInvalid("Failed to open backup database for restore.".into())
    })?;

    {
        let backup =
            rusqlite::backup::Backup::new(&src_conn, dest_conn).map_err(map_sqlite_error)?;
        backup
            .run_to_completion(100, Duration::from_millis(5), None)
            .map_err(map_sqlite_error)?;
    }

    if simulate_post_replace_failure {
        return Err(AppError::BackupInvalid(
            "Simulated failure after database replacement.".into(),
        ));
    }

    configure_connection(dest_conn)?;
    run_migrations(dest_conn)?;

    let integrity: String = dest_conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(map_sqlite_error)?;
    if integrity != "ok" {
        return Err(AppError::BackupInvalid(format!(
            "Post-restore integrity check failed: {integrity}"
        )));
    }

    current_schema_version(dest_conn)
}

fn create_pre_migration_backup_if_needed(conn: &Connection, db_path: &Path) -> AppResult<()> {
    let current_ver = current_schema_version(conn)?;
    if current_ver >= LATEST_SCHEMA_VERSION {
        return Ok(());
    }

    let user_table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;

    if current_ver == 0 && user_table_count == 0 {
        return Ok(());
    }

    let backups_dir = db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("backups");
    let meta = create_verified_backup_from_conn(
        conn,
        &backups_dir,
        BackupCategory::PreMigration,
        Utc::now(),
        None,
        LATEST_SCHEMA_VERSION,
    )?;

    let _ = prune_category_backups(
        &backups_dir,
        BackupCategory::PreMigration,
        SAFETY_BACKUP_RETENTION_COUNT,
        LATEST_SCHEMA_VERSION,
        Some(&meta.filename),
    );

    Ok(())
}

pub fn configure_connection(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )
    .map_err(map_sqlite_error)
}

/// Populates `device_id` and initial local `timezone` strictly on first settings initialization.
fn initialize_first_launch_settings<F>(
    conn: &Connection,
    ids: &dyn IdGenerator,
    tz_detector: F,
) -> AppResult<()>
where
    F: FnOnce() -> Option<String>,
{
    let current_device_id: String = conn
        .query_row("SELECT device_id FROM app_settings WHERE id = 1", [], |r| {
            r.get(0)
        })
        .map_err(map_sqlite_error)?;

    if current_device_id == PENDING_DEVICE_ID_SENTINEL || current_device_id.trim().is_empty() {
        let generated_device_id = ids.next_id().to_string();
        let initial_timezone = resolve_initial_timezone(tz_detector);
        conn.execute(
            "UPDATE app_settings SET device_id = ?1, timezone = ?2 WHERE id = 1",
            params![generated_device_id, initial_timezone],
        )
        .map_err(map_sqlite_error)?;
    }

    Ok(())
}

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono_tz::Tz;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::infrastructure::backup::run_online_backup;
use crate::infrastructure::error_map::{map_io_error, map_sqlite_error};
use crate::infrastructure::id::UuidV7Generator;
use crate::infrastructure::migrations::run_migrations;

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

    /// Exposes the underlying mutex for low-level integration tests of SQLite constraints.
    pub fn raw_connection_mutex(&self) -> &Mutex<Connection> {
        &self.conn
    }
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
        .query_row(
            "SELECT device_id FROM app_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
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

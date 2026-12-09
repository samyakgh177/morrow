use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono_tz::Tz;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::infrastructure::backup::run_online_backup;
use crate::infrastructure::error_map::{map_io_error, map_pool_error, map_sqlite_error};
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

/// Manages the serialized SQLite writer connection and separate read-only connection pool.
pub struct DatabaseManager {
    db_path: PathBuf,
    writer: Mutex<Connection>,
    read_pool: Pool<SqliteConnectionManager>,
}

impl DatabaseManager {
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

        let mut writer_conn = Connection::open(&db_path).map_err(map_sqlite_error)?;
        configure_writer_connection(&writer_conn)?;
        run_migrations(&mut writer_conn)?;
        initialize_first_launch_settings(&writer_conn, &UuidV7Generator, tz_detector)?;

        let manager = SqliteConnectionManager::file(&db_path)
            .with_flags(OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .with_init(|conn| {
                conn.execute_batch(
                    "PRAGMA query_only = ON;
                     PRAGMA foreign_keys = ON;
                     PRAGMA busy_timeout = 5000;",
                )
            });

        let read_pool = Pool::builder()
            .max_size(4)
            .build(manager)
            .map_err(map_pool_error)?;

        Ok(Self {
            db_path,
            writer: Mutex::new(writer_conn),
            read_pool,
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn writer(&self) -> &Mutex<Connection> {
        &self.writer
    }

    pub fn read_pool(&self) -> &Pool<SqliteConnectionManager> {
        &self.read_pool
    }

    /// Creates a consistent online backup of the active database while holding the writer lock.
    pub fn create_online_backup(&self, dest_path: &Path) -> AppResult<()> {
        let guard = self
            .writer
            .lock()
            .map_err(|_| AppError::DbError(None))?;
        run_online_backup(&guard, dest_path)
    }
}

pub fn configure_writer_connection(conn: &Connection) -> AppResult<()> {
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

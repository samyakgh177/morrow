use std::path::{Path, PathBuf};
use std::sync::Mutex;

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags, params};

use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::infrastructure::backup::run_online_backup;
use crate::infrastructure::error_map::{map_io_error, map_pool_error, map_sqlite_error};
use crate::infrastructure::id::UuidV7Generator;
use crate::infrastructure::migrations::run_migrations;

/// Manages the serialized SQLite writer connection and separate read-only connection pool.
pub struct DatabaseManager {
    db_path: PathBuf,
    writer: Mutex<Connection>,
    read_pool: Pool<SqliteConnectionManager>,
}

impl DatabaseManager {
    /// Opens or initializes a WAL-mode SQLite database at `db_path`.
    pub fn open(db_path: impl AsRef<Path>) -> AppResult<Self> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(map_io_error)?;
        }

        let mut writer_conn = Connection::open(&db_path).map_err(map_sqlite_error)?;
        configure_writer_connection(&writer_conn)?;
        run_migrations(&mut writer_conn)?;
        ensure_device_id(&writer_conn, &UuidV7Generator)?;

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

fn ensure_device_id(conn: &Connection, ids: &dyn IdGenerator) -> AppResult<()> {
    let current: String = conn
        .query_row(
            "SELECT device_id FROM app_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .map_err(map_sqlite_error)?;

    if current == "__PENDING_DEVICE_ID__" || current.trim().is_empty() {
        let generated = ids.next_id().to_string();
        conn.execute(
            "UPDATE app_settings SET device_id = ?1 WHERE id = 1",
            params![generated],
        )
        .map_err(map_sqlite_error)?;
    }

    Ok(())
}

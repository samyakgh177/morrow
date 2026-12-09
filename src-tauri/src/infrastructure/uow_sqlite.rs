use std::sync::Arc;

use r2d2::PooledConnection;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::domain::error::{AppError, AppResult};
use crate::domain::uow::{ReadRepos, SettingsRepository, UnitOfWork, WriteRepos};
use crate::infrastructure::db::DatabaseManager;
use crate::infrastructure::error_map::{map_pool_error, map_sqlite_error};
use crate::infrastructure::sqlite_repos::settings_repo::SqliteSettingsRepo;

/// Concrete SQLite Unit-of-Work separating read-pool queries from serialized `BEGIN IMMEDIATE` writes.
pub struct SqliteUnitOfWork {
    db: Arc<DatabaseManager>,
}

impl SqliteUnitOfWork {
    pub fn new(db: Arc<DatabaseManager>) -> Self {
        Self { db }
    }
}

struct SqliteReadScope<'a> {
    settings_repo: SqliteSettingsRepo<'a>,
}

impl<'a> SqliteReadScope<'a> {
    fn new(conn: &'a Connection) -> Self {
        Self {
            settings_repo: SqliteSettingsRepo::new(conn),
        }
    }
}

impl<'a> ReadRepos for SqliteReadScope<'a> {
    fn settings(&self) -> &dyn SettingsRepository {
        &self.settings_repo
    }
}

struct SqliteWriteScope<'tx, 'conn> {
    settings_repo: SqliteSettingsRepo<'tx>,
    _phantom: std::marker::PhantomData<&'conn ()>,
}

impl<'tx, 'conn> SqliteWriteScope<'tx, 'conn> {
    fn new(tx: &'tx Transaction<'conn>) -> Self {
        Self {
            settings_repo: SqliteSettingsRepo::new(tx),
            _phantom: std::marker::PhantomData,
        }
    }
}

impl<'tx, 'conn> WriteRepos for SqliteWriteScope<'tx, 'conn> {
    fn settings(&self) -> &dyn SettingsRepository {
        &self.settings_repo
    }
}

impl UnitOfWork for SqliteUnitOfWork {
    fn read_with(&self, f: &mut dyn FnMut(&dyn ReadRepos) -> AppResult<()>) -> AppResult<()> {
        let conn: PooledConnection<SqliteConnectionManager> =
            self.db.read_pool().get().map_err(map_pool_error)?;
        let scope = SqliteReadScope::new(&conn);
        f(&scope)
    }

    fn write_with(&self, f: &mut dyn FnMut(&mut dyn WriteRepos) -> AppResult<()>) -> AppResult<()> {
        let mut guard = self
            .db
            .writer()
            .lock()
            .map_err(|_| AppError::DbError(None))?;
        let tx = guard
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sqlite_error)?;

        let result = {
            let mut scope = SqliteWriteScope::new(&tx);
            f(&mut scope)
        };

        match result {
            Ok(()) => {
                tx.commit().map_err(map_sqlite_error)?;
                Ok(())
            }
            Err(err) => {
                let _ = tx.rollback();
                Err(err)
            }
        }
    }
}

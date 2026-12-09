use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use r2d2::PooledConnection;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::domain::error::{AppError, AppResult};
use crate::domain::uow::{CommitPreparer, ReadRepos, SettingsRepository, UnitOfWork, WriteRepos};
use crate::infrastructure::db::DatabaseManager;
use crate::infrastructure::error_map::{map_pool_error, map_sqlite_error};
use crate::infrastructure::sqlite_repos::settings_repo::SqliteSettingsRepo;

/// Concrete SQLite Unit-of-Work separating read-pool queries from panic-safe serialized writes.
pub struct SqliteUnitOfWork {
    db: Arc<DatabaseManager>,
    post_commit_failures: AtomicUsize,
}

impl SqliteUnitOfWork {
    pub fn new(db: Arc<DatabaseManager>) -> Self {
        Self {
            db,
            post_commit_failures: AtomicUsize::new(0),
        }
    }

    /// Number of isolated post-commit hook panics observed on this Unit-of-Work instance.
    pub fn post_commit_failure_count(&self) -> usize {
        self.post_commit_failures.load(Ordering::SeqCst)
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
    commit_preparers: Vec<Box<dyn CommitPreparer>>,
    post_commit_hooks: Vec<Box<dyn FnOnce() + Send>>,
    _phantom: std::marker::PhantomData<&'conn ()>,
}

impl<'tx, 'conn> SqliteWriteScope<'tx, 'conn> {
    fn new(tx: &'tx Transaction<'conn>) -> Self {
        Self {
            settings_repo: SqliteSettingsRepo::new(tx),
            commit_preparers: Vec::new(),
            post_commit_hooks: Vec::new(),
            _phantom: std::marker::PhantomData,
        }
    }

    fn take_callbacks(
        self,
    ) -> (
        Vec<Box<dyn CommitPreparer>>,
        Vec<Box<dyn FnOnce() + Send>>,
    ) {
        (self.commit_preparers, self.post_commit_hooks)
    }
}

impl<'tx, 'conn> WriteRepos for SqliteWriteScope<'tx, 'conn> {
    fn settings(&self) -> &dyn SettingsRepository {
        &self.settings_repo
    }

    fn prepare_commit(&mut self, preparer: Box<dyn CommitPreparer>) {
        self.commit_preparers.push(preparer);
    }

    fn on_commit(&mut self, hook: Box<dyn FnOnce() + Send>) {
        self.post_commit_hooks.push(hook);
    }
}

fn commit_with_preparers(
    preparers: &mut Vec<Box<dyn CommitPreparer>>,
    commit_fn: &mut dyn FnMut() -> AppResult<()>,
) -> AppResult<()> {
    if let Some(preparer) = preparers.pop() {
        preparer.around_commit(&mut || commit_with_preparers(preparers, commit_fn))
    } else {
        commit_fn()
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

        let mut preparers: Vec<Box<dyn CommitPreparer>> = Vec::new();
        let mut hooks: Vec<Box<dyn FnOnce() + Send>> = Vec::new();

        // Catch any panic inside the write closure before it unwinds through `guard`
        // (which would poison the writer mutex) and explicitly roll back the transaction.
        let closure_outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let mut scope = SqliteWriteScope::new(&tx);
            let res = f(&mut scope);
            let (p, h) = scope.take_callbacks();
            preparers = p;
            hooks = h;
            res
        }));

        match closure_outcome {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                let _ = tx.rollback();
                return Err(err);
            }
            Err(_) => {
                let _ = tx.rollback();
                return Err(AppError::TransactionPanicked);
            }
        }

        let mut tx_opt = Some(tx);
        let commit_outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            commit_with_preparers(&mut preparers, &mut || {
                let tx_to_commit = tx_opt
                    .take()
                    .expect("commit_fn must be invoked at most once");
                tx_to_commit.commit().map_err(map_sqlite_error)
            })
        }));

        match commit_outcome {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                if let Some(uncommitted) = tx_opt.take() {
                    let _ = uncommitted.rollback();
                }
                return Err(err);
            }
            Err(_) => {
                if let Some(uncommitted) = tx_opt.take() {
                    let _ = uncommitted.rollback();
                }
                return Err(AppError::TransactionPanicked);
            }
        }

        // The SQLite transaction is now durably committed. Isolate every post-commit hook
        // so one panic cannot poison the writer mutex, skip remaining hooks, or report rollback.
        for hook in hooks {
            if std::panic::catch_unwind(AssertUnwindSafe(hook)).is_err() {
                self.post_commit_failures.fetch_add(1, Ordering::SeqCst);
                eprintln!(
                    "Morrow warning: isolated panic in post-commit hook after transaction commit"
                );
            }
        }

        Ok(())
    }
}

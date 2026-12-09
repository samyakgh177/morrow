use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use r2d2::PooledConnection;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::domain::error::{AppError, AppResult};
use crate::domain::uow::{
    CommitPreparer, PreparedCommit, ReadRepos, SettingsRepository, UnitOfWork, WriteReport,
    WriteRepos,
};
use crate::infrastructure::db::DatabaseManager;
use crate::infrastructure::error_map::{map_pool_error, map_sqlite_error};
use crate::infrastructure::sqlite_repos::settings_repo::SqliteSettingsRepo;

type WarningReporter = Arc<dyn Fn(&str) + Send + Sync>;

fn default_warning_reporter(msg: &str) {
    // Use fallible Write::write_all instead of eprintln! so stderr I/O failures cannot panic.
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(msg.as_bytes());
    let _ = stderr.write_all(b"\n");
}

/// Concrete SQLite Unit-of-Work separating read-pool queries from panic-safe serialized writes.
pub struct SqliteUnitOfWork {
    db: Arc<DatabaseManager>,
    publication_failures: AtomicUsize,
    post_commit_failures: AtomicUsize,
    warning_reporter: WarningReporter,
}

impl SqliteUnitOfWork {
    pub fn new(db: Arc<DatabaseManager>) -> Self {
        Self {
            db,
            publication_failures: AtomicUsize::new(0),
            post_commit_failures: AtomicUsize::new(0),
            warning_reporter: Arc::new(default_warning_reporter),
        }
    }

    /// Constructs a Unit-of-Work with a custom warning reporter (used to verify non-panicking reporting).
    pub fn with_warning_reporter(db: Arc<DatabaseManager>, warning_reporter: WarningReporter) -> Self {
        Self {
            db,
            publication_failures: AtomicUsize::new(0),
            post_commit_failures: AtomicUsize::new(0),
            warning_reporter,
        }
    }

    /// Number of isolated post-commit publication panics observed on this Unit-of-Work instance.
    pub fn publication_failure_count(&self) -> usize {
        self.publication_failures.load(Ordering::SeqCst)
    }

    /// Number of isolated post-commit hook panics observed on this Unit-of-Work instance.
    pub fn post_commit_failure_count(&self) -> usize {
        self.post_commit_failures.load(Ordering::SeqCst)
    }

    fn emit_warning_safely(&self, msg: &str) {
        let reporter = &self.warning_reporter;
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
            reporter(msg);
        }));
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

impl UnitOfWork for SqliteUnitOfWork {
    fn read_with(&self, f: &mut dyn FnMut(&dyn ReadRepos) -> AppResult<()>) -> AppResult<()> {
        let conn: PooledConnection<SqliteConnectionManager> =
            self.db.read_pool().get().map_err(map_pool_error)?;
        let scope = SqliteReadScope::new(&conn);
        f(&scope)
    }

    fn write_with(
        &self,
        f: &mut dyn FnMut(&mut dyn WriteRepos) -> AppResult<()>,
    ) -> AppResult<WriteReport> {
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

        // Phase 1: Execute write closure with panic isolation so writer mutex is never poisoned.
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

        // Phase 2: Acquire all commit-publication synchronization BEFORE SQLite COMMIT.
        // Any error or panic here aborts before COMMIT and rolls back the transaction cleanly.
        let mut prepared_guards: Vec<Box<dyn PreparedCommit<'_>>> =
            Vec::with_capacity(preparers.len());
        for preparer in &preparers {
            let prep_outcome = std::panic::catch_unwind(AssertUnwindSafe(|| preparer.prepare()));
            match prep_outcome {
                Ok(Ok(prepared)) => prepared_guards.push(prepared),
                Ok(Err(err)) => {
                    drop(prepared_guards);
                    let _ = tx.rollback();
                    return Err(err);
                }
                Err(_) => {
                    drop(prepared_guards);
                    let _ = tx.rollback();
                    return Err(AppError::TransactionPanicked);
                }
            }
        }

        // Phase 3: Commit SQLite directly while prepared guards hold their publication locks.
        // If COMMIT fails, drop guards without publishing so in-memory state remains unchanged.
        if let Err(err) = tx.commit() {
            drop(prepared_guards);
            return Err(map_sqlite_error(err));
        }

        // Phase 4: SQLite COMMIT succeeded durably. Execute each prepared publication step and
        // each post-commit hook with per-callback panic isolation. Never claim rollback here.
        let mut report = WriteReport::default();

        for prepared in prepared_guards {
            if std::panic::catch_unwind(AssertUnwindSafe(move || prepared.publish())).is_err() {
                self.publication_failures.fetch_add(1, Ordering::SeqCst);
                report.publication_failures += 1;
                self.emit_warning_safely(
                    "Morrow warning: isolated panic in post-commit state publication after SQLite commit",
                );
            }
        }

        for hook in hooks {
            if std::panic::catch_unwind(AssertUnwindSafe(hook)).is_err() {
                self.post_commit_failures.fetch_add(1, Ordering::SeqCst);
                report.hook_failures += 1;
                self.emit_warning_safely(
                    "Morrow warning: isolated panic in post-commit hook after SQLite commit",
                );
            }
        }

        Ok(report)
    }
}

use crate::domain::error::AppResult;
use crate::domain::settings::AppSettings;

/// Repository port for reading and updating singleton application settings.
pub trait SettingsRepository {
    fn get(&self) -> AppResult<AppSettings>;
    fn update(&self, settings: &AppSettings) -> AppResult<AppSettings>;
}

/// Read-only repository scope backed by a separate read connection.
pub trait ReadRepos {
    fn settings(&self) -> &dyn SettingsRepository;
}

/// Guard holding synchronization acquired prior to SQLite `COMMIT`, providing a narrowly scoped,
/// infallible publication step once SQLite `COMMIT` succeeds.
pub trait PreparedCommit<'a> {
    /// Publishes prepared in-memory state after SQLite `COMMIT` succeeds.
    /// Implementations should be infallible and non-panicking.
    fn publish(self: Box<Self>);
}

/// Prepares synchronized in-memory publication prior to SQLite `COMMIT`.
///
/// Lifecycle inside `UnitOfWork`:
/// 1. `prepare()` runs **before** SQLite `COMMIT` while the serialized writer lock is held.
///    If `prepare()` fails or panics, SQLite `COMMIT` does not run and the transaction rolls back.
/// 2. SQLite `COMMIT` executes while all `PreparedCommit` guards remain held.
///    If `COMMIT` fails, guards are dropped without calling `publish()`.
/// 3. Once SQLite `COMMIT` succeeds, `publish()` executes on each guard before guards and the
///    writer mutex are released.
pub trait CommitPreparer: Send + Sync {
    fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>>;
}

/// Summary of post-commit side-effect outcomes for a committed write transaction.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WriteReport {
    pub publication_failures: usize,
    pub hook_failures: usize,
}

/// Combined value and post-commit report for callers inspecting side-effect reliability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitOutcome<T> {
    pub value: T,
    pub publication_failures: usize,
    pub hook_failures: usize,
}

/// Atomic read-write repository scope backed by a serialized `BEGIN IMMEDIATE` transaction.
pub trait WriteRepos {
    fn settings(&self) -> &dyn SettingsRepository;

    /// Registers a commit preparer that acquires synchronization before SQLite `COMMIT`
    /// and publishes state via an infallible `PreparedCommit::publish` after `COMMIT`.
    fn prepare_commit(&mut self, preparer: Box<dyn CommitPreparer>);

    /// Registers a best-effort side-effect callback executed **after** SQLite `COMMIT` succeeds
    /// and while the serialized writer lock is still held.
    ///
    /// ### Semantics of `on_commit`
    /// - Hooks execute **only** after the transaction commits durably; failed or panicked write
    ///   closures never invoke `on_commit` hooks.
    /// - Hooks **must not** perform critical database persistence (all DB writes belong inside the
    ///   transaction itself).
    /// - Each hook is isolated via `catch_unwind`: a panicking hook never poisons the writer mutex,
    ///   never prevents subsequent hooks from running, and never causes the already-committed
    ///   transaction to report a rollback.
    /// - Any hook panic increments the failure counter and emits a non-panicking warning so
    ///   failed side effects are observable and recoverable from SQLite state.
    fn on_commit(&mut self, hook: Box<dyn FnOnce() + Send>);
}

/// Explicit dyn-compatible Unit-of-Work boundary isolating transactions from domain/application logic.
pub trait UnitOfWork: Send + Sync {
    fn read_with(&self, f: &mut dyn FnMut(&dyn ReadRepos) -> AppResult<()>) -> AppResult<()>;
    fn write_with(
        &self,
        f: &mut dyn FnMut(&mut dyn WriteRepos) -> AppResult<()>,
    ) -> AppResult<WriteReport>;
}

/// Ergonomic typed helpers over `UnitOfWork`.
pub trait UnitOfWorkExt: UnitOfWork {
    fn read<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&dyn ReadRepos) -> AppResult<T>,
    {
        let mut func = Some(f);
        let mut result: Option<T> = None;
        self.read_with(&mut |repos| {
            let call = func.take().expect("read closure called once");
            result = Some(call(repos)?);
            Ok(())
        })?;
        Ok(result.expect("result present on Ok"))
    }

    fn write<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut dyn WriteRepos) -> AppResult<T>,
    {
        Ok(self.write_with_outcome(f)?.value)
    }

    fn write_with_outcome<F, T>(&self, f: F) -> AppResult<CommitOutcome<T>>
    where
        F: FnOnce(&mut dyn WriteRepos) -> AppResult<T>,
    {
        let mut func = Some(f);
        let mut result: Option<T> = None;
        let report = self.write_with(&mut |repos| {
            let call = func.take().expect("write closure called once");
            result = Some(call(repos)?);
            Ok(())
        })?;
        Ok(CommitOutcome {
            value: result.expect("result present on Ok"),
            publication_failures: report.publication_failures,
            hook_failures: report.hook_failures,
        })
    }
}

impl<U: UnitOfWork + ?Sized> UnitOfWorkExt for U {}

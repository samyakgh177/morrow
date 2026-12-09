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

/// Coordinates infallible in-memory publication synchronously around database commit.
///
/// Implementations acquire any publication lock before `commit_fn()` executes, apply their
/// state update only if `commit_fn()` returns `Ok(())`, and release the lock before the
/// serialized writer mutex is released.
pub trait CommitPreparer: Send {
    fn around_commit(
        self: Box<Self>,
        commit_fn: &mut dyn FnMut() -> AppResult<()>,
    ) -> AppResult<()>;
}

/// Atomic read-write repository scope backed by a serialized `BEGIN IMMEDIATE` transaction.
pub trait WriteRepos {
    fn settings(&self) -> &dyn SettingsRepository;

    /// Registers a commit participant bracketing database `COMMIT` (used for atomic lock-coordinated
    /// in-memory state publication such as `ClockConfig`).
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
    /// - Any hook panic is logged and counted so failed side effects can be inspected or recovered
    ///   by re-syncing derived in-memory state from SQLite.
    fn on_commit(&mut self, hook: Box<dyn FnOnce() + Send>);
}

/// Explicit dyn-compatible Unit-of-Work boundary isolating transactions from domain/application logic.
pub trait UnitOfWork: Send + Sync {
    fn read_with(&self, f: &mut dyn FnMut(&dyn ReadRepos) -> AppResult<()>) -> AppResult<()>;
    fn write_with(&self, f: &mut dyn FnMut(&mut dyn WriteRepos) -> AppResult<()>) -> AppResult<()>;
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
        let mut func = Some(f);
        let mut result: Option<T> = None;
        self.write_with(&mut |repos| {
            let call = func.take().expect("write closure called once");
            result = Some(call(repos)?);
            Ok(())
        })?;
        Ok(result.expect("result present on Ok"))
    }
}

impl<U: UnitOfWork + ?Sized> UnitOfWorkExt for U {}

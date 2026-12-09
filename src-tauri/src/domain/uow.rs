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

/// Atomic read-write repository scope backed by a serialized `BEGIN IMMEDIATE` transaction.
pub trait WriteRepos {
    fn settings(&self) -> &dyn SettingsRepository;

    /// Registers a hook executed strictly after transaction commit and before releasing the write lock.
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

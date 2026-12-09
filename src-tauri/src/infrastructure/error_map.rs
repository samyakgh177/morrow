use crate::domain::error::AppError;

pub fn map_sqlite_error(err: rusqlite::Error) -> AppError {
    AppError::DbError(Some(Box::new(err)))
}

pub fn map_pool_error(err: r2d2::Error) -> AppError {
    AppError::DbError(Some(Box::new(err)))
}

pub fn map_migration_error(err: rusqlite_migration::Error) -> AppError {
    AppError::MigrationFailed(Some(Box::new(err)))
}

pub fn map_io_error(err: std::io::Error) -> AppError {
    AppError::IoError(Some(Box::new(err)))
}

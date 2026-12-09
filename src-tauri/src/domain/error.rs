use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Machine-readable error codes exposed over Tauri IPC.
/// Additional feature-specific variants are added when their milestones are implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    NotFound,
    Validation,
    InvalidTransition,
    BackupInvalid,
    TimeOverlap,
    TimerAlreadyRunning,
    DbError,
    MigrationFailed,
    IoError,
}

/// User-safe error payload serialized across Tauri commands.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ErrorPayload {
    pub code: ErrorCode,
    pub message: String,
}

/// Shared application/domain error type.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    InvalidTransition(String),

    #[error("{0}")]
    BackupInvalid(String),

    #[error("{0}")]
    TimeOverlap(String),

    #[error("{0}")]
    TimerAlreadyRunning(String),

    #[error("A database error occurred.")]
    DbError(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),

    #[error("Database migration failed.")]
    MigrationFailed(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),

    #[error("A filesystem error occurred.")]
    IoError(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Validation(_) => ErrorCode::Validation,
            Self::InvalidTransition(_) => ErrorCode::InvalidTransition,
            Self::BackupInvalid(_) => ErrorCode::BackupInvalid,
            Self::TimeOverlap(_) => ErrorCode::TimeOverlap,
            Self::TimerAlreadyRunning(_) => ErrorCode::TimerAlreadyRunning,
            Self::DbError(_) => ErrorCode::DbError,
            Self::MigrationFailed(_) => ErrorCode::MigrationFailed,
            Self::IoError(_) => ErrorCode::IoError,
        }
    }

    /// Converts the error into a safe frontend payload without leaking SQL or paths.
    pub fn to_payload(&self) -> ErrorPayload {
        let message = match self {
            Self::DbError(_) => "An internal database error occurred.".to_string(),
            Self::MigrationFailed(_) => {
                "Failed to initialize or upgrade the local database.".to_string()
            }
            Self::IoError(_) => "Failed to read or write local application files.".to_string(),
            other => other.to_string(),
        };
        ErrorPayload {
            code: self.code(),
            message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_errors_map_to_safe_user_payloads() {
        let raw_sql_err = std::io::Error::other("SQLITE syntax error near /Users/secret/db");
        let db_err = AppError::DbError(Some(Box::new(raw_sql_err)));
        let payload = db_err.to_payload();
        assert_eq!(payload.code, ErrorCode::DbError);
        assert!(!payload.message.contains("SQLITE"));
        assert!(!payload.message.contains("/Users/secret"));

        let validation = AppError::Validation("Invalid timezone.".into()).to_payload();
        assert_eq!(validation.code, ErrorCode::Validation);
        assert_eq!(validation.message, "Invalid timezone.");

        let transition = AppError::InvalidTransition("Cannot transition.".into()).to_payload();
        assert_eq!(transition.code, ErrorCode::InvalidTransition);
    }
}

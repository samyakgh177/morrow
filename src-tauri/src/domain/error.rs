use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Machine-readable error codes exposed over Tauri IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    NotFound,
    Validation,
    InvalidTransition,
    TimerAlreadyRunning,
    TaskNotActive,
    TimeOverlap,
    TimeInFuture,
    PlanAlreadyActive,
    PlanNotReady,
    SessionActive,
    SessionNotFound,
    RecurrenceInvalid,
    OccurrenceAlreadyExists,
    HabitTargetInvalid,
    NoteInvalid,
    GoalInvalid,
    MilestoneInvalid,
    ProjectInvalid,
    CalendarEventInvalid,
    ImportInvalid,
    BackupInvalid,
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
    TimerAlreadyRunning(String),

    #[error("{0}")]
    TaskNotActive(String),

    #[error("{0}")]
    TimeOverlap(String),

    #[error("{0}")]
    TimeInFuture(String),

    #[error("{0}")]
    PlanAlreadyActive(String),

    #[error("{0}")]
    PlanNotReady(String),

    #[error("{0}")]
    SessionActive(String),

    #[error("{0}")]
    SessionNotFound(String),

    #[error("{0}")]
    RecurrenceInvalid(String),

    #[error("{0}")]
    OccurrenceAlreadyExists(String),

    #[error("{0}")]
    HabitTargetInvalid(String),

    #[error("{0}")]
    NoteInvalid(String),

    #[error("{0}")]
    GoalInvalid(String),

    #[error("{0}")]
    MilestoneInvalid(String),

    #[error("{0}")]
    ProjectInvalid(String),

    #[error("{0}")]
    CalendarEventInvalid(String),

    #[error("{0}")]
    ImportInvalid(String),

    #[error("{0}")]
    BackupInvalid(String),

    #[error("A database error occurred.")]
    DbError(#[source] Option<Box<dyn std::error::Error + Send + Sync>>),

    #[error("An unexpected error aborted the write transaction.")]
    TransactionPanicked,

    #[error("Clock configuration lock was poisoned.")]
    ClockLockPoisoned,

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
            Self::TimerAlreadyRunning(_) => ErrorCode::TimerAlreadyRunning,
            Self::TaskNotActive(_) => ErrorCode::TaskNotActive,
            Self::TimeOverlap(_) => ErrorCode::TimeOverlap,
            Self::TimeInFuture(_) => ErrorCode::TimeInFuture,
            Self::PlanAlreadyActive(_) => ErrorCode::PlanAlreadyActive,
            Self::PlanNotReady(_) => ErrorCode::PlanNotReady,
            Self::SessionActive(_) => ErrorCode::SessionActive,
            Self::SessionNotFound(_) => ErrorCode::SessionNotFound,
            Self::RecurrenceInvalid(_) => ErrorCode::RecurrenceInvalid,
            Self::OccurrenceAlreadyExists(_) => ErrorCode::OccurrenceAlreadyExists,
            Self::HabitTargetInvalid(_) => ErrorCode::HabitTargetInvalid,
            Self::NoteInvalid(_) => ErrorCode::NoteInvalid,
            Self::GoalInvalid(_) => ErrorCode::GoalInvalid,
            Self::MilestoneInvalid(_) => ErrorCode::MilestoneInvalid,
            Self::ProjectInvalid(_) => ErrorCode::ProjectInvalid,
            Self::CalendarEventInvalid(_) => ErrorCode::CalendarEventInvalid,
            Self::ImportInvalid(_) => ErrorCode::ImportInvalid,
            Self::BackupInvalid(_) => ErrorCode::BackupInvalid,
            Self::DbError(_) | Self::TransactionPanicked | Self::ClockLockPoisoned => {
                ErrorCode::DbError
            }
            Self::MigrationFailed(_) => ErrorCode::MigrationFailed,
            Self::IoError(_) => ErrorCode::IoError,
        }
    }

    /// Converts the error into a safe frontend payload without leaking SQL or paths.
    pub fn to_payload(&self) -> ErrorPayload {
        let message = match self {
            Self::DbError(_) => "An internal database error occurred.".to_string(),
            Self::TransactionPanicked => {
                "An unexpected internal error occurred and the transaction was rolled back."
                    .to_string()
            }
            Self::ClockLockPoisoned => {
                "Internal clock state is unavailable due to a synchronization error.".to_string()
            }
            Self::MigrationFailed(_) => "Failed to initialize or upgrade the local database.".to_string(),
            Self::IoError(_) => "Failed to read or write local application files.".to_string(),
            other => other.to_string(),
        };
        ErrorPayload {
            code: self.code(),
            message,
        }
    }
}

use std::cmp::Reverse;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::clock::ClockConfig;
use crate::domain::error::{AppError, AppResult};

pub const SAFETY_BACKUP_RETENTION_COUNT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BackupCategory {
    Manual,
    Auto,
    PreMigration,
    PreImport,
    PreRestore,
}

impl BackupCategory {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Manual => "manual-",
            Self::Auto => "auto-",
            Self::PreMigration => "pre-migration-",
            Self::PreImport => "pre-import-",
            Self::PreRestore => "pre-restore-",
        }
    }

    pub fn from_filename(filename: &str) -> Option<Self> {
        if filename.starts_with("manual-") {
            Some(Self::Manual)
        } else if filename.starts_with("auto-") {
            Some(Self::Auto)
        } else if filename.starts_with("pre-migration-") {
            Some(Self::PreMigration)
        } else if filename.starts_with("pre-import-") {
            Some(Self::PreImport)
        } else if filename.starts_with("pre-restore-") {
            Some(Self::PreRestore)
        } else {
            None
        }
    }

    pub fn is_auto_pruned(self) -> bool {
        !matches!(self, Self::Manual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BackupIntegrityStatus {
    Valid,
    Invalid,
    IncompatibleSchema,
    Unchecked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupMetadata {
    pub id: String,
    pub filename: String,
    pub category: BackupCategory,
    pub created_at: String,
    pub size_bytes: f64,
    pub schema_version: Option<i32>,
    pub integrity_status: BackupIntegrityStatus,
    pub integrity_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RestorePreflight {
    pub backup: BackupMetadata,
    pub has_active_timer: bool,
    pub active_timer_task_title: Option<String>,
    pub in_progress_task_count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored_backup_id: String,
    pub pre_restore_backup_id: String,
    pub schema_version: i32,
}

/// Validates that a backup identifier is a safe single filename with a recognized prefix.
pub fn validate_backup_id(id: &str) -> AppResult<&str> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed != id
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || !trimmed.ends_with(".sqlite")
        || BackupCategory::from_filename(trimmed).is_none()
    {
        return Err(AppError::BackupInvalid("Invalid backup identifier.".into()));
    }
    Ok(trimmed)
}

/// Builds a unique timestamped backup filename for a given category.
pub fn build_backup_filename(
    category: BackupCategory,
    now_utc: DateTime<Utc>,
    logical_date: Option<NaiveDate>,
    collision_index: usize,
) -> String {
    let ts = now_utc.format("%Y%m%dT%H%M%S%3fZ");
    let suffix = if collision_index == 0 {
        String::new()
    } else {
        format!("-{collision_index}")
    };

    match (category, logical_date) {
        (BackupCategory::Auto, Some(date)) => {
            format!(
                "{}{}-{ts}{suffix}.sqlite",
                category.prefix(),
                date.format("%Y-%m-%d")
            )
        }
        _ => format!("{}{ts}{suffix}.sqlite", category.prefix()),
    }
}

/// Extracts the logical date from an `auto-YYYY-MM-DD-...` filename, or falls back to
/// computing the logical date from `created_at` using `clock_config`.
pub fn auto_backup_logical_date(
    filename: &str,
    created_at: &str,
    clock_config: &ClockConfig,
) -> Option<NaiveDate> {
    if let Some(rest) = filename.strip_prefix("auto-")
        && rest.len() >= 10
        && let Ok(date) = NaiveDate::parse_from_str(&rest[..10], "%Y-%m-%d")
    {
        return Some(date);
    }

    DateTime::parse_from_rfc3339(created_at)
        .ok()
        .map(|dt| clock_config.logical_day(dt.with_timezone(&Utc)))
}

/// Selects backup filenames to delete for a category while preserving `manual-*`
/// and always protecting the newest safety backup.
pub fn select_backups_to_prune(
    backups: &[BackupMetadata],
    category: BackupCategory,
    keep_count: usize,
) -> Vec<String> {
    if !category.is_auto_pruned() {
        return Vec::new();
    }

    let effective_keep = keep_count.max(1);
    let mut matching: Vec<&BackupMetadata> =
        backups.iter().filter(|b| b.category == category).collect();

    matching.sort_by_key(|b| Reverse((b.created_at.as_str(), b.filename.as_str())));

    matching
        .into_iter()
        .skip(effective_keep)
        .map(|b| b.filename.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_backup(filename: &str, category: BackupCategory, created_at: &str) -> BackupMetadata {
        BackupMetadata {
            id: filename.to_string(),
            filename: filename.to_string(),
            category,
            created_at: created_at.to_string(),
            size_bytes: 1024.0,
            schema_version: Some(11),
            integrity_status: BackupIntegrityStatus::Valid,
            integrity_message: None,
        }
    }

    #[test]
    fn validates_backup_ids_and_rejects_traversal() {
        assert!(validate_backup_id("manual-20261210T040000000Z.sqlite").is_ok());
        assert!(validate_backup_id("auto-2026-12-10-20261210T040000000Z.sqlite").is_ok());
        assert!(validate_backup_id("../manual-2026.sqlite").is_err());
        assert!(validate_backup_id("dir/manual-2026.sqlite").is_err());
        assert!(validate_backup_id("unknown-2026.sqlite").is_err());
        assert!(validate_backup_id("manual-2026.db").is_err());
    }

    #[test]
    fn retention_never_prunes_manual_and_protects_newest_safety_backup() {
        let backups = vec![
            sample_backup(
                "manual-1.sqlite",
                BackupCategory::Manual,
                "2026-12-01T00:00:00Z",
            ),
            sample_backup(
                "manual-2.sqlite",
                BackupCategory::Manual,
                "2026-12-02T00:00:00Z",
            ),
            sample_backup(
                "pre-restore-1.sqlite",
                BackupCategory::PreRestore,
                "2026-12-01T00:00:00Z",
            ),
            sample_backup(
                "pre-restore-2.sqlite",
                BackupCategory::PreRestore,
                "2026-12-02T00:00:00Z",
            ),
            sample_backup(
                "pre-restore-3.sqlite",
                BackupCategory::PreRestore,
                "2026-12-03T00:00:00Z",
            ),
        ];

        assert!(select_backups_to_prune(&backups, BackupCategory::Manual, 1).is_empty());
        assert_eq!(
            select_backups_to_prune(&backups, BackupCategory::PreRestore, 0),
            vec!["pre-restore-2.sqlite", "pre-restore-1.sqlite"]
        );
    }

    #[test]
    fn auto_backup_filename_encodes_logical_date() {
        let now = Utc.with_ymd_and_hms(2026, 12, 10, 4, 22, 0).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        let name = build_backup_filename(BackupCategory::Auto, now, Some(date), 0);
        assert!(name.starts_with("auto-2026-12-10-20261210T042200"));
        assert!(name.ends_with(".sqlite"));
    }
}

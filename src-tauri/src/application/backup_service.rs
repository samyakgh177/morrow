use std::sync::Arc;

use crate::domain::backup::{
    BackupCategory, BackupIntegrityStatus, BackupMetadata, RestorePreflight, RestoreResult,
    SAFETY_BACKUP_RETENTION_COUNT, auto_backup_logical_date, validate_backup_id,
};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::infrastructure::backup::{
    list_backup_files, prune_category_backups, read_backup_metadata,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::error_map::map_sqlite_error;
use crate::infrastructure::migrations::LATEST_SCHEMA_VERSION;
use crate::infrastructure::sqlite_repos::settings_repo;

pub struct BackupService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
}

impl BackupService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    pub fn list_backups(&self) -> AppResult<Vec<BackupMetadata>> {
        list_backup_files(&self.db.backups_dir(), LATEST_SCHEMA_VERSION)
    }

    pub fn create_manual_backup(&self) -> AppResult<BackupMetadata> {
        let now_utc = self.clock.now_utc();
        self.db
            .create_verified_backup(BackupCategory::Manual, now_utc, None)
    }

    pub fn create_pre_import_backup(&self) -> AppResult<BackupMetadata> {
        let now_utc = self.clock.now_utc();
        let meta = self
            .db
            .create_verified_backup(BackupCategory::PreImport, now_utc, None)?;
        let _ = prune_category_backups(
            &self.db.backups_dir(),
            BackupCategory::PreImport,
            SAFETY_BACKUP_RETENTION_COUNT,
            LATEST_SCHEMA_VERSION,
            Some(&meta.filename),
        );
        Ok(meta)
    }

    pub fn verify_backup(&self, backup_id: &str) -> AppResult<BackupMetadata> {
        let id = validate_backup_id(backup_id)?;
        let category = BackupCategory::from_filename(id)
            .ok_or_else(|| AppError::BackupInvalid("Unrecognized backup category.".into()))?;
        let path = self.db.backups_dir().join(id);
        if !path.exists() {
            return Err(AppError::NotFound("Backup file not found.".into()));
        }
        read_backup_metadata(&path, id, category, LATEST_SCHEMA_VERSION)
    }

    pub fn get_restore_preflight(&self, backup_id: &str) -> AppResult<RestorePreflight> {
        let backup = self.verify_backup(backup_id)?;

        let (active_timer_task_title, in_progress_task_count) = self.db.read(|tx| {
            let active_title: Option<String> = tx
                .query_row(
                    "SELECT te.title
                     FROM task_time_logs ttl
                     JOIN task_executions te ON te.id = ttl.task_execution_id
                     WHERE ttl.end_at IS NULL AND ttl.deleted_at IS NULL
                     LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .map(Some)
                .or_else(|e| match e {
                    rusqlite::Error::QueryReturnedNoRows => Ok(None),
                    other => Err(map_sqlite_error(other)),
                })?;

            let in_progress: i32 = tx
                .query_row(
                    "SELECT COUNT(*) FROM task_executions
                     WHERE status = 'in_progress' AND deleted_at IS NULL",
                    [],
                    |row| row.get(0),
                )
                .map_err(map_sqlite_error)?;

            Ok((active_title, in_progress))
        })?;

        Ok(RestorePreflight {
            backup,
            has_active_timer: active_timer_task_title.is_some(),
            active_timer_task_title,
            in_progress_task_count,
        })
    }

    pub fn restore_backup(&self, backup_id: &str) -> AppResult<RestoreResult> {
        self.restore_backup_internal(backup_id, false)
    }

    pub fn restore_backup_internal(
        &self,
        backup_id: &str,
        simulate_post_replace_failure: bool,
    ) -> AppResult<RestoreResult> {
        let backup = self.verify_backup(backup_id)?;
        if backup.integrity_status != BackupIntegrityStatus::Valid {
            return Err(AppError::BackupInvalid(
                backup
                    .integrity_message
                    .unwrap_or_else(|| "Backup failed integrity validation.".into()),
            ));
        }

        let candidate_path = self.db.backups_dir().join(&backup.filename);
        let now_utc = self.clock.now_utc();
        let (pre_restore_backup_id, schema_version) =
            self.db
                .replace_from_backup(&candidate_path, now_utc, simulate_post_replace_failure)?;

        Ok(RestoreResult {
            restored_backup_id: backup.id,
            pre_restore_backup_id,
            schema_version,
        })
    }

    /// Creates at most one automatic backup per logical local calendar day when enabled.
    pub fn run_scheduled_backup_if_due(&self) -> AppResult<Option<BackupMetadata>> {
        let settings = self.db.read(|tx| settings_repo::get(tx))?;
        if !settings.auto_backup_enabled {
            return Ok(None);
        }

        let clock_config = settings.clock_config()?;
        let now_utc = self.clock.now_utc();
        let logical_today = clock_config.logical_day(now_utc);

        let existing = list_backup_files(&self.db.backups_dir(), LATEST_SCHEMA_VERSION)?;
        let already_backed_up_today = existing.iter().any(|b| {
            b.category == BackupCategory::Auto
                && auto_backup_logical_date(&b.filename, &b.created_at, &clock_config)
                    == Some(logical_today)
        });

        if already_backed_up_today {
            return Ok(None);
        }

        let created =
            self.db
                .create_verified_backup(BackupCategory::Auto, now_utc, Some(logical_today))?;

        let keep_count = usize::try_from(settings.backup_retention_count.max(1)).unwrap_or(10);
        let _ = prune_category_backups(
            &self.db.backups_dir(),
            BackupCategory::Auto,
            keep_count,
            LATEST_SCHEMA_VERSION,
            Some(&created.filename),
        );

        Ok(Some(created))
    }
}

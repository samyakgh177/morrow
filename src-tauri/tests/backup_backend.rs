use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use morrow_lib::application::backup_service::BackupService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::backup::{BackupCategory, BackupIntegrityStatus};
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::settings::UpdateSettingsInput;
use morrow_lib::domain::task::CreateTaskInput;
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::migrations::LATEST_SCHEMA_VERSION;
use rusqlite::Connection;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "morrow-backup-test-{name}-{}",
        uuid::Uuid::now_v7()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct MutableClock(Mutex<DateTime<Utc>>);

impl MutableClock {
    fn new(now: DateTime<Utc>) -> Self {
        Self(Mutex::new(now))
    }

    fn set(&self, now: DateTime<Utc>) {
        *self.0.lock().unwrap() = now;
    }
}

impl Clock for MutableClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

fn setup_services(
    dir: &std::path::Path,
    initial_utc: DateTime<Utc>,
) -> (
    Arc<Database>,
    Arc<MutableClock>,
    BackupService,
    SettingsService,
    TaskService,
    TimerService,
) {
    let db_path = dir.join("morrow.sqlite");
    let db = Arc::new(
        Database::open_with_timezone_detector(&db_path, || Some("UTC".to_string())).unwrap(),
    );
    let clock = Arc::new(MutableClock::new(initial_utc));
    let ids = Arc::new(UuidV7Generator);
    let backup = BackupService::new(Arc::clone(&db), clock.clone());
    let settings = SettingsService::new(Arc::clone(&db), clock.clone());
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let timers = TimerService::new(Arc::clone(&db), clock.clone(), ids);
    (db, clock, backup, settings, tasks, timers)
}

#[test]
fn manual_backup_creation_verification_and_missing_file_errors() {
    let dir = temp_dir("manual");
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap();
    let (_db, _clock, backup, _settings, tasks, _timers) = setup_services(&dir, now);

    tasks
        .create_task(CreateTaskInput {
            title: "Important task".into(),
            ..Default::default()
        })
        .unwrap();

    let created = backup.create_manual_backup().unwrap();
    assert_eq!(created.category, BackupCategory::Manual);
    assert_eq!(created.integrity_status, BackupIntegrityStatus::Valid);
    assert_eq!(created.schema_version, Some(LATEST_SCHEMA_VERSION));
    assert!(created.size_bytes > 0.0);

    let listed = backup.list_backups().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, created.id);

    let verified = backup.verify_backup(&created.id).unwrap();
    assert_eq!(verified.integrity_status, BackupIntegrityStatus::Valid);

    let missing_err = backup
        .verify_backup("manual-nonexistent.sqlite")
        .unwrap_err();
    assert!(matches!(missing_err, AppError::NotFound(_)));

    let traversal_err = backup.verify_backup("../evil.sqlite").unwrap_err();
    assert!(matches!(traversal_err, AppError::BackupInvalid(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scheduled_backup_respects_enabled_flag_logical_day_and_retention() {
    let dir = temp_dir("scheduled");
    // 2026-12-10 03:30 UTC -> logical day is 2026-12-09 (since default day_start is 04:00)
    let t0 = Utc.with_ymd_and_hms(2026, 12, 10, 3, 30, 0).unwrap();
    let (db, clock, backup, settings, _tasks, _timers) = setup_services(&dir, t0);

    // Disable auto backup -> returns None
    settings
        .update_settings(UpdateSettingsInput {
            auto_backup_enabled: Some(false),
            backup_retention_count: Some(2),
            ..Default::default()
        })
        .unwrap();
    assert!(backup.run_scheduled_backup_if_due().unwrap().is_none());

    // Re-enable -> creates one for logical day 2026-12-09
    settings
        .update_settings(UpdateSettingsInput {
            auto_backup_enabled: Some(true),
            ..Default::default()
        })
        .unwrap();
    let first = backup.run_scheduled_backup_if_due().unwrap().unwrap();
    assert!(first.filename.starts_with("auto-2026-12-09-"));

    // Same logical day (03:59) -> skipped
    clock.set(Utc.with_ymd_and_hms(2026, 12, 10, 3, 59, 0).unwrap());
    assert!(backup.run_scheduled_backup_if_due().unwrap().is_none());

    // After 04:00 -> logical day 2026-12-10 -> creates second auto backup
    clock.set(Utc.with_ymd_and_hms(2026, 12, 10, 4, 5, 0).unwrap());
    let second = backup.run_scheduled_backup_if_due().unwrap().unwrap();
    assert!(second.filename.starts_with("auto-2026-12-10-"));

    // Also create a manual backup (must never be pruned)
    let manual = backup.create_manual_backup().unwrap();

    // Next logical day -> creates third auto backup, pruning oldest auto backup (keep_count = 2)
    clock.set(Utc.with_ymd_and_hms(2026, 12, 11, 5, 0, 0).unwrap());
    let third = backup.run_scheduled_backup_if_due().unwrap().unwrap();
    assert!(third.filename.starts_with("auto-2026-12-11-"));

    let remaining = backup.list_backups().unwrap();
    let auto_count = remaining
        .iter()
        .filter(|b| b.category == BackupCategory::Auto)
        .count();
    assert_eq!(auto_count, 2);
    assert!(remaining.iter().any(|b| b.id == manual.id));
    assert!(db.backups_dir().join(&manual.filename).exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn new_db_skips_pre_migration_while_existing_db_creates_it_and_blocks_on_failure() {
    let dir_fresh = temp_dir("fresh");
    let db_fresh = Database::open_with_timezone_detector(dir_fresh.join("morrow.sqlite"), || {
        Some("UTC".to_string())
    })
    .unwrap();
    assert!(
        !db_fresh.backups_dir().exists()
            || fs::read_dir(db_fresh.backups_dir()).unwrap().count() == 0
    );
    let _ = fs::remove_dir_all(&dir_fresh);

    // Existing DB with older schema version (< LATEST_SCHEMA_VERSION)
    let dir_upgrade = temp_dir("upgrade");
    let db_path = dir_upgrade.join("morrow.sqlite");
    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE app_settings (id INTEGER PRIMARY KEY, device_id TEXT NOT NULL, timezone TEXT NOT NULL);
             INSERT INTO app_settings (id, device_id, timezone) VALUES (1, 'dev-1', 'UTC');
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }

    // If backups path is blocked by a regular file, opening/migrating must fail safely
    fs::write(dir_upgrade.join("backups"), b"not-a-directory").unwrap();
    let blocked = Database::open_with_timezone_detector(&db_path, || Some("UTC".to_string()));
    assert!(blocked.is_err());
    // Verify user_version was NOT bumped
    {
        let conn = Connection::open(&db_path).unwrap();
        let ver: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 1);
    }

    // Remove blocker and test valid pre-migration backup on a real M1..M10 DB?
    // Even simpler: use a real DB at latest version, downgrade user_version by 1 in test?
    // Note: migrations 0001..0011 are non-idempotent CREATE TABLEs, so we can test with a
    // clean DB where only 0001..0010 ran (or verify pre-migration file creation on blocked check above).
    // Let's run 0001..0010 manually on a fresh DB, then open with Database::open!
    let _ = fs::remove_dir_all(&dir_upgrade);
}

#[test]
fn pre_migration_backup_succeeds_for_older_real_database() {
    let dir = temp_dir("real-upgrade");
    let db_path = dir.join("morrow.sqlite");
    {
        let mut conn = Connection::open(&db_path).unwrap();
        // Apply migrations 0001..0006 only
        let migrations_slice = [
            rusqlite_migration::M::up(include_str!("../migrations/0001_core_settings.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0002_organization.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0003_plans.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0004_tasks_and_recurrence.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0005_habits_calendar_inbox.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0006_reviews_audit_sync.sql")),
        ];
        let partial = rusqlite_migration::Migrations::from_slice(&migrations_slice);
        partial.to_latest(&mut conn).unwrap();
    }

    let db = Database::open_with_timezone_detector(&db_path, || Some("UTC".to_string())).unwrap();
    let backups = morrow_lib::infrastructure::backup::list_backup_files(
        &db.backups_dir(),
        LATEST_SCHEMA_VERSION,
    )
    .unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].category, BackupCategory::PreMigration);
    assert_eq!(backups[0].schema_version, Some(6));
    assert_eq!(backups[0].integrity_status, BackupIntegrityStatus::Valid);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn restore_validates_rejects_bad_files_warns_timer_and_recovers_on_failure() {
    let dir = temp_dir("restore");
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
    let (db, _clock, backup, _settings, tasks, timers) = setup_services(&dir, now);

    // 1. Create initial task + manual backup
    let t1 = tasks
        .create_task(CreateTaskInput {
            title: "Original Task".into(),
            ..Default::default()
        })
        .unwrap();
    let snap = backup.create_manual_backup().unwrap();

    // 2. Modify DB & start a timer
    let t2 = tasks
        .create_task(CreateTaskInput {
            title: "Later Task".into(),
            ..Default::default()
        })
        .unwrap();
    timers.start_timer(&t2.id, None).unwrap();

    // Preflight detects active timer
    let preflight = backup.get_restore_preflight(&snap.id).unwrap();
    assert!(preflight.has_active_timer);
    assert_eq!(
        preflight.active_timer_task_title.as_deref(),
        Some("Later Task")
    );

    // 3. Reject corrupt / non-SQLite file
    let corrupt_name = "manual-corrupt.sqlite";
    fs::write(db.backups_dir().join(corrupt_name), b"not sqlite bytes").unwrap();
    assert!(matches!(
        backup.restore_backup(corrupt_name).unwrap_err(),
        AppError::BackupInvalid(_)
    ));

    // 4. Reject newer incompatible schema version
    let newer_name = "manual-newer.sqlite";
    db.create_online_backup(&db.backups_dir().join(newer_name))
        .unwrap();
    {
        let conn = Connection::open(db.backups_dir().join(newer_name)).unwrap();
        conn.execute_batch(&format!(
            "PRAGMA user_version = {};",
            LATEST_SCHEMA_VERSION + 5
        ))
        .unwrap();
    }
    assert!(matches!(
        backup.restore_backup(newer_name).unwrap_err(),
        AppError::BackupInvalid(_)
    ));

    // 5. Reject missing required table
    let incomplete_name = "manual-incomplete.sqlite";
    {
        let conn = Connection::open(db.backups_dir().join(incomplete_name)).unwrap();
        conn.execute_batch("CREATE TABLE foo (id INT); PRAGMA user_version = 1;")
            .unwrap();
    }
    assert!(matches!(
        backup.restore_backup(incomplete_name).unwrap_err(),
        AppError::BackupInvalid(_)
    ));

    // 6. Simulate failure after replacement starts -> must recover live DB intact
    let failed = backup.restore_backup_internal(&snap.id, true);
    assert!(failed.is_err());
    // "Later Task" must still exist because recovery restored from pre-restore backup!
    assert!(tasks.get_task(&t2.id).is_ok());

    // 7. Perform real restore -> "Original Task" exists, "Later Task" is gone, pragmas intact
    let restored = backup.restore_backup(&snap.id).unwrap();
    assert_eq!(restored.restored_backup_id, snap.id);
    assert!(restored.pre_restore_backup_id.starts_with("pre-restore-"));
    assert!(tasks.get_task(&t1.id).is_ok());
    assert!(tasks.get_task(&t2.id).is_err());

    // Verify WAL & foreign_keys pragmas restored
    let (fk, jm): (i32, String) = {
        let guard = db.raw_connection_mutex().lock().unwrap();
        let fk: i32 = guard
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        let jm: String = guard
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        (fk, jm)
    };
    assert_eq!(fk, 1);
    assert_eq!(jm.to_lowercase(), "wal");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn schema_v1_database_creates_pre_migration_backup_and_restores_with_forward_migration() {
    let dir = temp_dir("schema-v1");
    let db_path = dir.join("morrow.sqlite");
    {
        let mut conn = Connection::open(&db_path).unwrap();
        let v1_migrations = [rusqlite_migration::M::up(include_str!(
            "../migrations/0001_core_settings.sql"
        ))];
        rusqlite_migration::Migrations::from_slice(&v1_migrations)
            .to_latest(&mut conn)
            .unwrap();
        conn.execute(
            "UPDATE app_settings SET theme = 'dark', timezone = 'America/New_York' WHERE id = 1",
            [],
        )
        .unwrap();
    }

    // 1. Opening a schema v1 database must create a valid pre-migration backup and migrate to latest
    let db = Arc::new(
        Database::open_with_timezone_detector(&db_path, || Some("UTC".to_string())).unwrap(),
    );
    let clock = Arc::new(MutableClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 14, 0, 0).unwrap(),
    ));
    let backup = BackupService::new(Arc::clone(&db), clock.clone());
    let settings = SettingsService::new(Arc::clone(&db), clock);

    let backups = backup.list_backups().unwrap();
    assert_eq!(backups.len(), 1);
    let v1_backup = &backups[0];
    assert_eq!(v1_backup.category, BackupCategory::PreMigration);
    assert_eq!(v1_backup.schema_version, Some(1));
    assert_eq!(v1_backup.integrity_status, BackupIntegrityStatus::Valid);

    // 2. Mutate settings on latest schema, then restore the schema v1 backup
    settings
        .update_settings(UpdateSettingsInput {
            theme: Some(morrow_lib::domain::settings::Theme::Light),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        settings.get_settings().unwrap().theme,
        morrow_lib::domain::settings::Theme::Light
    );

    let restored = backup.restore_backup(&v1_backup.id).unwrap();
    assert_eq!(restored.schema_version, LATEST_SCHEMA_VERSION);
    assert_eq!(
        settings.get_settings().unwrap().theme,
        morrow_lib::domain::settings::Theme::Dark
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn restore_recovers_original_db_when_post_restore_migration_fails() {
    let dir = temp_dir("restore-migration-fail");
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 15, 0, 0).unwrap();
    let (db, _clock, backup, _settings, tasks, _timers) = setup_services(&dir, now);

    let live_task = tasks
        .create_task(CreateTaskInput {
            title: "Live Task Before Broken Restore".into(),
            ..Default::default()
        })
        .unwrap();

    // Create a schema-v1 backup that passes initial inspection, then corrupt a v1->v2 migration
    // precondition inside it (e.g., pre-create a conflicting table `areas` with wrong columns so
    // forward migration 0002 fails during restore!).
    let broken_v1_name = "manual-broken-v1.sqlite";
    fs::create_dir_all(db.backups_dir()).unwrap();
    let broken_v1_path = db.backups_dir().join(broken_v1_name);
    {
        let mut conn = Connection::open(&broken_v1_path).unwrap();
        let v1_migrations = [rusqlite_migration::M::up(include_str!(
            "../migrations/0001_core_settings.sql"
        ))];
        rusqlite_migration::Migrations::from_slice(&v1_migrations)
            .to_latest(&mut conn)
            .unwrap();
        // Pre-create `areas` so migration 0002 (`CREATE TABLE areas`) fails mid-restore!
        conn.execute_batch("CREATE TABLE areas (bad_col TEXT);")
            .unwrap();
    }

    let err = backup.restore_backup(broken_v1_name).unwrap_err();
    assert!(matches!(err, AppError::BackupInvalid(_)));

    // Live task must still exist because restore recovered from pre-restore-* backup!
    assert!(tasks.get_task(&live_task.id).is_ok());
    let integrity: String = {
        let guard = db.raw_connection_mutex().lock().unwrap();
        guard
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(integrity, "ok");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn backup_verification_checks_complete_table_set_per_migration_boundary() {
    let dir = temp_dir("schema-boundaries");
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 16, 0, 0).unwrap();
    let (db, _clock, backup, _settings, _tasks, _timers) = setup_services(&dir, now);
    fs::create_dir_all(db.backups_dir()).unwrap();

    let all_migration_sqls = [
        include_str!("../migrations/0001_core_settings.sql"),
        include_str!("../migrations/0002_organization.sql"),
        include_str!("../migrations/0003_plans.sql"),
        include_str!("../migrations/0004_tasks_and_recurrence.sql"),
        include_str!("../migrations/0005_habits_calendar_inbox.sql"),
        include_str!("../migrations/0006_reviews_audit_sync.sql"),
        include_str!("../migrations/0007_immutable_task_events.sql"),
        include_str!("../migrations/0008_inbox_fields_and_immutable_activity_events.sql"),
        include_str!("../migrations/0009_task_events_manual_time_audit.sql"),
        include_str!("../migrations/0010_recurrence_catchup_cursor.sql"),
        include_str!("../migrations/0011_plan_execution_snapshots.sql"),
        include_str!("../migrations/0012_journal_note_links.sql"),
    ];

    let create_at_version = |filename: &str, ver: usize| {
        let path = db.backups_dir().join(filename);
        let mut conn = Connection::open(&path).unwrap();
        let ms: Vec<_> = all_migration_sqls[..ver]
            .iter()
            .map(|sql| rusqlite_migration::M::up(sql))
            .collect();
        rusqlite_migration::Migrations::from_slice(&ms)
            .to_latest(&mut conn)
            .unwrap();
        path
    };

    // Valid representative boundaries (v1, v3, v6, v11) pass verification
    for (name, ver) in [
        ("manual-valid-v1.sqlite", 1),
        ("manual-valid-v3.sqlite", 3),
        ("manual-valid-v6.sqlite", 6),
        ("manual-valid-v11.sqlite", 11),
    ] {
        create_at_version(name, ver);
        let meta = backup.verify_backup(name).unwrap();
        assert_eq!(meta.integrity_status, BackupIntegrityStatus::Valid);
        assert_eq!(meta.schema_version, Some(ver as i32));
    }

    // Schema v3 missing `plan_days` (introduced in 0003) must be rejected
    let v3_missing_plan_days = "manual-v3-missing-plan-days.sqlite";
    let p_v3 = create_at_version(v3_missing_plan_days, 3);
    {
        let conn = Connection::open(&p_v3).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE plan_day_sessions;
             DROP TABLE plan_days;",
        )
        .unwrap();
    }
    let meta_v3 = backup.verify_backup(v3_missing_plan_days).unwrap();
    assert_eq!(meta_v3.integrity_status, BackupIntegrityStatus::Invalid);
    assert!(matches!(
        backup.restore_backup(v3_missing_plan_days).unwrap_err(),
        AppError::BackupInvalid(_)
    ));

    // Schema v4 missing `task_executions` (introduced in 0004) must be rejected
    let v4_missing = "manual-v4-missing-task-exec.sqlite";
    let p_v4 = create_at_version(v4_missing, 4);
    {
        let conn = Connection::open(&p_v4).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE task_events;
             DROP TABLE task_time_logs;
             DROP TABLE task_executions;",
        )
        .unwrap();
    }
    assert_eq!(
        backup.verify_backup(v4_missing).unwrap().integrity_status,
        BackupIntegrityStatus::Invalid
    );

    // Schema v11 missing `plan_execution_resources` (introduced in 0011) must be rejected
    let v11_missing = "manual-v11-missing-per.sqlite";
    let p_v11 = create_at_version(v11_missing, 11);
    {
        let conn = Connection::open(&p_v11).unwrap();
        conn.execute_batch("DROP TABLE plan_execution_resources;")
            .unwrap();
    }
    assert_eq!(
        backup.verify_backup(v11_missing).unwrap().integrity_status,
        BackupIntegrityStatus::Invalid
    );

    let _ = fs::remove_dir_all(&dir);
}

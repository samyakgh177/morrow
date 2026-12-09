use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use chrono::{NaiveTime, TimeZone, Utc};
use chrono_tz::{America, Asia, Europe, Pacific, Tz, UTC};
use rusqlite::{TransactionBehavior, params};
use uuid::Uuid;

use morrow_lib::app_state::AppState;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::domain::clock::{Clock, ClockConfig, FakeClock, NoopClockConfigSink};
use morrow_lib::domain::error::{AppError, AppResult};
use morrow_lib::domain::settings::{
    Theme, TimeFormat, TodayLayout, UpdateSettingsInput, WeekStart, validate_hh_mm,
};
use morrow_lib::domain::uow::{CommitOutcome, CommitPreparer, PreparedCommit, UnitOfWorkExt};
use morrow_lib::infrastructure::clock::SystemClock;
use morrow_lib::infrastructure::db::DatabaseManager;
use morrow_lib::infrastructure::migrations::migrations;
use morrow_lib::infrastructure::uow_sqlite::SqliteUnitOfWork;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        Self { path: dir }
    }

    fn db_path(&self) -> PathBuf {
        self.path.join("morrow_test.sqlite")
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn migrations_validate_and_create_all_26_tables_with_seeded_settings() {
    assert!(migrations().validate().is_ok());

    let dir = TempDirGuard::new("m1_schema");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let conn = db.read_pool().get().expect("read conn");

    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();

    let expected = vec![
        "activity_events",
        "app_settings",
        "areas",
        "calendar_events",
        "daily_reviews",
        "goal_projects",
        "goals",
        "habit_logs",
        "habits",
        "inbox_items",
        "milestones",
        "notes",
        "plan_day_sessions",
        "plan_days",
        "plan_enrollments",
        "plan_task_resources",
        "plan_tasks",
        "plans",
        "projects",
        "recurrence_rules",
        "recurring_tasks",
        "sync_metadata",
        "sync_outbox",
        "task_events",
        "task_executions",
        "task_time_logs",
    ];
    assert_eq!(tables, expected);

    let device_id: String = conn
        .query_row("SELECT device_id FROM app_settings WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_ne!(device_id, "__PENDING_DEVICE_ID__");
    assert!(Uuid::parse_str(&device_id).is_ok());

    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");

    let fk: i32 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);

    let query_only: i32 = conn
        .query_row("PRAGMA query_only", [], |r| r.get(0))
        .unwrap();
    assert_eq!(query_only, 1);
}

#[test]
fn foreign_keys_and_check_constraints_are_enforced() {
    let dir = TempDirGuard::new("m1_fk_check");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let conn = db.writer().lock().unwrap();
    let now = "2026-12-09T12:00:00.000Z";

    // Foreign key violation on missing goal_id
    let milestone_err = conn.execute(
        "INSERT INTO milestones (id, goal_id, title, created_at, updated_at)
         VALUES (?1, ?2, 'M1', ?3, ?3)",
        params![Uuid::now_v7().to_string(), Uuid::now_v7().to_string(), now],
    );
    assert!(milestone_err.is_err());

    // Goal supports project_based progress
    let goal_id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO goals (id, title, progress_type, created_at, updated_at)
         VALUES (?1, 'Ship Morrow', 'project_based', ?2, ?2)",
        params![goal_id, now],
    )
    .expect("project_based goal inserts cleanly");

    // Manual task cannot use recurring status 'missed'
    let bad_status = conn.execute(
        "INSERT INTO task_executions (id, source, title, status, rollover_policy, created_at, updated_at)
         VALUES (?1, 'manual', 'Task', 'missed', 'carry_forward', ?2, ?2)",
        params![Uuid::now_v7().to_string(), now],
    );
    assert!(bad_status.is_err());

    // All-day calendar event rejects UTC timestamps and accepts inclusive dates
    let bad_all_day = conn.execute(
        "INSERT INTO calendar_events (id, title, all_day, start_at, end_at, created_at, updated_at)
         VALUES (?1, 'Birthday', 1, ?2, ?2, ?2, ?2)",
        params![Uuid::now_v7().to_string(), now],
    );
    assert!(bad_all_day.is_err());

    conn.execute(
        "INSERT INTO calendar_events (id, title, all_day, start_date, end_date, created_at, updated_at)
         VALUES (?1, 'Birthday', 1, '2026-12-10', '2026-12-10', ?2, ?2)",
        params![Uuid::now_v7().to_string(), now],
    )
    .expect("inclusive single-day all-day event succeeds");
}

#[test]
fn cross_plan_session_integrity_prevents_mismatched_plan_day() {
    let dir = TempDirGuard::new("m1_cross_plan");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let conn = db.writer().lock().unwrap();
    let now = "2026-12-09T12:00:00.000Z";

    let plan_a = Uuid::now_v7().to_string();
    let plan_b = Uuid::now_v7().to_string();
    let enrollment_a = Uuid::now_v7().to_string();
    let day_a = Uuid::now_v7().to_string();
    let day_b = Uuid::now_v7().to_string();

    conn.execute(
        "INSERT INTO plans (id, title, status, created_at, updated_at) VALUES (?1, 'Plan A', 'ready', ?2, ?2)",
        params![plan_a, now],
    ).unwrap();
    conn.execute(
        "INSERT INTO plans (id, title, status, created_at, updated_at) VALUES (?1, 'Plan B', 'ready', ?2, ?2)",
        params![plan_b, now],
    ).unwrap();

    conn.execute(
        "INSERT INTO plan_days (id, plan_id, day_number, title, phase_title, phase_order, created_at, updated_at)
         VALUES (?1, ?2, 1, 'Day 1', 'Phase 1', 1, ?3, ?3)",
        params![day_a, plan_a, now],
    ).unwrap();
    conn.execute(
        "INSERT INTO plan_days (id, plan_id, day_number, title, phase_title, phase_order, created_at, updated_at)
         VALUES (?1, ?2, 1, 'Day 1', 'Phase 1', 1, ?3, ?3)",
        params![day_b, plan_b, now],
    ).unwrap();

    conn.execute(
        "INSERT INTO plan_enrollments (id, plan_id, status, current_day_number, started_at, created_at, updated_at)
         VALUES (?1, ?2, 'active', 1, ?3, ?3, ?3)",
        params![enrollment_a, plan_a, now],
    ).unwrap();

    // Cross-plan pairing (enrollment_a from Plan A + day_b from Plan B) must fail
    let mismatched = conn.execute(
        "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-12-09', ?5, ?5)",
        params![Uuid::now_v7().to_string(), plan_a, enrollment_a, day_b, now],
    );
    assert!(mismatched.is_err());

    // Matching plan_a pairing succeeds
    conn.execute(
        "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-12-09', ?5, ?5)",
        params![Uuid::now_v7().to_string(), plan_a, enrollment_a, day_a, now],
    )
    .expect("matching plan session succeeds");
}

#[test]
fn recurring_idempotency_persists_across_soft_deletion() {
    let dir = TempDirGuard::new("m1_recur_soft_del");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let conn = db.writer().lock().unwrap();
    let now = "2026-12-09T12:00:00.000Z";

    let series_id = Uuid::now_v7().to_string();
    let occ_id = Uuid::now_v7().to_string();

    conn.execute(
        "INSERT INTO recurring_tasks (id, title, created_at, updated_at) VALUES (?1, 'Gym', ?2, ?2)",
        params![series_id, now],
    ).unwrap();

    conn.execute(
        "INSERT INTO task_executions (
            id, source, title, status, scheduled_date, original_date,
            rollover_policy, recurring_task_id, created_at, updated_at
         ) VALUES (?1, 'recurring', 'Gym', 'todo', '2026-12-10', '2026-12-10', 'never', ?2, ?3, ?3)",
        params![occ_id, series_id, now],
    ).unwrap();

    // Soft-delete the occurrence
    conn.execute(
        "UPDATE task_executions SET deleted_at = ?2, version = version + 1 WHERE id = ?1",
        params![occ_id, now],
    ).unwrap();

    // Generator re-run attempting to insert same (series_id, original_date) must be blocked by unique index
    let duplicate = conn.execute(
        "INSERT INTO task_executions (
            id, source, title, status, scheduled_date, original_date,
            rollover_policy, recurring_task_id, created_at, updated_at
         ) VALUES (?1, 'recurring', 'Gym', 'todo', '2026-12-10', '2026-12-10', 'never', ?2, ?3, ?3)",
        params![Uuid::now_v7().to_string(), series_id, now],
    );
    assert!(duplicate.is_err());

    // Restoring the soft-deleted row succeeds
    conn.execute(
        "UPDATE task_executions SET deleted_at = NULL, version = version + 1 WHERE id = ?1",
        params![occ_id],
    ).unwrap();
}

#[test]
fn habit_logs_support_multi_entry_numeric_and_unique_rest_or_skip() {
    let dir = TempDirGuard::new("m1_habits");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let conn = db.writer().lock().unwrap();
    let now = "2026-12-09T12:00:00.000Z";

    let habit_id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO habits (id, name, tracking_type, frequency, target_value, min_threshold, unit, start_date, created_at, updated_at)
         VALUES (?1, 'Water', 'numeric', 'daily', 3.0, 2.0, 'L', '2026-12-09', ?2, ?2)",
        params![habit_id, now],
    ).unwrap();

    // Multiple completed numeric logs on the same date succeed
    for amount in [1.0_f64, 1.5_f64] {
        conn.execute(
            "INSERT INTO habit_logs (id, habit_id, log_date, status, numeric_value, created_at, updated_at)
             VALUES (?1, ?2, '2026-12-09', 'completed', ?3, ?4, ?4)",
            params![Uuid::now_v7().to_string(), habit_id, amount, now],
        ).unwrap();
    }

    // One rest/skip marker per (habit_id, log_date) succeeds; a second is rejected
    conn.execute(
        "INSERT INTO habit_logs (id, habit_id, log_date, status, created_at, updated_at)
         VALUES (?1, ?2, '2026-12-10', 'rest', ?3, ?3)",
        params![Uuid::now_v7().to_string(), habit_id, now],
    ).unwrap();

    let second_skip = conn.execute(
        "INSERT INTO habit_logs (id, habit_id, log_date, status, created_at, updated_at)
         VALUES (?1, ?2, '2026-12-10', 'skipped', ?3, ?3)",
        params![Uuid::now_v7().to_string(), habit_id, now],
    );
    assert!(second_skip.is_err());
}

#[test]
fn time_logs_enforce_single_running_timer_and_transactional_overlap_protection() {
    let dir = TempDirGuard::new("m1_time_logs");
    let db = DatabaseManager::open(dir.db_path()).expect("open db");
    let mut conn = db.writer().lock().unwrap();
    let now = "2026-12-09T12:00:00.000Z";

    let task_id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO task_executions (id, source, title, status, rollover_policy, created_at, updated_at)
         VALUES (?1, 'manual', 'Deep work', 'in_progress', 'carry_forward', ?2, ?2)",
        params![task_id, now],
    ).unwrap();

    // Partial unique index prevents two concurrent running timers
    conn.execute(
        "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, created_at, updated_at)
         VALUES (?1, ?2, 'timer', '2026-12-09T09:00:00.000Z', NULL, ?3, ?3)",
        params![Uuid::now_v7().to_string(), task_id, now],
    ).unwrap();

    let second_open = conn.execute(
        "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, created_at, updated_at)
         VALUES (?1, ?2, 'timer', '2026-12-09T09:05:00.000Z', NULL, ?3, ?3)",
        params![Uuid::now_v7().to_string(), task_id, now],
    );
    assert!(second_open.is_err());

    // Close the timer [09:00, 09:30)
    conn.execute(
        "UPDATE task_time_logs
         SET end_at = '2026-12-09T09:30:00.000Z', duration_seconds = 1800, version = version + 1
         WHERE task_execution_id = ?1 AND end_at IS NULL",
        params![task_id],
    ).unwrap();

    // Helper demonstrating transactional BEGIN IMMEDIATE half-open overlap guard
    let insert_manual = |conn: &mut rusqlite::Connection, start: &str, end: &str, secs: i64| -> Result<(), &'static str> {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
        let conflicts: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM task_time_logs
                 WHERE deleted_at IS NULL
                   AND start_at < ?2
                   AND (end_at IS NULL OR end_at > ?1)",
                params![start, end],
                |r| r.get(0),
            )
            .unwrap();
        if conflicts > 0 {
            return Err("TIME_OVERLAP");
        }
        tx.execute(
            "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, duration_seconds, created_at, updated_at)
             VALUES (?1, ?2, 'manual', ?3, ?4, ?5, ?6, ?6)",
            params![Uuid::now_v7().to_string(), task_id, start, end, secs, now],
        ).unwrap();
        tx.commit().unwrap();
        Ok(())
    };

    // Back-to-back touching interval [09:30, 10:00) succeeds
    assert!(insert_manual(&mut conn, "2026-12-09T09:30:00.000Z", "2026-12-09T10:00:00.000Z", 1800).is_ok());
    // Overlapping interval [09:15, 09:45) fails with TIME_OVERLAP
    assert_eq!(
        insert_manual(&mut conn, "2026-12-09T09:15:00.000Z", "2026-12-09T09:45:00.000Z", 1800),
        Err("TIME_OVERLAP")
    );
}

#[test]
fn uow_rollback_and_settings_update_and_online_backup_work() {
    let dir = TempDirGuard::new("m1_uow_backup");
    let db = Arc::new(DatabaseManager::open(dir.db_path()).expect("open db"));
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap(),
        UTC,
        NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    ));
    let service = SettingsService::new(uow.clone(), clock, Arc::new(NoopClockConfigSink));

    let initial = service.get_settings().expect("get initial settings");
    assert_eq!(initial.version, 1);
    assert_eq!(initial.theme, Theme::System);

    // Failed write transaction rolls back changes and never triggers on_commit hooks
    let hook_ran = Arc::new(AtomicBool::new(false));
    let hook_flag = Arc::clone(&hook_ran);
    let rollback_attempt: Result<(), AppError> = uow.write(|repos| {
        let mut modified = repos.settings().get()?;
        modified.theme = Theme::Dark;
        repos.settings().update(&modified)?;
        repos.on_commit(Box::new(move || {
            hook_flag.store(true, Ordering::SeqCst);
        }));
        Err(AppError::Validation("simulated failure".into()))
    });
    assert!(rollback_attempt.is_err());
    assert!(!hook_ran.load(Ordering::SeqCst));

    let after_rollback = service.get_settings().unwrap();
    assert_eq!(after_rollback.theme, Theme::System);
    assert_eq!(after_rollback.version, 1);

    // Successful update increments version explicitly
    let updated = service
        .update_settings(UpdateSettingsInput {
            theme: Some(Theme::Dark),
            day_start_time: Some("05:00".into()),
            ..Default::default()
        })
        .expect("update settings");
    assert_eq!(updated.theme, Theme::Dark);
    assert_eq!(updated.day_start_time, "05:00");
    assert_eq!(updated.version, 2);

    // Online backup produces an intact readable SQLite file
    let backup_path = dir.path.join("backup.sqlite");
    db.create_online_backup(&backup_path).expect("online backup succeeds");
    let backup_db = DatabaseManager::open(&backup_path).expect("open backup");
    let backup_uow = SqliteUnitOfWork::new(Arc::new(backup_db));
    let restored_settings = backup_uow.read(|repos| repos.settings().get()).unwrap();
    assert_eq!(restored_settings.theme, Theme::Dark);
    assert_eq!(restored_settings.version, 2);
}

#[test]
fn uow_write_closure_panic_rolls_back_and_keeps_writer_usable() {
    let dir = TempDirGuard::new("m1_uow_panic_closure");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));
    let service = SettingsService::new(uow.clone(), clock.clone(), clock.clone());

    let hook_ran = Arc::new(AtomicBool::new(false));
    let hook_flag = Arc::clone(&hook_ran);

    let panicked_res: AppResult<()> = uow.write(|repos| {
        let mut s = repos.settings().get()?;
        s.theme = Theme::Dark;
        repos.settings().update(&s)?;
        repos.on_commit(Box::new(move || {
            hook_flag.store(true, Ordering::SeqCst);
        }));
        panic!("simulated panic inside write closure");
    });

    assert!(matches!(panicked_res, Err(AppError::TransactionPanicked)));
    assert!(!hook_ran.load(Ordering::SeqCst));

    // Transaction was rolled back
    let after_panic = service.get_settings().expect("read after panic");
    assert_eq!(after_panic.theme, Theme::System);
    assert_eq!(after_panic.version, 1);

    // Writer mutex remains unpoisoned: subsequent writes and online backups succeed
    let recovered = service
        .update_settings(UpdateSettingsInput {
            theme: Some(Theme::Light),
            ..Default::default()
        })
        .expect("subsequent write succeeds after panic");
    assert_eq!(recovered.theme, Theme::Light);
    assert_eq!(recovered.version, 2);

    let backup_path = dir.path.join("post_panic_backup.sqlite");
    db.create_online_backup(&backup_path)
        .expect("online backup succeeds after write panic");
}

#[test]
fn uow_post_commit_hook_panic_is_isolated_preserves_commit_and_runs_remaining_hooks() {
    let dir = TempDirGuard::new("m1_uow_panic_hook");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));
    let service = SettingsService::new(uow.clone(), clock.clone(), clock.clone());

    let unrelated_hook_count = Arc::new(AtomicUsize::new(0));
    let counter_a = Arc::clone(&unrelated_hook_count);
    let counter_b = Arc::clone(&unrelated_hook_count);

    let write_res = uow.write(|repos| {
        let mut s = repos.settings().get()?;
        s.theme = Theme::Dark;
        let saved = repos.settings().update(&s)?;
        repos.on_commit(Box::new(move || {
            counter_a.fetch_add(1, Ordering::SeqCst);
        }));
        repos.on_commit(Box::new(|| {
            panic!("simulated panic in post-commit hook");
        }));
        repos.on_commit(Box::new(move || {
            counter_b.fetch_add(1, Ordering::SeqCst);
        }));
        Ok(saved)
    });

    // Committed transaction must NOT report rollback
    let committed = write_res.expect("committed write succeeds despite hook panic");
    assert_eq!(committed.theme, Theme::Dark);
    assert_eq!(committed.version, 2);

    // Unrelated hooks still ran, and failure was recorded explicitly
    assert_eq!(unrelated_hook_count.load(Ordering::SeqCst), 2);
    assert_eq!(uow.post_commit_failure_count(), 1);

    // Committed DB change is durable
    let persisted = service.get_settings().expect("read persisted settings");
    assert_eq!(persisted.theme, Theme::Dark);
    assert_eq!(persisted.version, 2);

    // Writer remains unpoisoned for subsequent writes and backups
    let next = service
        .update_settings(UpdateSettingsInput {
            day_start_time: Some("06:00".into()),
            ..Default::default()
        })
        .expect("subsequent write succeeds after hook panic");
    assert_eq!(next.version, 3);
    assert_eq!(
        clock.config().day_start_time,
        NaiveTime::from_hms_opt(6, 0, 0).unwrap()
    );

    let backup_path = dir.path.join("post_hook_panic_backup.sqlite");
    db.create_online_backup(&backup_path)
        .expect("online backup succeeds after hook panic");
}

#[test]
fn prepare_commit_failure_and_commit_failure_preserve_clock_and_rollback() {
    struct FailingPreparer;
    impl CommitPreparer for FailingPreparer {
        fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
            Err(AppError::ClockLockPoisoned)
        }
    }

    let dir = TempDirGuard::new("m1_preparer_fail");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));

    let res = uow.write(|repos| {
        let mut s = repos.settings().get()?;
        s.theme = Theme::Dark;
        repos.settings().update(&s)?;
        repos.prepare_commit(Box::new(FailingPreparer));
        Ok(())
    });

    assert!(matches!(res, Err(AppError::ClockLockPoisoned)));
    let current = uow.read(|r| r.settings().get()).unwrap();
    assert_eq!(current.theme, Theme::System);
    assert_eq!(current.version, 1);

    // When a subsequent preparer aborts during prepare() after SystemClock already locked
    // its RwLock, SQLite COMMIT does not run and SystemClock remains unchanged and unpoisoned.
    let commit_fail_res = uow.write(|repos| {
        let mut s = repos.settings().get()?;
        s.timezone = "Asia/Tokyo".into();
        s.day_start_time = "09:00".into();
        repos.settings().update(&s)?;

        struct SecondFailingPreparer;
        impl CommitPreparer for SecondFailingPreparer {
            fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
                Err(AppError::Validation("second preparer aborted".into()))
            }
        }

        use morrow_lib::domain::clock::ClockConfigSink;
        repos.prepare_commit(clock.prepare_publish(ClockConfig {
            timezone: Asia::Tokyo,
            day_start_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        }));
        repos.prepare_commit(Box::new(SecondFailingPreparer));
        Ok(())
    });

    assert!(matches!(commit_fail_res, Err(AppError::Validation(_))));
    assert_eq!(
        clock.try_config().expect("SystemClock lock not poisoned"),
        ClockConfig {
            timezone: UTC,
            day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        }
    );
    let after = uow.read(|r| r.settings().get()).unwrap();
    assert_eq!(after.timezone, "UTC");
    assert_eq!(after.version, 1);
}

#[test]
fn preparer_panic_before_commit_rolls_back_and_keeps_writer_usable() {
    struct PanickingBeforeCommitPreparer;
    impl CommitPreparer for PanickingBeforeCommitPreparer {
        fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
            panic!("simulated panic in CommitPreparer::prepare before SQLite commit");
        }
    }

    let dir = TempDirGuard::new("m1_prep_panic_before");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));
    let service = SettingsService::new(uow.clone(), clock.clone(), clock.clone());

    let hook_ran = Arc::new(AtomicBool::new(false));
    let hook_flag = Arc::clone(&hook_ran);

    let res: AppResult<()> = uow.write(|repos| {
        let mut s = repos.settings().get()?;
        s.theme = Theme::Dark;
        repos.settings().update(&s)?;
        repos.prepare_commit(Box::new(PanickingBeforeCommitPreparer));
        repos.on_commit(Box::new(move || {
            hook_flag.store(true, Ordering::SeqCst);
        }));
        Ok(())
    });

    assert!(matches!(res, Err(AppError::TransactionPanicked)));
    assert!(!hook_ran.load(Ordering::SeqCst));
    assert_eq!(uow.publication_failure_count(), 0);

    // Database rolled back cleanly
    let db_state = service.get_settings().unwrap();
    assert_eq!(db_state.theme, Theme::System);
    assert_eq!(db_state.version, 1);

    // Writer remains usable for subsequent writes and backups
    let saved = service
        .update_settings(UpdateSettingsInput {
            theme: Some(Theme::Dark),
            ..Default::default()
        })
        .expect("writer usable after pre-commit preparer panic");
    assert_eq!(saved.version, 2);

    db.create_online_backup(&dir.path.join("backup_after_prep_panic.sqlite"))
        .expect("backup works after pre-commit preparer panic");
}

#[test]
fn preparer_panic_after_commit_preserves_committed_outcome_and_reports_publication_failure() {
    struct PanickingPublishGuard;
    impl<'a> PreparedCommit<'a> for PanickingPublishGuard {
        fn publish(self: Box<Self>) {
            panic!("simulated panic in PreparedCommit::publish after SQLite commit");
        }
    }

    struct PanickingAfterCommitPreparer;
    impl CommitPreparer for PanickingAfterCommitPreparer {
        fn prepare<'a>(&'a self) -> AppResult<Box<dyn PreparedCommit<'a> + 'a>> {
            Ok(Box::new(PanickingPublishGuard))
        }
    }

    let dir = TempDirGuard::new("m1_prep_panic_after");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::with_warning_reporter(
        Arc::clone(&db),
        Arc::new(|_| panic!("simulated broken stderr warning reporter")),
    ));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));
    let service = SettingsService::new(uow.clone(), clock.clone(), clock.clone());

    let unrelated_hook_ran = Arc::new(AtomicUsize::new(0));
    let c1 = Arc::clone(&unrelated_hook_ran);
    let c2 = Arc::clone(&unrelated_hook_ran);

    let outcome: CommitOutcome<morrow_lib::domain::settings::AppSettings> = uow
        .write_with_outcome(|repos| {
            use morrow_lib::domain::clock::ClockConfigSink;

            let mut s = repos.settings().get()?;
            s.theme = Theme::Dark;
            s.timezone = "Asia/Tokyo".into();
            s.day_start_time = "05:30".into();
            let saved = repos.settings().update(&s)?;

            repos.prepare_commit(Box::new(PanickingAfterCommitPreparer));
            repos.prepare_commit(clock.prepare_publish(ClockConfig {
                timezone: Asia::Tokyo,
                day_start_time: NaiveTime::from_hms_opt(5, 30, 0).unwrap(),
            }));
            repos.on_commit(Box::new(move || {
                c1.fetch_add(1, Ordering::SeqCst);
            }));
            repos.on_commit(Box::new(|| {
                panic!("simulated post-commit hook panic");
            }));
            repos.on_commit(Box::new(move || {
                c2.fetch_add(1, Ordering::SeqCst);
            }));

            Ok(saved)
        })
        .expect("committed outcome must NOT report rollback when publish/hook/warning panic");

    assert_eq!(outcome.value.theme, Theme::Dark);
    assert_eq!(outcome.value.version, 2);
    assert_eq!(outcome.publication_failures, 1);
    assert_eq!(outcome.hook_failures, 1);
    assert_eq!(uow.publication_failure_count(), 1);
    assert_eq!(uow.post_commit_failure_count(), 1);
    assert_eq!(unrelated_hook_ran.load(Ordering::SeqCst), 2);

    // Other preparer (SystemClock) still published atomically without poisoning its lock
    assert_eq!(
        clock.try_config().expect("clock lock not poisoned"),
        ClockConfig {
            timezone: Asia::Tokyo,
            day_start_time: NaiveTime::from_hms_opt(5, 30, 0).unwrap(),
        }
    );

    // Database change remained durable
    let persisted = service.get_settings().unwrap();
    assert_eq!(persisted.theme, Theme::Dark);
    assert_eq!(persisted.version, 2);

    // Writer remains usable even though the warning reporter itself panicked
    let next = service
        .update_settings(UpdateSettingsInput {
            theme: Some(Theme::Light),
            ..Default::default()
        })
        .expect("writer usable after publish and warning panics");
    assert_eq!(next.version, 3);

    db.create_online_backup(&dir.path.join("backup_after_publish_panic.sqlite"))
        .expect("backup succeeds after publish and warning panics");
}

#[test]
fn first_launch_and_reopen_via_app_state_initialize_preserve_timezone_and_settings() {
    // 1. First launch via production AppState::initialize_with_timezone_detector (valid TZ)
    let dir_valid = TempDirGuard::new("m1_appstate_tz_valid");
    let expected_device_id: String;
    {
        let state = AppState::initialize_with_timezone_detector(&dir_valid.path, || {
            Some("America/New_York".into())
        })
        .expect("first AppState launch");
        let s = state.settings_service.get_settings().unwrap();
        assert_eq!(s.timezone, "America/New_York");
        assert_eq!(state.clock.config().timezone, America::New_York);
        expected_device_id = s.device_id.clone();

        // Customize unrelated settings too
        state
            .settings_service
            .update_settings(UpdateSettingsInput {
                theme: Some(Theme::Dark),
                time_format: Some(TimeFormat::TwelveHour),
                week_starts_on: Some(WeekStart::Sunday),
                day_start_time: Some("05:30".into()),
                today_layout: Some(TodayLayout::GroupedByPlan),
                ..Default::default()
            })
            .unwrap();
    }

    // 2. Reopen existing DB with different detected TZ -> preserves custom TZ and unrelated settings
    {
        let state = AppState::initialize_with_timezone_detector(&dir_valid.path, || {
            Some("Europe/London".into())
        })
        .expect("reopen AppState with custom TZ");
        let s = state.settings_service.get_settings().unwrap();
        assert_eq!(s.timezone, "America/New_York");
        assert_eq!(s.device_id, expected_device_id);
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.time_format, TimeFormat::TwelveHour);
        assert_eq!(s.week_starts_on, WeekStart::Sunday);
        assert_eq!(s.day_start_time, "05:30");
        assert_eq!(s.today_layout, TodayLayout::GroupedByPlan);
        assert_eq!(s.version, 2);
        assert_eq!(
            state.clock.config(),
            ClockConfig {
                timezone: America::New_York,
                day_start_time: NaiveTime::from_hms_opt(5, 30, 0).unwrap(),
            }
        );

        // User explicitly changes timezone to UTC
        state
            .settings_service
            .update_settings(UpdateSettingsInput {
                timezone: Some("UTC".into()),
                ..Default::default()
            })
            .unwrap();
    }

    // 3. Reopen via production AppState::initialize when explicitly set to UTC -> preserves UTC & settings
    {
        let state = AppState::initialize(&dir_valid.path).expect("reopen via AppState::initialize");
        let s = state.settings_service.get_settings().unwrap();
        assert_eq!(s.timezone, "UTC");
        assert_eq!(s.device_id, expected_device_id);
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.time_format, TimeFormat::TwelveHour);
        assert_eq!(s.week_starts_on, WeekStart::Sunday);
        assert_eq!(s.day_start_time, "05:30");
        assert_eq!(s.today_layout, TodayLayout::GroupedByPlan);
        assert_eq!(s.version, 3);
        assert_eq!(
            state.clock.config(),
            ClockConfig {
                timezone: UTC,
                day_start_time: NaiveTime::from_hms_opt(5, 30, 0).unwrap(),
            }
        );
    }

    // 4. First launch with unavailable timezone detection -> falls back to UTC
    let dir_none = TempDirGuard::new("m1_appstate_tz_none");
    {
        let state = AppState::initialize_with_timezone_detector(&dir_none.path, || None)
            .expect("AppState with None detector");
        assert_eq!(state.settings_service.get_settings().unwrap().timezone, "UTC");
        assert_eq!(state.clock.config().timezone, UTC);
    }

    // 5. First launch with invalid timezone detection -> falls back to UTC
    let dir_invalid = TempDirGuard::new("m1_appstate_tz_invalid");
    {
        let state = AppState::initialize_with_timezone_detector(&dir_invalid.path, || {
            Some("Mars/Olympus".into())
        })
        .expect("AppState with invalid detector");
        assert_eq!(
            state.settings_service.get_settings().unwrap().timezone,
            "UTC"
        );
        assert_eq!(state.clock.config().timezone, UTC);
    }

    // 6. First launch via actual host AppState::initialize(&app_data_dir)
    let dir_host = TempDirGuard::new("m1_appstate_host");
    {
        let state = AppState::initialize(&dir_host.path).expect("host AppState::initialize");
        let s = state.settings_service.get_settings().unwrap();
        let parsed: Tz = s.timezone.parse().expect("valid stored IANA tz");
        assert_eq!(state.clock.config().timezone, parsed);
    }
}

#[test]
fn clock_config_snapshot_and_db_commit_never_expose_mixed_state_under_concurrency() {
    let dir = TempDirGuard::new("m1_clock_sync");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(db));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    }));
    let service = Arc::new(SettingsService::new(uow, clock.clone(), clock.clone()));

    // Failed transaction must leave ClockConfig unchanged
    let failed = service.update_settings(UpdateSettingsInput {
        timezone: Some("America/Chicago".into()),
        day_start_time: Some("99:99".into()),
        ..Default::default()
    });
    assert!(failed.is_err());
    assert_eq!(
        clock.config(),
        ClockConfig {
            timezone: UTC,
            day_start_time: NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        }
    );

    // Distinct paired (timezone, day_start) configurations: readers must NEVER observe a mixed pair
    let valid_pairs: Vec<(Tz, &'static str, &'static str)> = vec![
        (UTC, "UTC", "04:00"),
        (America::New_York, "America/New_York", "03:00"),
        (Europe::Berlin, "Europe/Berlin", "04:30"),
        (Asia::Tokyo, "Asia/Tokyo", "05:00"),
        (Pacific::Auckland, "Pacific/Auckland", "07:30"),
    ];

    let writer_specs: Vec<(&'static str, &'static str)> = valid_pairs
        .iter()
        .skip(1)
        .map(|(_, tz_name, ds)| (*tz_name, *ds))
        .collect();

    let writer_count = writer_specs.len();
    let reader_count = 4;
    let total_threads = writer_count + reader_count;
    let barrier = Arc::new(Barrier::new(total_threads));
    let writers_done = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::with_capacity(total_threads);

    for (tz_str, day_start_str) in writer_specs {
        let svc = Arc::clone(&service);
        let bar = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            bar.wait();
            for _ in 0..10 {
                svc.update_settings(UpdateSettingsInput {
                    timezone: Some(tz_str.to_string()),
                    day_start_time: Some(day_start_str.to_string()),
                    ..Default::default()
                })
                .expect("serialized writer update succeeds");
            }
        }));
    }

    for _ in 0..reader_count {
        let clk = Arc::clone(&clock);
        let svc = Arc::clone(&service);
        let bar = Arc::clone(&barrier);
        let done = Arc::clone(&writers_done);
        let pairs = valid_pairs.clone();
        handles.push(std::thread::spawn(move || {
            bar.wait();
            let mut exact_window_checks = 0usize;
            while !done.load(Ordering::Acquire) {
                let db_before = svc.get_settings().expect("read settings before clock");
                let snap = clk.try_config().expect("clock lock not poisoned");
                let db_after = svc.get_settings().expect("read settings after clock");

                let is_valid_pair = pairs.iter().any(|(tz, _, ds)| {
                    snap.timezone == *tz && snap.day_start_time == validate_hh_mm(ds).unwrap()
                });
                assert!(
                    is_valid_pair,
                    "Observed mixed/torn ClockConfig snapshot: {:?}",
                    snap
                );

                // If no commit interleaved between db_before and db_after, clock MUST match db_before
                // (never an older configuration than the already-committed db_before version).
                if db_before.version == db_after.version {
                    assert_eq!(snap.timezone.name(), db_before.timezone);
                    assert_eq!(
                        snap.day_start_time,
                        validate_hh_mm(&db_before.day_start_time).unwrap()
                    );
                    exact_window_checks += 1;
                }

                let _ = clk.try_logical_today().expect("logical_today succeeds");
            }
            assert!(exact_window_checks > 0);
        }));
    }

    for handle in handles.drain(..writer_count) {
        handle.join().expect("writer thread completes");
    }
    writers_done.store(true, Ordering::Release);
    for handle in handles {
        handle.join().expect("reader thread completes");
    }

    let final_db = service.get_settings().expect("read final settings");
    assert_eq!(final_db.version, 1 + (writer_count as i32) * 10);
    let final_snap = clock.config();
    assert_eq!(final_snap.timezone.name(), final_db.timezone);
    assert_eq!(
        final_snap.day_start_time,
        validate_hh_mm(&final_db.day_start_time).unwrap()
    );
}

#[test]
fn committed_settings_version_is_never_paired_with_older_clock_config() {
    let dir = TempDirGuard::new("m1_monotonic_clock_vis");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(Arc::clone(&db)));
    let clock = Arc::new(SystemClock::new(ClockConfig {
        timezone: UTC,
        day_start_time: NaiveTime::from_hms_opt(0, 0, 0).unwrap(),
    }));
    let service = Arc::new(SettingsService::new(uow, clock.clone(), clock.clone()));

    // Initialize version 1 with day_start_time = 00:00
    service
        .update_settings(UpdateSettingsInput {
            day_start_time: Some("00:00".into()),
            ..Default::default()
        })
        .unwrap();

    let total_updates = 60usize;
    let reader_count = 4usize;
    let barrier = Arc::new(Barrier::new(1 + reader_count));
    let done = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();

    // Monotonic writer: step i writes (00:01 .. 01:00) so version monotonically determines day_start
    {
        let svc = Arc::clone(&service);
        let bar = Arc::clone(&barrier);
        let done_flag = Arc::clone(&done);
        handles.push(std::thread::spawn(move || {
            bar.wait();
            for step in 1..=total_updates {
                let hh = step / 60;
                let mm = step % 60;
                let time_str = format!("{hh:02}:{mm:02}");
                svc.update_settings(UpdateSettingsInput {
                    day_start_time: Some(time_str),
                    ..Default::default()
                })
                .expect("monotonic settings update succeeds");
            }
            done_flag.store(true, Ordering::Release);
        }));
    }

    for _ in 0..reader_count {
        let svc = Arc::clone(&service);
        let clk = Arc::clone(&clock);
        let bar = Arc::clone(&barrier);
        let done_flag = Arc::clone(&done);
        handles.push(std::thread::spawn(move || {
            bar.wait();
            let mut samples = 0usize;
            while !done_flag.load(Ordering::Acquire) {
                let db_row = svc.get_settings().expect("read settings");
                let clk_cfg = clk.try_config().expect("read clock");
                let db_day_start = validate_hh_mm(&db_row.day_start_time).unwrap();
                assert!(
                    clk_cfg.day_start_time >= db_day_start,
                    "Observed committed DB version {} ({}) paired with older clock config ({})",
                    db_row.version,
                    db_row.day_start_time,
                    clk_cfg.day_start_time
                );
                samples += 1;
            }
            assert!(samples > 0);
        }));
    }

    for handle in handles {
        handle.join().expect("thread completes cleanly");
    }

    let final_db = service.get_settings().unwrap();
    assert_eq!(final_db.day_start_time, "01:00");
    assert_eq!(
        clock.try_config().unwrap().day_start_time,
        NaiveTime::from_hms_opt(1, 0, 0).unwrap()
    );
}

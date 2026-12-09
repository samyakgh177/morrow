use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};

use chrono::{NaiveTime, TimeZone, Utc};
use chrono_tz::{Tz, UTC};
use rusqlite::{TransactionBehavior, params};
use uuid::Uuid;

use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::domain::clock::{Clock, FakeClock, NoopClockConfigSink};
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::settings::{Theme, UpdateSettingsInput, validate_hh_mm};
use morrow_lib::domain::uow::UnitOfWorkExt;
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
fn first_launch_initializes_local_timezone_and_preserves_subsequent_configs() {
    let dir = TempDirGuard::new("m1_tz_init");
    let db_path = dir.db_path();

    // First initialization detects America/New_York
    {
        let db = Arc::new(
            DatabaseManager::open_with_timezone_detector(&db_path, || {
                Some("America/New_York".into())
            })
            .expect("first open"),
        );
        let uow = SqliteUnitOfWork::new(db);
        let settings = uow.read(|r| r.settings().get()).unwrap();
        assert_eq!(settings.timezone, "America/New_York");
    }

    // Subsequent launch must NOT overwrite existing timezone even if detector reports another zone
    {
        let db = Arc::new(
            DatabaseManager::open_with_timezone_detector(&db_path, || {
                Some("Europe/London".into())
            })
            .expect("second open"),
        );
        let uow = Arc::new(SqliteUnitOfWork::new(db));
        let settings = uow.read(|r| r.settings().get()).unwrap();
        assert_eq!(settings.timezone, "America/New_York");

        // User explicitly sets timezone to UTC
        let clock = Arc::new(FakeClock::new(
            Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap(),
            UTC,
            NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
        ));
        let service = SettingsService::new(uow, clock, Arc::new(NoopClockConfigSink));
        service
            .update_settings(UpdateSettingsInput {
                timezone: Some("UTC".into()),
                ..Default::default()
            })
            .unwrap();
    }

    // Subsequent launch must preserve user-configured "UTC" and not overwrite it
    {
        let db = Arc::new(
            DatabaseManager::open_with_timezone_detector(&db_path, || {
                Some("Asia/Tokyo".into())
            })
            .expect("third open"),
        );
        let uow = SqliteUnitOfWork::new(db);
        let settings = uow.read(|r| r.settings().get()).unwrap();
        assert_eq!(settings.timezone, "UTC");
    }
}

#[test]
fn first_launch_falls_back_to_utc_when_timezone_detection_fails_or_invalid() {
    let dir_none = TempDirGuard::new("m1_tz_none");
    let db_none = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir_none.db_path(), || None)
            .expect("open with None detector"),
    );
    let settings_none = SqliteUnitOfWork::new(db_none)
        .read(|r| r.settings().get())
        .unwrap();
    assert_eq!(settings_none.timezone, "UTC");

    let dir_invalid = TempDirGuard::new("m1_tz_invalid");
    let db_invalid = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir_invalid.db_path(), || {
            Some("Mars/Olympus".into())
        })
        .expect("open with invalid detector"),
    );
    let settings_invalid = SqliteUnitOfWork::new(db_invalid)
        .read(|r| r.settings().get())
        .unwrap();
    assert_eq!(settings_invalid.timezone, "UTC");

    // Default host open detects a valid IANA timezone (or falls back to UTC cleanly)
    let dir_host = TempDirGuard::new("m1_tz_host");
    let db_host = Arc::new(DatabaseManager::open(dir_host.db_path()).expect("host open"));
    let settings_host = SqliteUnitOfWork::new(db_host)
        .read(|r| r.settings().get())
        .unwrap();
    assert!(settings_host.timezone.parse::<Tz>().is_ok());
}

#[test]
fn system_clock_updates_atomically_on_commit_under_concurrent_updates() {
    let dir = TempDirGuard::new("m1_clock_sync");
    let db = Arc::new(
        DatabaseManager::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let uow = Arc::new(SqliteUnitOfWork::new(db));
    let clock = Arc::new(SystemClock::new(
        UTC,
        NaiveTime::from_hms_opt(4, 0, 0).unwrap(),
    ));
    let service = Arc::new(SettingsService::new(
        uow,
        clock.clone(),
        clock.clone(),
    ));

    // Failed transaction must leave SystemClock unchanged
    let failed = service.update_settings(UpdateSettingsInput {
        timezone: Some("America/Chicago".into()),
        day_start_time: Some("99:99".into()),
        ..Default::default()
    });
    assert!(failed.is_err());
    assert_eq!(clock.timezone(), UTC);
    assert_eq!(
        clock.day_start_time(),
        NaiveTime::from_hms_opt(4, 0, 0).unwrap()
    );

    // Concurrent multi-threaded settings updates serialize on the writer lock and sync SystemClock on commit
    let updates: Vec<(&'static str, &'static str)> = vec![
        ("America/New_York", "03:00"),
        ("Europe/Berlin", "04:30"),
        ("Asia/Tokyo", "05:00"),
        ("Australia/Sydney", "05:30"),
        ("America/Los_Angeles", "06:00"),
        ("Europe/London", "06:30"),
        ("Asia/Karachi", "07:00"),
        ("Pacific/Auckland", "07:30"),
    ];

    let thread_count = updates.len();
    let barrier = Arc::new(Barrier::new(thread_count));
    let mut handles = Vec::with_capacity(thread_count);

    for (tz_str, day_start_str) in updates {
        let svc = Arc::clone(&service);
        let bar = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            bar.wait();
            for _ in 0..3 {
                svc.update_settings(UpdateSettingsInput {
                    timezone: Some(tz_str.to_string()),
                    day_start_time: Some(day_start_str.to_string()),
                    ..Default::default()
                })
                .expect("serialized writer update succeeds");
            }
        }));
    }

    for handle in handles {
        handle.join().expect("worker thread completes");
    }

    let final_db = service.get_settings().expect("read final settings");
    assert_eq!(final_db.version, 1 + (thread_count as i32) * 3);
    assert_eq!(clock.timezone().name(), final_db.timezone);
    assert_eq!(
        clock.day_start_time(),
        validate_hh_mm(&final_db.day_start_time).unwrap()
    );
}

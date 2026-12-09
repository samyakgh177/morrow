use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::{America, Asia, Europe, Pacific, Tz, UTC};
use rusqlite::params;
use uuid::Uuid;

use morrow_lib::app_state::AppState;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::domain::clock::{ClockConfig, FakeClock};
use morrow_lib::domain::error::{AppError, AppResult, ErrorCode};
use morrow_lib::domain::settings::{
    Theme, TimeFormat, TodayLayout, UpdateSettingsInput, WeekStart, validate_hh_mm,
};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::migrations::migrations;
use morrow_lib::infrastructure::sqlite_repos::settings_repo;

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
    let db = Database::open(dir.db_path()).expect("open db");

    db.read(|tx| {
        let mut stmt = tx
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
            "plan_execution_resources",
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

        let device_id: String = tx
            .query_row("SELECT device_id FROM app_settings WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_ne!(device_id, "__PENDING_DEVICE_ID__");
        assert!(Uuid::parse_str(&device_id).is_ok());

        let mode: String = tx
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");

        let fk: i32 = tx
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);

        let query_only: i32 = tx.query_row("PRAGMA query_only", [], |r| r.get(0)).unwrap();
        assert_eq!(query_only, 1);

        Ok(())
    })
    .expect("read succeeds");
}

#[test]
fn read_blocks_writes_and_restores_writable_connection_state() {
    let dir = TempDirGuard::new("m1_read_only");
    let db = Database::open(dir.db_path()).expect("open db");

    // Attempted mutation inside db.read must fail under PRAGMA query_only = ON
    let write_in_read: AppResult<()> = db.read(|tx| {
        tx.execute("UPDATE app_settings SET theme = 'dark' WHERE id = 1", [])
            .map(|_| ())
            .map_err(|_| AppError::DbError(None))
    });
    assert!(write_in_read.is_err());

    // Subsequent transaction must still be writable (QueryOnlyGuard restored query_only = OFF)
    let saved = db
        .transaction(|tx| {
            let mut s = settings_repo::get(tx)?;
            s.theme = Theme::Dark;
            settings_repo::update(tx, &s)
        })
        .expect("subsequent write transaction succeeds");
    assert_eq!(saved.theme, Theme::Dark);
    assert_eq!(saved.version, 2);
}

#[test]
fn foreign_keys_and_check_constraints_are_enforced() {
    let dir = TempDirGuard::new("m1_fk_check");
    let db = Database::open(dir.db_path()).expect("open db");
    let now = "2026-12-09T12:00:00.000Z";

    db.transaction(|tx| {
        // Foreign key violation on missing goal_id
        let milestone_err = tx.execute(
            "INSERT INTO milestones (id, goal_id, title, created_at, updated_at)
             VALUES (?1, ?2, 'M1', ?3, ?3)",
            params![Uuid::now_v7().to_string(), Uuid::now_v7().to_string(), now],
        );
        assert!(milestone_err.is_err());

        // Goal supports project_based progress
        let goal_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO goals (id, title, progress_type, created_at, updated_at)
             VALUES (?1, 'Ship Morrow', 'project_based', ?2, ?2)",
            params![goal_id, now],
        )
        .expect("project_based goal inserts cleanly");

        // Manual task cannot use recurring status 'missed'
        let bad_status = tx.execute(
            "INSERT INTO task_executions (id, source, title, status, rollover_policy, created_at, updated_at)
             VALUES (?1, 'manual', 'Task', 'missed', 'carry_forward', ?2, ?2)",
            params![Uuid::now_v7().to_string(), now],
        );
        assert!(bad_status.is_err());

        // All-day calendar event rejects UTC timestamps and accepts inclusive dates
        let bad_all_day = tx.execute(
            "INSERT INTO calendar_events (id, title, all_day, start_at, end_at, created_at, updated_at)
             VALUES (?1, 'Birthday', 1, ?2, ?2, ?2, ?2)",
            params![Uuid::now_v7().to_string(), now],
        );
        assert!(bad_all_day.is_err());

        tx.execute(
            "INSERT INTO calendar_events (id, title, all_day, start_date, end_date, created_at, updated_at)
             VALUES (?1, 'Birthday', 1, '2026-12-10', '2026-12-10', ?2, ?2)",
            params![Uuid::now_v7().to_string(), now],
        )
        .expect("inclusive single-day all-day event succeeds");

        Ok(())
    })
    .unwrap();
}

#[test]
fn cross_plan_session_integrity_prevents_mismatched_plan_day() {
    let dir = TempDirGuard::new("m1_cross_plan");
    let db = Database::open(dir.db_path()).expect("open db");
    let now = "2026-12-09T12:00:00.000Z";

    db.transaction(|tx| {
        let plan_a = Uuid::now_v7().to_string();
        let plan_b = Uuid::now_v7().to_string();
        let enrollment_a = Uuid::now_v7().to_string();
        let day_a = Uuid::now_v7().to_string();
        let day_b = Uuid::now_v7().to_string();

        tx.execute(
            "INSERT INTO plans (id, title, status, created_at, updated_at) VALUES (?1, 'Plan A', 'ready', ?2, ?2)",
            params![plan_a, now],
        ).unwrap();
        tx.execute(
            "INSERT INTO plans (id, title, status, created_at, updated_at) VALUES (?1, 'Plan B', 'ready', ?2, ?2)",
            params![plan_b, now],
        ).unwrap();

        tx.execute(
            "INSERT INTO plan_days (id, plan_id, day_number, title, phase_title, phase_order, created_at, updated_at)
             VALUES (?1, ?2, 1, 'Day 1', 'Phase 1', 1, ?3, ?3)",
            params![day_a, plan_a, now],
        ).unwrap();
        tx.execute(
            "INSERT INTO plan_days (id, plan_id, day_number, title, phase_title, phase_order, created_at, updated_at)
             VALUES (?1, ?2, 1, 'Day 1', 'Phase 1', 1, ?3, ?3)",
            params![day_b, plan_b, now],
        ).unwrap();

        tx.execute(
            "INSERT INTO plan_enrollments (id, plan_id, status, current_day_number, started_at, created_at, updated_at)
             VALUES (?1, ?2, 'active', 1, ?3, ?3, ?3)",
            params![enrollment_a, plan_a, now],
        ).unwrap();

        let mismatched = tx.execute(
            "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-12-09', ?5, ?5)",
            params![Uuid::now_v7().to_string(), plan_a, enrollment_a, day_b, now],
        );
        assert!(mismatched.is_err());

        tx.execute(
            "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-12-09', ?5, ?5)",
            params![Uuid::now_v7().to_string(), plan_a, enrollment_a, day_a, now],
        )
        .expect("matching plan session succeeds");

        Ok(())
    })
    .unwrap();
}

#[test]
fn recurring_idempotency_persists_across_soft_deletion() {
    let dir = TempDirGuard::new("m1_recur_soft_del");
    let db = Database::open(dir.db_path()).expect("open db");
    let now = "2026-12-09T12:00:00.000Z";

    db.transaction(|tx| {
        let series_id = Uuid::now_v7().to_string();
        let occ_id = Uuid::now_v7().to_string();

        tx.execute(
            "INSERT INTO recurring_tasks (id, title, created_at, updated_at) VALUES (?1, 'Gym', ?2, ?2)",
            params![series_id, now],
        ).unwrap();

        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, scheduled_date, original_date,
                rollover_policy, recurring_task_id, created_at, updated_at
             ) VALUES (?1, 'recurring', 'Gym', 'todo', '2026-12-10', '2026-12-10', 'never', ?2, ?3, ?3)",
            params![occ_id, series_id, now],
        ).unwrap();

        tx.execute(
            "UPDATE task_executions SET deleted_at = ?2, version = version + 1 WHERE id = ?1",
            params![occ_id, now],
        ).unwrap();

        let duplicate = tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, scheduled_date, original_date,
                rollover_policy, recurring_task_id, created_at, updated_at
             ) VALUES (?1, 'recurring', 'Gym', 'todo', '2026-12-10', '2026-12-10', 'never', ?2, ?3, ?3)",
            params![Uuid::now_v7().to_string(), series_id, now],
        );
        assert!(duplicate.is_err());

        tx.execute(
            "UPDATE task_executions SET deleted_at = NULL, version = version + 1 WHERE id = ?1",
            params![occ_id],
        ).unwrap();

        Ok(())
    })
    .unwrap();
}

#[test]
fn habit_logs_support_multi_entry_numeric_and_unique_rest_or_skip() {
    let dir = TempDirGuard::new("m1_habits");
    let db = Database::open(dir.db_path()).expect("open db");
    let now = "2026-12-09T12:00:00.000Z";

    db.transaction(|tx| {
        let habit_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO habits (id, name, tracking_type, frequency, target_value, min_threshold, unit, start_date, created_at, updated_at)
             VALUES (?1, 'Water', 'numeric', 'daily', 3.0, 2.0, 'L', '2026-12-09', ?2, ?2)",
            params![habit_id, now],
        ).unwrap();

        for amount in [1.0_f64, 1.5_f64] {
            tx.execute(
                "INSERT INTO habit_logs (id, habit_id, log_date, status, numeric_value, created_at, updated_at)
                 VALUES (?1, ?2, '2026-12-09', 'completed', ?3, ?4, ?4)",
                params![Uuid::now_v7().to_string(), habit_id, amount, now],
            ).unwrap();
        }

        tx.execute(
            "INSERT INTO habit_logs (id, habit_id, log_date, status, created_at, updated_at)
             VALUES (?1, ?2, '2026-12-10', 'rest', ?3, ?3)",
            params![Uuid::now_v7().to_string(), habit_id, now],
        ).unwrap();

        let second_skip = tx.execute(
            "INSERT INTO habit_logs (id, habit_id, log_date, status, created_at, updated_at)
             VALUES (?1, ?2, '2026-12-10', 'skipped', ?3, ?3)",
            params![Uuid::now_v7().to_string(), habit_id, now],
        );
        assert!(second_skip.is_err());

        Ok(())
    })
    .unwrap();
}

#[test]
fn time_logs_enforce_single_running_timer_and_transactional_overlap_protection() {
    let dir = TempDirGuard::new("m1_time_logs");
    let db = Database::open(dir.db_path()).expect("open db");
    let now = "2026-12-09T12:00:00.000Z";

    let task_id = Uuid::now_v7().to_string();
    db.transaction(|tx| {
        tx.execute(
            "INSERT INTO task_executions (id, source, title, status, rollover_policy, created_at, updated_at)
             VALUES (?1, 'manual', 'Deep work', 'in_progress', 'carry_forward', ?2, ?2)",
            params![task_id, now],
        ).unwrap();

        tx.execute(
            "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, created_at, updated_at)
             VALUES (?1, ?2, 'timer', '2026-12-09T09:00:00.000Z', NULL, ?3, ?3)",
            params![Uuid::now_v7().to_string(), task_id, now],
        ).unwrap();

        let second_open = tx.execute(
            "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, created_at, updated_at)
             VALUES (?1, ?2, 'timer', '2026-12-09T09:05:00.000Z', NULL, ?3, ?3)",
            params![Uuid::now_v7().to_string(), task_id, now],
        );
        assert!(second_open.is_err());

        tx.execute(
            "UPDATE task_time_logs
             SET end_at = '2026-12-09T09:30:00.000Z', duration_seconds = 1800, version = version + 1
             WHERE task_execution_id = ?1 AND end_at IS NULL",
            params![task_id],
        ).unwrap();
        Ok(())
    }).unwrap();

    let insert_manual = |start: &str, end: &str, secs: i64| -> AppResult<()> {
        db.transaction(|tx| {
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
                return Err(AppError::Validation("TIME_OVERLAP".into()));
            }
            tx.execute(
                "INSERT INTO task_time_logs (id, task_execution_id, entry_type, start_at, end_at, duration_seconds, created_at, updated_at)
                 VALUES (?1, ?2, 'manual', ?3, ?4, ?5, ?6, ?6)",
                params![Uuid::now_v7().to_string(), task_id, start, end, secs, now],
            ).unwrap();
            Ok(())
        })
    };

    assert!(insert_manual("2026-12-09T09:30:00.000Z", "2026-12-09T10:00:00.000Z", 1800).is_ok());
    assert!(insert_manual("2026-12-09T09:15:00.000Z", "2026-12-09T09:45:00.000Z", 1800).is_err());
}

#[test]
fn transaction_rollback_settings_update_and_online_backup_work() {
    let dir = TempDirGuard::new("m1_tx_backup");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap(),
    ));
    let service = SettingsService::new(Arc::clone(&db), clock);

    let initial = service.get_settings().expect("get initial settings");
    assert_eq!(initial.version, 1);
    assert_eq!(initial.theme, Theme::System);

    // Returned Err rolls back transaction completely
    let rollback_attempt: AppResult<()> = db.transaction(|tx| {
        let mut modified = settings_repo::get(tx)?;
        modified.theme = Theme::Dark;
        settings_repo::update(tx, &modified)?;
        Err(AppError::Validation("simulated failure".into()))
    });
    assert!(rollback_attempt.is_err());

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
    db.create_online_backup(&backup_path)
        .expect("online backup succeeds");
    let backup_db = Arc::new(Database::open(&backup_path).expect("open backup"));
    let backup_service = SettingsService::new(
        backup_db,
        Arc::new(FakeClock::new(
            Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap(),
        )),
    );
    let restored = backup_service.get_settings().unwrap();
    assert_eq!(restored.theme, Theme::Dark);
    assert_eq!(restored.version, 2);
}

#[test]
fn mutex_poisoning_and_unwinding_rollback_are_handled_explicitly() {
    let dir = TempDirGuard::new("m1_mutex_poison");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );

    // Simulate a panic inside a write transaction; Transaction::drop rolls back uncommitted SQLite
    // changes during unwind, and subsequent Database calls surface mutex poisoning as AppError::DbError.
    let db_for_thread = Arc::clone(&db);
    let _ = std::thread::spawn(move || {
        let _: AppResult<()> = db_for_thread.transaction(|tx| {
            let mut s = settings_repo::get(tx)?;
            s.theme = Theme::Dark;
            settings_repo::update(tx, &s)?;
            panic!("unexpected panic in transaction");
        });
    })
    .join();

    // Subsequent accesses surface explicit DbError rather than panicking or silently ignoring poisoning
    let read_after = db.read(|tx| settings_repo::get(tx));
    assert!(matches!(read_after, Err(AppError::DbError(_))));
    let write_after = db.transaction(|tx| settings_repo::get(tx));
    assert!(matches!(write_after, Err(AppError::DbError(_))));
    assert_eq!(
        read_after.unwrap_err().to_payload().code,
        ErrorCode::DbError
    );

    // Reopening the database on disk confirms the panicked transaction was rolled back cleanly
    let reopened = Database::open(dir.db_path()).expect("reopen clean db");
    let persisted = reopened.read(|tx| settings_repo::get(tx)).unwrap();
    assert_eq!(persisted.theme, Theme::System);
    assert_eq!(persisted.version, 1);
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
        assert_eq!(
            state.settings_service.get_clock_config().unwrap().timezone,
            America::New_York
        );
        expected_device_id = s.device_id.clone();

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
            state.settings_service.get_clock_config().unwrap(),
            ClockConfig {
                timezone: America::New_York,
                day_start_time: NaiveTime::from_hms_opt(5, 30, 0).unwrap(),
            }
        );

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
            state.settings_service.get_clock_config().unwrap(),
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
        assert_eq!(
            state.settings_service.get_settings().unwrap().timezone,
            "UTC"
        );
        assert_eq!(
            state.settings_service.get_clock_config().unwrap().timezone,
            UTC
        );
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
        assert_eq!(
            state.settings_service.get_clock_config().unwrap().timezone,
            UTC
        );
    }

    // 6. First launch via actual host AppState::initialize(&app_data_dir)
    let dir_host = TempDirGuard::new("m1_appstate_host");
    {
        let state = AppState::initialize(&dir_host.path).expect("host AppState::initialize");
        let s = state.settings_service.get_settings().unwrap();
        let parsed: Tz = s.timezone.parse().expect("valid stored IANA tz");
        assert_eq!(
            state.settings_service.get_clock_config().unwrap().timezone,
            parsed
        );
    }
}

#[test]
fn logical_today_uses_persisted_timezone_and_day_start_boundaries() {
    let dir = TempDirGuard::new("m1_logical_today");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("Asia/Karachi".into()))
            .expect("open db"),
    );

    // 2026-12-09 02:30+05:00 == 2026-12-08 21:30Z -> before 04:00 boundary, so logical day is Dec 8
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 8, 21, 30, 0).unwrap(),
    ));
    let service = SettingsService::new(db, clock);
    assert_eq!(
        service.logical_today().unwrap(),
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    );

    // Move day_start_time to 02:00 -> 02:30+05:00 is now Dec 9
    service
        .update_settings(UpdateSettingsInput {
            day_start_time: Some("02:00".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.logical_today().unwrap(),
        NaiveDate::from_ymd_opt(2026, 12, 9).unwrap()
    );

    // Switch timezone to America/New_York (EST -05:00 -> 16:30 on Dec 8) -> logical day becomes Dec 8
    service
        .update_settings(UpdateSettingsInput {
            timezone: Some("America/New_York".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.logical_today().unwrap(),
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    );
}

#[test]
fn concurrent_serialized_writes_and_consistent_read_snapshots_never_mix_state() {
    let dir = TempDirGuard::new("m1_concurrent_rw");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap(),
    ));
    let service = Arc::new(SettingsService::new(Arc::clone(&db), clock));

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
    let reader_count = 4usize;
    let barrier = Arc::new(Barrier::new(writer_count + reader_count));
    let writers_done = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();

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
                .expect("serialized write succeeds");
            }
        }));
    }

    for _ in 0..reader_count {
        let db_ref = Arc::clone(&db);
        let bar = Arc::clone(&barrier);
        let done = Arc::clone(&writers_done);
        let pairs = valid_pairs.clone();
        handles.push(std::thread::spawn(move || {
            bar.wait();
            let mut snapshots = 0usize;
            while !done.load(Ordering::Acquire) {
                // Multi-query read inside one consistent SQLite read snapshot
                let (first, second) = db_ref
                    .read(|tx| {
                        let a = settings_repo::get(tx)?;
                        let b = settings_repo::get(tx)?;
                        Ok((a, b))
                    })
                    .expect("consistent read snapshot succeeds");
                assert_eq!(first, second);

                let cfg = first.clock_config().unwrap();
                let is_valid_pair = pairs.iter().any(|(tz, _, ds)| {
                    cfg.timezone == *tz && cfg.day_start_time == validate_hh_mm(ds).unwrap()
                });
                assert!(is_valid_pair, "Mixed settings snapshot: {:?}", cfg);
                snapshots += 1;
            }
            assert!(snapshots > 0);
        }));
    }

    for handle in handles.drain(..writer_count) {
        handle.join().expect("writer completes");
    }
    writers_done.store(true, Ordering::Release);
    for handle in handles {
        handle.join().expect("reader completes");
    }

    let final_settings = service.get_settings().unwrap();
    assert_eq!(final_settings.version, 1 + (writer_count as i32) * 10);
}

#[test]
fn task_events_immutability_triggers_reject_update_and_delete() {
    let dir = TempDirGuard::new("m2_immutable_task_events");
    let db = Database::open(dir.db_path()).expect("open db");

    let task_id = Uuid::now_v7().to_string();
    let event_id = Uuid::now_v7().to_string();
    let now = "2026-05-10T09:00:00.000Z";

    db.transaction(|tx| {
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, rollover_policy, sort_order,
                created_at, updated_at, version
            ) VALUES (?1, 'manual', 'Immutable audit target', 'todo', 'medium', 'carry_forward', 0, ?2, ?2, 1)",
            params![task_id, now],
        )
        .map_err(|e| AppError::DbError(Some(Box::new(e))))?;

        tx.execute(
            "INSERT INTO task_events (
                id, task_execution_id, event_type, old_value, new_value, occurred_at, device_id
            ) VALUES (?1, ?2, 'created', NULL, '{\"title\":\"Immutable audit target\"}', ?3, 'device-1')",
            params![event_id, task_id, now],
        )
        .map_err(|e| AppError::DbError(Some(Box::new(e))))?;

        Ok(())
    })
    .expect("insert task and task event");

    let update_err = db
        .transaction(|tx| {
            tx.execute(
                "UPDATE task_events SET new_value = 'tampered' WHERE id = ?1",
                params![event_id],
            )
            .map(|_| ())
            .map_err(|e| AppError::Validation(e.to_string()))
        })
        .unwrap_err();
    assert!(
        update_err.to_string().contains("immutable"),
        "expected immutable error, got: {update_err}"
    );

    let delete_err = db
        .transaction(|tx| {
            tx.execute("DELETE FROM task_events WHERE id = ?1", params![event_id])
                .map(|_| ())
                .map_err(|e| AppError::Validation(e.to_string()))
        })
        .unwrap_err();
    assert!(
        delete_err.to_string().contains("immutable"),
        "expected immutable error, got: {delete_err}"
    );

    let persisted: (String, Option<String>, Option<String>, String, String) = db
        .read(|tx| {
            tx.query_row(
                "SELECT event_type, old_value, new_value, occurred_at, device_id
                 FROM task_events WHERE id = ?1",
                params![event_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|e| AppError::DbError(Some(Box::new(e))))
        })
        .expect("read original task_event");

    assert_eq!(persisted.0, "created");
    assert_eq!(persisted.1, None);
    assert_eq!(
        persisted.2.as_deref(),
        Some("{\"title\":\"Immutable audit target\"}")
    );
    assert_eq!(persisted.3, now);
    assert_eq!(persisted.4, "device-1");
}

#[test]
fn activity_events_immutability_triggers_and_inbox_priority_check_work() {
    let dir = TempDirGuard::new("m2_immutable_activity_events");
    let db = Database::open(dir.db_path()).expect("open db");

    let event_id = Uuid::now_v7().to_string();
    let entity_id = Uuid::now_v7().to_string();
    let now = "2026-05-10T09:00:00.000Z";

    db.transaction(|tx| {
        tx.execute(
            "INSERT INTO activity_events (
                id, entity_type, entity_id, event_type, old_value, new_value, occurred_at, device_id
            ) VALUES (?1, 'note', ?2, 'created', NULL, '{\"title\":\"Original\"}', ?3, 'device-1')",
            params![event_id, entity_id, now],
        )
        .map_err(|e| AppError::DbError(Some(Box::new(e))))?;
        Ok(())
    })
    .expect("insert activity_event");

    let update_err = db
        .transaction(|tx| {
            tx.execute(
                "UPDATE activity_events SET new_value = 'tampered' WHERE id = ?1",
                params![event_id],
            )
            .map(|_| ())
            .map_err(|e| AppError::Validation(e.to_string()))
        })
        .unwrap_err();
    assert!(update_err.to_string().contains("immutable"));

    let delete_err = db
        .transaction(|tx| {
            tx.execute(
                "DELETE FROM activity_events WHERE id = ?1",
                params![event_id],
            )
            .map(|_| ())
            .map_err(|e| AppError::Validation(e.to_string()))
        })
        .unwrap_err();
    assert!(delete_err.to_string().contains("immutable"));

    let bad_priority = db
        .transaction(|tx| {
            tx.execute(
                "INSERT INTO inbox_items (
                    id, item_type, title, status, priority, created_at, updated_at, version
                ) VALUES (?1, 'task', 'Bad priority', 'inbox', 'critical', ?2, ?2, 1)",
                params![Uuid::now_v7().to_string(), now],
            )
            .map(|_| ())
            .map_err(|e| AppError::DbError(Some(Box::new(e))))
        })
        .unwrap_err();
    assert_eq!(bad_priority.code(), ErrorCode::DbError);
}

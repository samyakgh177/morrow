use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};
use uuid::Uuid;

use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::ErrorCode;
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::task::{
    CreateTaskInput, TaskEventType, TaskSource, TaskStatus, UpdateTaskInput,
};
use morrow_lib::domain::time_log::{
    CreateManualTimeLogInput, TimeLogEntryType, UpdateManualTimeLogInput,
};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::migrations::migrations;
use morrow_lib::infrastructure::sqlite_repos::task_event_repo;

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
        self.path.join("morrow_timer_test.sqlite")
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
struct MutableClock {
    now: Mutex<DateTime<Utc>>,
}

impl MutableClock {
    fn new(initial: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(initial),
        }
    }

    fn set(&self, instant: DateTime<Utc>) {
        *self.now.lock().expect("clock lock") = instant;
    }

    fn advance(&self, delta: Duration) {
        *self.now.lock().expect("clock lock") += delta;
    }
}

impl Clock for MutableClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
}

fn setup_services(
    prefix: &str,
    initial_utc: DateTime<Utc>,
) -> (
    TempDirGuard,
    Arc<Database>,
    Arc<MutableClock>,
    TaskService,
    TimerService,
) {
    let dir = TempDirGuard::new(prefix);
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock = Arc::new(MutableClock::new(initial_utc));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    let task_service = TaskService::new(Arc::clone(&db), clock.clone(), Arc::clone(&ids));
    let timer_service = TimerService::new(Arc::clone(&db), clock.clone(), ids);
    (dir, db, clock, task_service, timer_service)
}

fn create_manual_task(task_service: &TaskService, title: &str) -> String {
    task_service
        .create_task(CreateTaskInput {
            title: title.to_string(),
            description: None,
            priority: None,
            scheduled_date: Some("2026-12-09".to_string()),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(30),
            notes: None,
            rollover_policy: None,
            sort_order: None,
            ..Default::default()
        })
        .expect("create task")
        .id
}

fn seed_non_manual_execution(
    db: &Database,
    id: &str,
    source: TaskSource,
    status: TaskStatus,
    now_iso: &str,
) {
    db.transaction(|tx| {
        match source {
            TaskSource::Recurring => {
                let rec_task_id = Uuid::now_v7().to_string();
                tx.execute(
                    "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
                     VALUES (?1, 'Recurring item', ?2, ?2)",
                    params![rec_task_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO task_executions (
                        id, source, title, status, priority, scheduled_date, original_date,
                        rollover_policy, sort_order, recurring_task_id, created_at, updated_at, version
                    ) VALUES (
                        ?1, 'recurring', 'Recurring item', ?2, 'medium', '2026-12-09', '2026-12-09',
                        'never', 0, ?3, ?4, ?4, 1
                    )",
                    params![id, status.as_str(), rec_task_id, now_iso],
                )
                .unwrap();
            }
            TaskSource::Plan => {
                let plan_id = Uuid::now_v7().to_string();
                let plan_day_id = Uuid::now_v7().to_string();
                let plan_task_id = Uuid::now_v7().to_string();
                let enrollment_id = Uuid::now_v7().to_string();
                let session_id = Uuid::now_v7().to_string();
                tx.execute(
                    "INSERT INTO plans (id, title, created_at, updated_at)
                     VALUES (?1, 'Rust Plan', ?2, ?2)",
                    params![plan_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO plan_days (id, plan_id, day_number, title, created_at, updated_at)
                     VALUES (?1, ?2, 1, 'Day 1', ?3, ?3)",
                    params![plan_day_id, plan_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO plan_tasks (id, plan_day_id, title, sort_order, created_at, updated_at)
                     VALUES (?1, ?2, 'Plan item', 1, ?3, ?3)",
                    params![plan_task_id, plan_day_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO plan_enrollments (id, plan_id, status, started_at, created_at, updated_at)
                     VALUES (?1, ?2, 'active', ?3, ?3, ?3)",
                    params![enrollment_id, plan_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-12-09', ?5, ?5)",
                    params![session_id, plan_id, enrollment_id, plan_day_id, now_iso],
                )
                .unwrap();
                tx.execute(
                    "INSERT INTO task_executions (
                        id, source, title, status, priority, rollover_policy, sort_order,
                        plan_task_id, plan_day_session_id, snapshot_plan_name, snapshot_day_number,
                        created_at, updated_at, version
                    ) VALUES (
                        ?1, 'plan', 'Plan item', ?2, 'medium', 'carry_forward', 0,
                        ?3, ?4, 'Rust Plan', 1, ?5, ?5, 1
                    )",
                    params![id, status.as_str(), plan_task_id, session_id, now_iso],
                )
                .unwrap();
            }
            TaskSource::Manual => unreachable!(),
        }
        Ok(())
    })
    .expect("commit non-manual task");
}

#[test]
fn migration_0009_upgrade_preserves_rowid_order_triggers_and_indexes() {
    let dir = TempDirGuard::new("m3_mig_0009_upgrade");
    let mut conn = Connection::open(dir.db_path()).expect("open raw sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();

    // Initialize at version 8.
    migrations().to_version(&mut conn, 8).expect("migrate to 8");

    let task_id = Uuid::now_v7().to_string();
    let e1 = Uuid::now_v7().to_string();
    let e2 = Uuid::now_v7().to_string();
    let e3 = Uuid::now_v7().to_string();
    let same_ts = "2026-12-09T10:00:00.000Z";

    conn.execute(
        "INSERT INTO task_executions (
            id, source, title, status, priority, rollover_policy, sort_order,
            created_at, updated_at, version
        ) VALUES (?1, 'manual', 'Historical task', 'todo', 'medium', 'carry_forward', 0, ?2, ?2, 1)",
        params![task_id, same_ts],
    )
    .unwrap();

    for (eid, etype) in [(&e1, "created"), (&e2, "updated"), (&e3, "rescheduled")] {
        conn.execute(
            "INSERT INTO task_events (id, task_execution_id, event_type, occurred_at, device_id)
             VALUES (?1, ?2, ?3, ?4, 'dev-1')",
            params![eid, task_id, etype, same_ts],
        )
        .unwrap();
    }

    // Upgrade from 0008 -> 0009.
    migrations().to_version(&mut conn, 9).expect("migrate to 0009");

    let user_version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_version, 9);

    // Exact historical tie-breaker ordering preserved.
    let listed = task_event_repo::list_for_task(&conn, &task_id).expect("list events");
    let listed_ids: Vec<&str> = listed.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(listed_ids, vec![e1.as_str(), e2.as_str(), e3.as_str()]);

    // Index exists.
    let idx_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_task_events_task_time'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(idx_count, 1);

    // New audit event types accepted.
    for (eid, etype) in [
        (Uuid::now_v7().to_string(), "manual_time_updated"),
        (Uuid::now_v7().to_string(), "manual_time_deleted"),
    ] {
        conn.execute(
            "INSERT INTO task_events (id, task_execution_id, event_type, occurred_at, device_id)
             VALUES (?1, ?2, ?3, ?4, 'dev-1')",
            params![eid, task_id, etype, same_ts],
        )
        .expect("new manual audit event types must be accepted");
    }

    // Immutability triggers remain active.
    assert!(
        conn.execute(
            "UPDATE task_events SET event_type = 'updated' WHERE id = ?1",
            params![e1]
        )
        .is_err()
    );
    assert!(
        conn.execute("DELETE FROM task_events WHERE id = ?1", params![e1])
            .is_err()
    );

    // ON DELETE RESTRICT FK remains active.
    assert!(
        conn.execute("DELETE FROM task_executions WHERE id = ?1", params![task_id])
            .is_err()
    );
}

#[test]
fn migration_0009_rollback_on_failure_leaves_0008_intact() {
    let dir = TempDirGuard::new("m3_mig_0009_rollback");
    let mut conn = Connection::open(dir.db_path()).expect("open raw sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();

    migrations().to_version(&mut conn, 8).expect("migrate to 8");

    let task_id = Uuid::now_v7().to_string();
    let e1 = Uuid::now_v7().to_string();
    let e2 = Uuid::now_v7().to_string();
    let same_ts = "2026-12-09T10:00:00.000Z";

    conn.execute(
        "INSERT INTO task_executions (
            id, source, title, status, priority, rollover_policy, sort_order,
            created_at, updated_at, version
        ) VALUES (?1, 'manual', 'Rollback task', 'todo', 'medium', 'carry_forward', 0, ?2, ?2, 1)",
        params![task_id, same_ts],
    )
    .unwrap();

    for (eid, etype) in [(&e1, "created"), (&e2, "updated")] {
        conn.execute(
            "INSERT INTO task_events (id, task_execution_id, event_type, occurred_at, device_id)
             VALUES (?1, ?2, ?3, ?4, 'dev-1')",
            params![eid, task_id, etype, same_ts],
        )
        .unwrap();
    }

    // Complete 0001-0008 sequence plus a 0009 script that fails after the rebuild statements.
    let failing_0009 = concat!(
        include_str!("../migrations/0009_task_events_manual_time_audit.sql"),
        "\nINSERT INTO nonexistent_rollback_table VALUES (1);"
    );
    let failing_slice = [
        M::up(include_str!("../migrations/0001_core_settings.sql")),
        M::up(include_str!("../migrations/0002_organization.sql")),
        M::up(include_str!("../migrations/0003_plans.sql")),
        M::up(include_str!("../migrations/0004_tasks_and_recurrence.sql")),
        M::up(include_str!("../migrations/0005_habits_calendar_inbox.sql")),
        M::up(include_str!("../migrations/0006_reviews_audit_sync.sql")),
        M::up(include_str!("../migrations/0007_immutable_task_events.sql")),
        M::up(include_str!(
            "../migrations/0008_inbox_fields_and_immutable_activity_events.sql"
        )),
        M::up(failing_0009),
    ];
    let failing_migrations = Migrations::from_slice(&failing_slice);

    assert!(failing_migrations.to_latest(&mut conn).is_err());

    // Remains at version 8.
    let user_version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_version, 8);

    // Historical events and rowid order remain unchanged.
    let listed = task_event_repo::list_for_task(&conn, &task_id).expect("list events");
    let listed_ids: Vec<&str> = listed.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(listed_ids, vec![e1.as_str(), e2.as_str()]);

    // Index and immutability triggers still exist and function.
    let idx_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_task_events_task_time'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(idx_count, 1);
    assert!(
        conn.execute(
            "UPDATE task_events SET event_type = 'updated' WHERE id = ?1",
            params![e1]
        )
        .is_err()
    );
    assert!(
        conn.execute("DELETE FROM task_events WHERE id = ?1", params![e1])
            .is_err()
    );

    // New event types were not partially enabled.
    assert!(
        conn.execute(
            "INSERT INTO task_events (id, task_execution_id, event_type, occurred_at, device_id)
             VALUES (?1, ?2, 'manual_time_updated', ?3, 'dev-1')",
            params![Uuid::now_v7().to_string(), task_id, same_ts]
        )
        .is_err()
    );
}

#[test]
fn timer_start_stop_recovery_and_already_running_rejection() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, clock, task_service, timer_service) = setup_services("m3_start_stop", t0);

    let t1_id = create_manual_task(&task_service, "Write Rust code");
    let t2_id = create_manual_task(&task_service, "Review PR");

    let started = timer_service
        .start_timer(&t1_id, Some("Deep focus".to_string()))
        .expect("start timer");
    assert!(started.task_status_changed);
    assert_eq!(started.active_timer.task_status, TaskStatus::InProgress);
    assert_eq!(started.active_timer.accumulated_closed_seconds, 0);

    // Reject starting a second timer globally.
    let err = timer_service.start_timer(&t2_id, None).unwrap_err();
    assert_eq!(err.code(), ErrorCode::TimerAlreadyRunning);

    // Recover active timer state.
    clock.advance(Duration::seconds(90));
    let recovered = timer_service
        .get_active_timer()
        .expect("get active")
        .expect("active present");
    assert_eq!(recovered.time_log.task_execution_id, t1_id);
    assert_eq!(recovered.server_now_utc, "2026-12-09T10:01:30.000Z");

    // Stop timer.
    let stopped = timer_service
        .stop_active_timer(None)
        .expect("stop active timer");
    assert_eq!(stopped.duration_seconds, Some(90));
    assert_eq!(stopped.end_at.as_deref(), Some("2026-12-09T10:01:30.000Z"));
    assert_eq!(stopped.note.as_deref(), Some("Deep focus"));

    // Task stays InProgress (stopping does not auto-complete).
    let task_after = task_service.get_task(&t1_id).unwrap();
    assert_eq!(task_after.status, TaskStatus::InProgress);

    let summary = timer_service.get_task_time_summary(&t1_id).unwrap();
    assert_eq!(summary.accumulated_closed_seconds, 90);
    assert!(summary.active_timer.is_none());
    assert_eq!(summary.logs.len(), 1);
}

#[test]
fn switch_timer_is_atomic_and_rolls_back_on_invalid_target() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, clock, task_service, timer_service) = setup_services("m3_switch", t0);

    let t1_id = create_manual_task(&task_service, "Task 1");
    let t2_id = create_manual_task(&task_service, "Task 2");
    let done_id = create_manual_task(&task_service, "Done task");
    task_service
        .set_task_status(&done_id, TaskStatus::Done)
        .unwrap();

    timer_service.start_timer(&t1_id, None).unwrap();
    clock.advance(Duration::seconds(120));

    // Switching to a done task must roll back the stop of t1!
    let err = timer_service.switch_timer(&done_id, None).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidTransition);
    let still_active = timer_service.get_active_timer().unwrap().unwrap();
    assert_eq!(still_active.time_log.task_execution_id, t1_id);

    // Valid switch stops t1 and starts t2 at the exact same instant.
    clock.advance(Duration::seconds(30));
    let switched = timer_service
        .switch_timer(&t2_id, Some("Paused t1".to_string()))
        .expect("switch timer");
    let stopped_t1 = switched.stopped_log.expect("t1 stopped");
    assert_eq!(stopped_t1.duration_seconds, Some(150));
    assert_eq!(
        stopped_t1.end_at.as_deref(),
        Some(switched.active_timer.time_log.start_at.as_str())
    );
    assert_eq!(switched.active_timer.time_log.task_execution_id, t2_id);
    assert!(switched.task_status_changed);
}

#[test]
fn backward_clock_stop_clamps_to_zero_and_does_not_block_start_or_switch() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, clock, task_service, timer_service) = setup_services("m3_backward_clock", t0);

    let t1_id = create_manual_task(&task_service, "Task 1");
    let t2_id = create_manual_task(&task_service, "Task 2");
    let t3_id = create_manual_task(&task_service, "Task 3");

    timer_service.start_timer(&t1_id, None).unwrap();

    // Jump clock backward 5 minutes before t1 start.
    clock.set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 55, 0).unwrap());
    let stopped = timer_service.stop_active_timer(None).unwrap();
    assert_eq!(stopped.start_at, "2026-12-09T10:00:00.000Z");
    assert_eq!(stopped.end_at.as_deref(), Some("2026-12-09T10:00:00.000Z"));
    assert_eq!(stopped.duration_seconds, Some(0));

    // Starting t2 while clock is still 09:55:00Z must succeed.
    let started_t2 = timer_service.start_timer(&t2_id, None).unwrap();
    assert_eq!(
        started_t2.active_timer.time_log.start_at,
        "2026-12-09T09:55:00.000Z"
    );

    // Jump backward again to 09:50:00Z and switch directly to t3.
    clock.set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 50, 0).unwrap());
    let switched = timer_service.switch_timer(&t3_id, None).unwrap();
    let stopped_t2 = switched.stopped_log.unwrap();
    assert_eq!(stopped_t2.duration_seconds, Some(0));
    assert_eq!(
        switched.active_timer.time_log.start_at,
        "2026-12-09T09:50:00.000Z"
    );
}

#[test]
fn timer_supports_manual_recurring_and_plan_executions_without_weakening_manual_crud() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, db, clock, task_service, timer_service) = setup_services("m3_sources", t0);

    let recurring_id = Uuid::now_v7().to_string();
    let plan_id = Uuid::now_v7().to_string();
    let missed_id = Uuid::now_v7().to_string();
    let now_iso = "2026-12-09T10:00:00.000Z";

    seed_non_manual_execution(
        &db,
        &recurring_id,
        TaskSource::Recurring,
        TaskStatus::Todo,
        now_iso,
    );
    seed_non_manual_execution(&db, &plan_id, TaskSource::Plan, TaskStatus::Todo, now_iso);
    seed_non_manual_execution(
        &db,
        &missed_id,
        TaskSource::Recurring,
        TaskStatus::Missed,
        now_iso,
    );

    // Start on recurring execution transitions todo -> in_progress.
    let r_start = timer_service.start_timer(&recurring_id, None).unwrap();
    assert!(r_start.task_status_changed);
    assert_eq!(r_start.active_timer.task_source, TaskSource::Recurring);
    assert_eq!(r_start.active_timer.task_status, TaskStatus::InProgress);

    clock.advance(Duration::seconds(45));
    timer_service.stop_active_timer(None).unwrap();

    // Start on plan execution transitions todo -> in_progress.
    let p_start = timer_service.start_timer(&plan_id, None).unwrap();
    assert!(p_start.task_status_changed);
    assert_eq!(p_start.active_timer.task_source, TaskSource::Plan);
    assert_eq!(p_start.active_timer.task_status, TaskStatus::InProgress);
    clock.advance(Duration::seconds(15));
    timer_service.stop_active_timer(None).unwrap();

    // Terminal recurring status (missed) is rejected.
    let missed_err = timer_service.start_timer(&missed_id, None).unwrap_err();
    assert_eq!(missed_err.code(), ErrorCode::InvalidTransition);

    // M2 manual-only CRUD remains enforced on recurring/plan executions.
    let crud_err = task_service
        .update_task(UpdateTaskInput {
            id: recurring_id,
            title: Some("Nope".to_string()),
            description: None,
            priority: None,
            scheduled_date: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            rollover_policy: None,
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(crud_err.code(), ErrorCode::Validation);
}

#[test]
fn task_completion_cancellation_and_deletion_auto_stop_timer_atomically() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, clock, task_service, timer_service) = setup_services("m3_auto_stop", t0);

    let t1_id = create_manual_task(&task_service, "Complete me");
    let t2_id = create_manual_task(&task_service, "Cancel me");
    let t3_id = create_manual_task(&task_service, "Delete me");

    // 1. Complete stops timer.
    timer_service.start_timer(&t1_id, None).unwrap();
    clock.advance(Duration::seconds(60));
    let (done_task, stopped_timer) = task_service
        .set_task_status_with_timer_info(&t1_id, TaskStatus::Done)
        .unwrap();
    assert_eq!(done_task.status, TaskStatus::Done);
    assert!(stopped_timer);
    assert!(timer_service.get_active_timer().unwrap().is_none());
    assert_eq!(
        timer_service
            .get_task_time_summary(&t1_id)
            .unwrap()
            .accumulated_closed_seconds,
        60
    );

    // 2. Cancel stops timer.
    timer_service.start_timer(&t2_id, None).unwrap();
    clock.advance(Duration::seconds(30));
    let (cancelled_task, stopped_timer) = task_service
        .set_task_status_with_timer_info(&t2_id, TaskStatus::Cancelled)
        .unwrap();
    assert_eq!(cancelled_task.status, TaskStatus::Cancelled);
    assert!(stopped_timer);
    assert!(timer_service.get_active_timer().unwrap().is_none());

    // 3. Soft-delete stops timer.
    timer_service.start_timer(&t3_id, None).unwrap();
    clock.advance(Duration::seconds(20));
    let stopped_on_delete = task_service.delete_task_with_timer_info(&t3_id).unwrap();
    assert!(stopped_on_delete);
    assert!(timer_service.get_active_timer().unwrap().is_none());

    let events = task_service.list_task_events(&t3_id).unwrap();
    assert!(
        events
            .iter()
            .any(|e| e.event_type == TaskEventType::TimerStopped)
    );
    assert!(
        events
            .iter()
            .any(|e| e.event_type == TaskEventType::Deleted)
    );
}

#[test]
fn manual_time_logs_crud_validation_overlap_and_audit() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap();
    let (_dir, _db, _clock, task_service, timer_service) = setup_services("m3_manual_logs", t0);

    let t1_id = create_manual_task(&task_service, "Manual logs task");
    let t2_id = create_manual_task(&task_service, "Second task");

    // 999 ms rejected.
    let err_999 = timer_service
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t1_id.clone(),
            start_at: "2026-12-09T10:00:00.000Z".to_string(),
            end_at: "2026-12-09T10:00:00.999Z".to_string(),
            note: None,
        })
        .unwrap_err();
    assert_eq!(err_999.code(), ErrorCode::Validation);

    // 1,000 ms with different UTC offset normalized & accepted.
    let created = timer_service
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t1_id.clone(),
            start_at: "2026-12-09T15:00:00+05:30".to_string(), // 09:30:00.000Z
            end_at: "2026-12-09T09:30:01.000Z".to_string(),
            note: Some("  First manual entry  ".to_string()),
        })
        .expect("create 1000ms log");
    assert_eq!(created.entry_type, TimeLogEntryType::Manual);
    assert_eq!(created.start_at, "2026-12-09T09:30:00.000Z");
    assert_eq!(created.end_at.as_deref(), Some("2026-12-09T09:30:01.000Z"));
    assert_eq!(created.duration_seconds, Some(1));
    assert_eq!(created.note.as_deref(), Some("First manual entry"));

    // Adjacent [09:30:01, 09:35:00) allowed; overlapping [09:30:00.5, 09:31:00) rejected.
    let overlap_err = timer_service
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t2_id.clone(),
            start_at: "2026-12-09T15:00:00.500+05:30".to_string(), // 09:30:00.500Z
            end_at: "2026-12-09T09:31:00.000Z".to_string(),
            note: None,
        })
        .unwrap_err();
    assert_eq!(overlap_err.code(), ErrorCode::TimeOverlap);

    // Update rejecting 999 ms leaves existing record unchanged.
    let update_999_err = timer_service
        .update_manual_time_log(UpdateManualTimeLogInput {
            id: created.id.clone(),
            expected_version: created.version,
            start_at: Some("2026-12-09T09:30:00.000Z".to_string()),
            end_at: Some("2026-12-09T09:30:00.999Z".to_string()),
            note: None,
        })
        .unwrap_err();
    assert_eq!(update_999_err.code(), ErrorCode::Validation);

    // Valid update (self-excluded overlap) succeeds and increments version.
    let updated = timer_service
        .update_manual_time_log(UpdateManualTimeLogInput {
            id: created.id.clone(),
            expected_version: created.version,
            start_at: Some("2026-12-09T09:30:00.000Z".to_string()),
            end_at: Some("2026-12-09T09:30:05.000Z".to_string()),
            note: Some(Some("Updated".to_string())),
        })
        .expect("update manual log");
    assert_eq!(updated.version, 2);
    assert_eq!(updated.duration_seconds, Some(5));

    // Delete soft-deletes and frees the interval.
    timer_service
        .delete_manual_time_log(&updated.id, updated.version)
        .expect("delete manual log");

    timer_service
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t2_id,
            start_at: "2026-12-09T09:30:00.000Z".to_string(),
            end_at: "2026-12-09T09:30:05.000Z".to_string(),
            note: None,
        })
        .expect("freed interval can be logged again");

    let events = task_service.list_task_events(&t1_id).unwrap();
    let event_types: Vec<TaskEventType> = events.iter().map(|e| e.event_type).collect();
    assert!(event_types.contains(&TaskEventType::ManualTimeLogged));
    assert!(event_types.contains(&TaskEventType::ManualTimeUpdated));
    assert!(event_types.contains(&TaskEventType::ManualTimeDeleted));
    assert!(events.iter().all(|e| !e.device_id.is_empty()));
}

#[test]
fn manual_time_log_update_respects_three_state_note_patch_from_ipc_json() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap();
    let (_dir, _db, _clock, task_service, timer_service) = setup_services("m3_note_patch_ipc", t0);

    let t1_id = create_manual_task(&task_service, "Note patch task");
    let created = timer_service
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t1_id,
            start_at: "2026-12-09T10:00:00.000Z".to_string(),
            end_at: "2026-12-09T10:10:00.000Z".to_string(),
            note: Some("Initial note".to_string()),
        })
        .expect("create log");
    assert_eq!(created.note.as_deref(), Some("Initial note"));

    // 1. Omitted `note` preserves existing note.
    let omit_json = serde_json::json!({
        "id": created.id,
        "expectedVersion": created.version,
        "endAt": "2026-12-09T10:15:00.000Z"
    });
    let omit_input: UpdateManualTimeLogInput =
        serde_json::from_value(omit_json).expect("deserialize omitted note");
    assert_eq!(omit_input.note, None);
    let after_omit = timer_service
        .update_manual_time_log(omit_input)
        .expect("update with omitted note");
    assert_eq!(after_omit.note.as_deref(), Some("Initial note"));

    // 2. Explicit `note: "Replaced"` replaces existing note.
    let replace_json = serde_json::json!({
        "id": after_omit.id,
        "expectedVersion": after_omit.version,
        "note": "Replaced"
    });
    let replace_input: UpdateManualTimeLogInput =
        serde_json::from_value(replace_json).expect("deserialize replaced note");
    assert_eq!(replace_input.note, Some(Some("Replaced".to_string())));
    let after_replace = timer_service
        .update_manual_time_log(replace_input)
        .expect("update with replaced note");
    assert_eq!(after_replace.note.as_deref(), Some("Replaced"));

    // 3. Explicit `note: null` clears existing note.
    let clear_json = serde_json::json!({
        "id": after_replace.id,
        "expectedVersion": after_replace.version,
        "note": null
    });
    let clear_input: UpdateManualTimeLogInput =
        serde_json::from_value(clear_json).expect("deserialize null note");
    assert_eq!(clear_input.note, Some(None));
    let after_clear = timer_service
        .update_manual_time_log(clear_input)
        .expect("update with null note");
    assert_eq!(after_clear.note, None);
}

#[test]
fn concurrent_timer_requests_capture_timestamp_inside_transaction() {
    struct SyncClock {
        instants: Vec<DateTime<Utc>>,
        idx: AtomicUsize,
        pause_on_call: usize,
        entered_tx: Mutex<Option<mpsc::Sender<()>>>,
        release_rx: Mutex<Option<mpsc::Receiver<()>>>,
    }

    impl Clock for SyncClock {
        fn now_utc(&self) -> DateTime<Utc> {
            let call_idx = self.idx.fetch_add(1, Ordering::SeqCst);
            if call_idx == self.pause_on_call {
                if let Some(tx) = self.entered_tx.lock().unwrap().take() {
                    tx.send(()).unwrap();
                }
                if let Some(rx) = self.release_rx.lock().unwrap().take() {
                    rx.recv().unwrap();
                }
            }
            self.instants[call_idx.min(self.instants.len() - 1)]
        }
    }

    let t_setup_1 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let t_setup_2 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 1).unwrap();
    let t_exec_b = Utc.with_ymd_and_hms(2026, 12, 9, 10, 5, 0).unwrap();
    let t_exec_a = Utc.with_ymd_and_hms(2026, 12, 9, 10, 6, 0).unwrap();

    let (b_in_tx_tx, b_in_tx_rx) = mpsc::channel();
    let (b_release_tx, b_release_rx) = mpsc::channel();

    let dir = TempDirGuard::new("m3_concurrent_clock");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let sync_clock = Arc::new(SyncClock {
        // Calls 0 & 1: create_task(t1), create_task(t2).
        // Call 2: Request B (start_timer t1) -> pauses inside tx holding DB mutex!
        // Call 3: Request A (switch_timer t2) -> runs after B releases DB mutex!
        instants: vec![t_setup_1, t_setup_2, t_exec_b, t_exec_a],
        idx: AtomicUsize::new(0),
        pause_on_call: 2,
        entered_tx: Mutex::new(Some(b_in_tx_tx)),
        release_rx: Mutex::new(Some(b_release_rx)),
    });
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);

    let task_service = TaskService::new(Arc::clone(&db), sync_clock.clone(), Arc::clone(&ids));
    let timer_service = Arc::new(TimerService::new(Arc::clone(&db), sync_clock.clone(), ids));

    let t1_id = create_manual_task(&task_service, "Concurrent task 1");
    let t2_id = create_manual_task(&task_service, "Concurrent task 2");
    assert_eq!(sync_clock.idx.load(Ordering::SeqCst), 2);

    // 1. Initiate Request A (switch_timer -> t2) FIRST, parked before entering DB tx.
    let (a_started_tx, a_started_rx) = mpsc::channel();
    let (a_proceed_tx, a_proceed_rx) = mpsc::channel();
    let timer_a = Arc::clone(&timer_service);
    let t2_a = t2_id.clone();
    let req_a_handle = thread::spawn(move || {
        a_started_tx.send(()).unwrap();
        a_proceed_rx.recv().unwrap();
        timer_a.switch_timer(&t2_a, None)
    });
    a_started_rx.recv().unwrap(); // Confirm Request A has started.
    assert_eq!(sync_clock.idx.load(Ordering::SeqCst), 2);

    // 2. Initiate Request B (start_timer -> t1) SECOND, and let it acquire DB tx FIRST.
    let timer_b = Arc::clone(&timer_service);
    let t1_b = t1_id.clone();
    let req_b_handle = thread::spawn(move || timer_b.start_timer(&t1_b, None));

    // Wait until Request B is confirmed inside its transaction holding the DB mutex.
    b_in_tx_rx.recv().unwrap();
    assert_eq!(sync_clock.idx.load(Ordering::SeqCst), 3);

    // 3. Release Request A while Request B still holds the DB mutex: Request A must wait
    //    for the DB lock and must NOT call the clock before acquiring the lock.
    a_proceed_tx.send(()).unwrap();
    assert_eq!(sync_clock.idx.load(Ordering::SeqCst), 3);

    // 4. Allow Request B to finish committing at t_exec_b (10:05:00Z), releasing the DB mutex
    //    so Request A acquires the lock second and captures t_exec_a (10:06:00Z).
    b_release_tx.send(()).unwrap();

    let started_b = req_b_handle.join().unwrap().expect("Request B succeeds first");
    let switched_a = req_a_handle.join().unwrap().expect("Request A succeeds second");

    assert_eq!(sync_clock.idx.load(Ordering::SeqCst), 4);
    assert_eq!(
        started_b.active_timer.time_log.start_at,
        "2026-12-09T10:05:00.000Z"
    );

    let stopped_t1 = switched_a.stopped_log.expect("Request A stopped Request B's timer");
    assert_eq!(stopped_t1.start_at, "2026-12-09T10:05:00.000Z");
    assert_eq!(stopped_t1.end_at.as_deref(), Some("2026-12-09T10:06:00.000Z"));
    assert_eq!(stopped_t1.duration_seconds, Some(60));
    assert_eq!(
        switched_a.active_timer.time_log.start_at,
        "2026-12-09T10:06:00.000Z"
    );
    assert!(switched_a.active_timer.time_log.start_at >= stopped_t1.end_at.unwrap());

    let t1_events = task_service.list_task_events(&t1_id).unwrap();
    let t1_timer_times: Vec<&str> = t1_events
        .iter()
        .filter(|e| {
            matches!(
                e.event_type,
                TaskEventType::TimerStarted | TaskEventType::TimerStopped
            )
        })
        .map(|e| e.occurred_at.as_str())
        .collect();
    assert_eq!(
        t1_timer_times,
        vec!["2026-12-09T10:05:00.000Z", "2026-12-09T10:06:00.000Z"]
    );
}

use std::path::PathBuf;
use std::sync::{Arc, Barrier, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::params;
use uuid::Uuid;

use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::ErrorCode;
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::rollover::{CarryDismissedPayload, CarryOverSnapshot, apply_carry_forward};
use morrow_lib::domain::settings::{RolloverPolicy, UpdateSettingsInput};
use morrow_lib::domain::task::{
    CreateTaskInput, RescheduleTaskInput, TaskEvent, TaskEventType, TaskStatus,
};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::error_map::map_sqlite_error;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::sqlite_repos::{task_event_repo, task_repo};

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
        self.path.join("morrow_rollover_test.sqlite")
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
struct SteppingClock {
    now: Mutex<DateTime<Utc>>,
}

impl SteppingClock {
    fn new(initial: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(initial),
        }
    }

    fn set(&self, next: DateTime<Utc>) {
        *self.now.lock().expect("clock lock") = next;
    }
}

impl Clock for SteppingClock {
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
    Arc<SteppingClock>,
    SettingsService,
    TaskService,
    RolloverService,
) {
    let dir = TempDirGuard::new(prefix);
    let db = Arc::new(Database::open_with_timezone_detector(dir.db_path(), || {
        Some("UTC".into())
    })
    .expect("open test db"));
    let clock = Arc::new(SteppingClock::new(initial_utc));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    let settings = SettingsService::new(Arc::clone(&db), clock.clone());
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let rollover = RolloverService::new(Arc::clone(&db), clock.clone(), ids);
    (dir, db, clock, settings, tasks, rollover)
}

#[test]
fn logical_day_boundary_default_0400_and_custom_day_start_control_rollover() {
    // Asia/Karachi is UTC+05:00 year-round.
    // 2026-05-09 22:59:00Z == 2026-05-10 03:59:00+05:00 -> logical today = 2026-05-09.
    let (_dir, _db, clock, settings, tasks, rollover) = setup_services(
        "g2b_day_start",
        Utc.with_ymd_and_hms(2026, 5, 9, 22, 59, 0).unwrap(),
    );
    settings
        .update_settings(UpdateSettingsInput {
            timezone: Some("Asia/Karachi".into()),
            day_start_time: Some("04:00".into()),
            ..Default::default()
        })
        .expect("configure tz and 04:00");

    let task = tasks
        .create_task(CreateTaskInput {
            title: "Boundary task".into(),
            scheduled_date: Some("2026-05-09".into()),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .expect("create task");

    // 1 minute before 04:00 -> still logical 2026-05-09, so task is NOT overdue.
    let before = rollover.run_rollover().expect("run before 04:00");
    assert_eq!(before.logical_today, "2026-05-09");
    assert!(before.carried_over.is_empty());
    assert_eq!(
        tasks.get_task(&task.id).unwrap().scheduled_date.as_deref(),
        Some("2026-05-09")
    );

    // Cross 04:00 local time (22:59Z -> 23:00Z) -> logical 2026-05-10 -> rolls forward!
    clock.set(Utc.with_ymd_and_hms(2026, 5, 9, 23, 0, 0).unwrap());
    let after = rollover.run_rollover().expect("run at 04:00");
    assert_eq!(after.logical_today, "2026-05-10");
    assert_eq!(after.carried_over.len(), 1);
    assert_eq!(after.carried_over[0].scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(after.carried_over[0].original_date.as_deref(), Some("2026-05-09"));

    // Reconfigure alternative day_start_time = 06:30 in America/New_York (EDT = UTC-04:00).
    settings
        .update_settings(UpdateSettingsInput {
            timezone: Some("America/New_York".into()),
            day_start_time: Some("06:30".into()),
            ..Default::default()
        })
        .expect("configure NY 06:30");

    // 2026-05-11 06:29 EDT == 10:29Z -> still logical 2026-05-10, so task on 2026-05-10 stays!
    clock.set(Utc.with_ymd_and_hms(2026, 5, 11, 10, 29, 0).unwrap());
    let custom_before = rollover.run_rollover().expect("run before 06:30 EDT");
    assert_eq!(custom_before.logical_today, "2026-05-10");
    assert!(custom_before.carried_over.is_empty());

    // 2026-05-11 06:30 EDT == 10:30Z -> logical 2026-05-11 -> carries forward!
    clock.set(Utc.with_ymd_and_hms(2026, 5, 11, 10, 30, 0).unwrap());
    let custom_after = rollover.run_rollover().expect("run at 06:30 EDT");
    assert_eq!(custom_after.logical_today, "2026-05-11");
    assert_eq!(custom_after.carried_over.len(), 1);
    assert_eq!(custom_after.carried_over[0].original_date.as_deref(), Some("2026-05-09"));
}

#[test]
fn rollover_policies_dates_global_toggles_and_carry_fields_behave_as_specified() {
    let (_dir, _db, _clock, settings, tasks, rollover) = setup_services(
        "g2b_policies",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );

    // Existing task already scheduled on today (2026-05-10) with sort_order = 0
    let today_task = tasks
        .create_task(CreateTaskInput {
            title: "Already today".into(),
            scheduled_date: Some("2026-05-10".into()),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .unwrap();

    // Future and unscheduled tasks must never move.
    let future_task = tasks
        .create_task(CreateTaskInput {
            title: "Future task".into(),
            scheduled_date: Some("2026-05-12".into()),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .unwrap();
    let unscheduled_task = tasks
        .create_task(CreateTaskInput {
            title: "Unscheduled task".into(),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .unwrap();

    // Overdue tasks across all 3 policies, including timed slots.
    let overdue_cf = tasks
        .create_task(CreateTaskInput {
            title: "Overdue carry".into(),
            scheduled_date: Some("2026-05-08".into()),
            planned_start: Some("09:00".into()),
            planned_end: Some("10:00".into()),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .unwrap();
    let overdue_ask = tasks
        .create_task(CreateTaskInput {
            title: "Overdue ask".into(),
            scheduled_date: Some("2026-05-08".into()),
            planned_start: Some("11:00".into()),
            planned_end: Some("12:00".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();
    let overdue_never = tasks
        .create_task(CreateTaskInput {
            title: "Overdue never".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Never),
            ..Default::default()
        })
        .unwrap();

    // auto_rollover_enabled = false skips automatic carry_forward moves while surfacing ask prompts.
    settings
        .update_settings(UpdateSettingsInput {
            auto_rollover_enabled: Some(false),
            ..Default::default()
        })
        .unwrap();
    let disabled = rollover.run_rollover().unwrap();
    assert!(!disabled.auto_rollover_enabled);
    assert!(disabled.carried_over.is_empty());
    assert_eq!(disabled.pending_asks.len(), 1);
    assert_eq!(disabled.pending_asks[0].id, overdue_ask.id);
    assert_eq!(rollover.list_pending_rollover_tasks().unwrap().len(), 1);
    assert_eq!(
        tasks.get_task(&overdue_cf.id).unwrap().scheduled_date.as_deref(),
        Some("2026-05-08")
    );

    // Re-enable auto_rollover_enabled and turn on ask_before_carry_forward: both carry_forward
    // and ask surface as pending_asks; neither carries silently; never stays ignored.
    settings
        .update_settings(UpdateSettingsInput {
            auto_rollover_enabled: Some(true),
            ask_before_carry_forward: Some(true),
            ..Default::default()
        })
        .unwrap();
    let ask_mode = rollover.run_rollover().unwrap();
    assert!(ask_mode.auto_rollover_enabled);
    assert!(ask_mode.carried_over.is_empty());
    assert_eq!(ask_mode.pending_asks.len(), 2);
    let pending_ids: Vec<&str> = ask_mode.pending_asks.iter().map(|t| t.id.as_str()).collect();
    assert!(pending_ids.contains(&overdue_cf.id.as_str()));
    assert!(pending_ids.contains(&overdue_ask.id.as_str()));

    // Disable ask_before_carry_forward: overdue_cf moves automatically, overdue_ask prompts,
    // overdue_never/today/future/unscheduled remain on their dates.
    settings
        .update_settings(UpdateSettingsInput {
            ask_before_carry_forward: Some(false),
            ..Default::default()
        })
        .unwrap();
    let summary = rollover.run_rollover().unwrap();
    assert_eq!(summary.carried_over.len(), 1);
    let moved = &summary.carried_over[0];
    assert_eq!(moved.id, overdue_cf.id);
    assert_eq!(moved.scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(moved.original_date.as_deref(), Some("2026-05-08"));
    assert_eq!(moved.planned_start, None);
    assert_eq!(moved.planned_end, None);
    assert_eq!(moved.sort_order, 1); // appended after today_task (0)
    assert_eq!(moved.version, 2);

    assert_eq!(summary.pending_asks.len(), 1);
    assert_eq!(summary.pending_asks[0].id, overdue_ask.id);
    assert_eq!(rollover.list_pending_rollover_tasks().unwrap().len(), 1);

    // Check CarriedOver audit event snapshot
    let cf_events = tasks.list_task_events(&overdue_cf.id).unwrap();
    assert_eq!(cf_events.len(), 2);
    assert_eq!(cf_events[1].event_type, TaskEventType::CarriedOver);
    let old_snap: CarryOverSnapshot =
        serde_json::from_str(cf_events[1].old_value.as_deref().unwrap()).unwrap();
    let new_snap: CarryOverSnapshot =
        serde_json::from_str(cf_events[1].new_value.as_deref().unwrap()).unwrap();
    assert_eq!(old_snap.scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(old_snap.planned_start.as_deref(), Some("09:00"));
    assert_eq!(new_snap.scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(new_snap.planned_start, None);

    // Unmoved tasks remain untouched
    assert_eq!(tasks.get_task(&today_task.id).unwrap().version, 1);
    assert_eq!(tasks.get_task(&overdue_never.id).unwrap().scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(tasks.get_task(&overdue_never.id).unwrap().version, 1);
    assert_eq!(tasks.get_task(&future_task.id).unwrap().scheduled_date.as_deref(), Some("2026-05-12"));
    assert_eq!(tasks.get_task(&unscheduled_task.id).unwrap().scheduled_date, None);
}

#[test]
fn ask_confirm_and_carry_dismissed_scope_work_across_dates_and_reschedules() {
    let (_dir, _db, clock, _settings, tasks, rollover) = setup_services(
        "g2b_ask_dismiss",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );

    let ask_confirm = tasks
        .create_task(CreateTaskInput {
            title: "Ask confirm".into(),
            scheduled_date: Some("2026-05-08".into()),
            planned_start: Some("14:00".into()),
            planned_end: Some("15:00".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();
    let ask_dismiss = tasks
        .create_task(CreateTaskInput {
            title: "Ask dismiss".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();

    // Dismiss ask_dismiss on 2026-05-10
    let dismissed = rollover
        .dismiss_task_rollover(vec![ask_dismiss.id.clone()])
        .expect("dismiss ask");
    assert_eq!(dismissed.len(), 1);
    // Repeated dismiss on same overdue date is idempotent (no new dismissal/event)
    let dismissed_again = rollover
        .dismiss_task_rollover(vec![ask_dismiss.id.clone()])
        .expect("idempotent repeat dismiss");
    assert!(dismissed_again.is_empty());

    let dismiss_events = tasks.list_task_events(&ask_dismiss.id).unwrap();
    assert_eq!(dismiss_events.len(), 2);
    assert_eq!(dismiss_events[1].event_type, TaskEventType::CarryDismissed);
    let payload: CarryDismissedPayload =
        serde_json::from_str(dismiss_events[1].new_value.as_deref().unwrap()).unwrap();
    assert_eq!(payload.overdue_date, "2026-05-08");
    assert_eq!(payload.dismissed_on_logical_date, "2026-05-10");

    // Dismissed task stays on 2026-05-08 and is excluded from pending asks now AND next day.
    assert_eq!(
        tasks.get_task(&ask_dismiss.id).unwrap().scheduled_date.as_deref(),
        Some("2026-05-08")
    );
    let pending = rollover.list_pending_rollover_tasks().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, ask_confirm.id);

    // Confirming an already-dismissed task fails cleanly with Validation.
    let confirm_dismissed_err = rollover
        .confirm_task_rollover(vec![ask_dismiss.id.clone()])
        .unwrap_err();
    assert_eq!(confirm_dismissed_err.code(), ErrorCode::Validation);

    // Confirm ask_confirm moves it to 2026-05-10 and clears planned times.
    let confirmed = rollover
        .confirm_task_rollover(vec![ask_confirm.id.clone()])
        .expect("confirm ask");
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(confirmed[0].original_date.as_deref(), Some("2026-05-08"));
    assert_eq!(confirmed[0].planned_start, None);
    assert_eq!(confirmed[0].planned_end, None);
    tasks.set_task_status(&ask_confirm.id, TaskStatus::Done).unwrap();

    // Advance to 2026-05-11: ask_dismiss (still on 2026-05-08) remains suppressed!
    clock.set(Utc.with_ymd_and_hms(2026, 5, 11, 10, 0, 0).unwrap());
    let next_day_summary = rollover.run_rollover().unwrap();
    assert!(
        !next_day_summary
            .pending_asks
            .iter()
            .any(|t| t.id == ask_dismiss.id)
    );

    // Manually reschedule ask_dismiss to 2026-05-11, then advance to 2026-05-12:
    // the new overdue date 2026-05-11 IS NOT covered by 2026-05-08's dismissal, so it prompts again!
    tasks
        .reschedule_task(RescheduleTaskInput {
            id: ask_dismiss.id.clone(),
            scheduled_date: Some(Some("2026-05-11".into())),
            ..Default::default()
        })
        .unwrap();
    clock.set(Utc.with_ymd_and_hms(2026, 5, 12, 10, 0, 0).unwrap());
    let after_reschedule = rollover.run_rollover().unwrap();
    assert_eq!(after_reschedule.pending_asks.len(), 1);
    assert_eq!(after_reschedule.pending_asks[0].id, ask_dismiss.id);
}

#[test]
fn repeated_same_day_and_consecutive_days_are_idempotent_and_preserve_original_date() {
    let (_dir, _db, clock, _settings, tasks, rollover) = setup_services(
        "g2b_idempotency",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );

    let t = tasks
        .create_task(CreateTaskInput {
            title: "Keep rolling".into(),
            scheduled_date: Some("2026-05-08".into()),
            ..Default::default()
        })
        .unwrap();

    // Run 3 times on 2026-05-10 -> only 1 move, 1 CarriedOver event, version = 2.
    let r1 = rollover.run_rollover().unwrap();
    let r2 = rollover.run_rollover().unwrap();
    let r3 = rollover.run_rollover().unwrap();
    assert_eq!(r1.carried_over.len(), 1);
    assert!(r2.carried_over.is_empty());
    assert!(r3.carried_over.is_empty());

    let after_day1 = tasks.get_task(&t.id).unwrap();
    assert_eq!(after_day1.scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(after_day1.original_date.as_deref(), Some("2026-05-08"));
    assert_eq!(after_day1.version, 2);
    assert_eq!(tasks.list_task_events(&t.id).unwrap().len(), 2);

    // Consecutive logical day 2026-05-11 -> rolls once more, still preserving original_date = 2026-05-08.
    clock.set(Utc.with_ymd_and_hms(2026, 5, 11, 10, 0, 0).unwrap());
    let day2 = rollover.run_rollover().unwrap();
    let day2_repeat = rollover.run_rollover().unwrap();
    assert_eq!(day2.carried_over.len(), 1);
    assert!(day2_repeat.carried_over.is_empty());

    let after_day2 = tasks.get_task(&t.id).unwrap();
    assert_eq!(after_day2.scheduled_date.as_deref(), Some("2026-05-11"));
    assert_eq!(after_day2.original_date.as_deref(), Some("2026-05-08"));
    assert_eq!(after_day2.version, 3);
    let events = tasks.list_task_events(&t.id).unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[1].event_type, TaskEventType::CarriedOver);
    assert_eq!(events[2].event_type, TaskEventType::CarriedOver);
}

#[test]
fn completed_cancelled_deleted_recurring_plan_and_habits_are_isolated_from_rollover() {
    let (_dir, db, clock, _settings, tasks, rollover) = setup_services(
        "g2b_isolation",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );
    let now = clock.now_utc_iso();

    let done_task = tasks
        .create_task(CreateTaskInput {
            title: "Done overdue".into(),
            scheduled_date: Some("2026-05-08".into()),
            ..Default::default()
        })
        .unwrap();
    tasks.set_task_status(&done_task.id, TaskStatus::Done).unwrap();

    let cancelled_task = tasks
        .create_task(CreateTaskInput {
            title: "Cancelled overdue".into(),
            scheduled_date: Some("2026-05-08".into()),
            ..Default::default()
        })
        .unwrap();
    tasks
        .set_task_status(&cancelled_task.id, TaskStatus::Cancelled)
        .unwrap();

    let deleted_task = tasks
        .create_task(CreateTaskInput {
            title: "Deleted overdue".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();
    tasks.delete_task(&deleted_task.id).unwrap();

    let rec_exec_id = Uuid::now_v7().to_string();
    let plan_exec_id = Uuid::now_v7().to_string();
    let habit_id = Uuid::now_v7().to_string();
    let habit_log_id = Uuid::now_v7().to_string();

    db.transaction(|tx| {
        let rec_task_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
             VALUES (?1, 'Daily Walk', ?2, ?2)",
            params![rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, scheduled_date, original_date,
                rollover_policy, sort_order, recurring_task_id, created_at, updated_at, version
             ) VALUES (
                ?1, 'recurring', 'Daily Walk', 'todo', 'medium', '2026-05-08', '2026-05-08',
                'never', 0, ?2, ?3, ?3, 1
             )",
            params![rec_exec_id, rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;

        let plan_id = Uuid::now_v7().to_string();
        let plan_day_id = Uuid::now_v7().to_string();
        let plan_task_id = Uuid::now_v7().to_string();
        let enrollment_id = Uuid::now_v7().to_string();
        let session_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO plans (id, title, created_at, updated_at) VALUES (?1, 'Study Plan', ?2, ?2)",
            params![plan_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO plan_days (id, plan_id, day_number, title, created_at, updated_at)
             VALUES (?1, ?2, 1, 'Day 1', ?3, ?3)",
            params![plan_day_id, plan_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO plan_tasks (id, plan_day_id, title, sort_order, created_at, updated_at)
             VALUES (?1, ?2, 'Lesson 1', 0, ?3, ?3)",
            params![plan_task_id, plan_day_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO plan_enrollments (id, plan_id, status, started_at, created_at, updated_at)
             VALUES (?1, ?2, 'active', ?3, ?3, ?3)",
            params![enrollment_id, plan_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-05-08', ?5, ?5)",
            params![session_id, plan_id, enrollment_id, plan_day_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, scheduled_date, original_date,
                rollover_policy, sort_order, plan_task_id, plan_day_session_id,
                snapshot_plan_name, snapshot_day_number, created_at, updated_at, version
             ) VALUES (
                ?1, 'plan', 'Lesson 1', 'todo', 'medium', '2026-05-08', '2026-05-08',
                'carry_forward', 0, ?2, ?3, 'Study Plan', 1, ?4, ?4, 1
             )",
            params![plan_exec_id, plan_task_id, session_id, now],
        )
        .map_err(map_sqlite_error)?;

        tx.execute(
            "INSERT INTO habits (id, name, tracking_type, frequency, start_date, created_at, updated_at)
             VALUES (?1, 'Hydrate', 'boolean', 'daily', '2026-05-01', ?2, ?2)",
            params![habit_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO habit_logs (id, habit_id, log_date, status, created_at, updated_at)
             VALUES (?1, ?2, '2026-05-08', 'completed', ?3, ?3)",
            params![habit_log_id, habit_id, now],
        )
        .map_err(map_sqlite_error)?;

        Ok(())
    })
    .expect("seed ineligible and non-manual records");

    let summary = rollover.run_rollover().unwrap();
    assert!(summary.carried_over.is_empty());
    assert!(summary.pending_asks.is_empty());
    assert!(rollover.list_pending_rollover_tasks().unwrap().is_empty());

    // Confirm/dismiss also refuse recurring, plan, done, cancelled, deleted tasks.
    for ineligible in [
        &done_task.id,
        &cancelled_task.id,
        &deleted_task.id,
        &rec_exec_id,
        &plan_exec_id,
    ] {
        assert!(rollover.confirm_task_rollover(vec![ineligible.clone()]).is_err());
        assert!(rollover.dismiss_task_rollover(vec![ineligible.clone()]).is_err());
    }

    // Verify recurring, plan, and habit log records stayed completely untouched.
    assert_eq!(tasks.get_task(&rec_exec_id).unwrap().scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(tasks.get_task(&rec_exec_id).unwrap().version, 1);
    assert_eq!(tasks.get_task(&plan_exec_id).unwrap().scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(tasks.get_task(&plan_exec_id).unwrap().version, 1);

    let log_date: String = db
        .read(|tx| {
            tx.query_row(
                "SELECT log_date FROM habit_logs WHERE id = ?1",
                params![habit_log_id],
                |r| r.get(0),
            )
            .map_err(map_sqlite_error)
        })
        .unwrap();
    assert_eq!(log_date, "2026-05-08");
}

#[test]
fn rollover_rolls_back_atomically_when_mutation_or_audit_insert_fails() {
    let (_dir, db, clock, _settings, tasks, rollover) = setup_services(
        "g2b_rollback",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );

    let valid_ask = tasks
        .create_task(CreateTaskInput {
            title: "Ask 1".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();
    let invalid_never = tasks
        .create_task(CreateTaskInput {
            title: "Never 2".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Never),
            ..Default::default()
        })
        .unwrap();

    // Batch confirm & batch dismiss reject if any item in the batch is invalid, rolling back all.
    let err = rollover
        .confirm_task_rollover(vec![valid_ask.id.clone(), invalid_never.id.clone()])
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::Validation);
    assert_eq!(tasks.get_task(&valid_ask.id).unwrap().scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(tasks.get_task(&valid_ask.id).unwrap().version, 1);

    let err_dismiss = rollover
        .dismiss_task_rollover(vec![valid_ask.id.clone(), invalid_never.id.clone()])
        .unwrap_err();
    assert_eq!(err_dismiss.code(), ErrorCode::Validation);
    assert_eq!(tasks.list_task_events(&valid_ask.id).unwrap().len(), 1);

    // Direct transaction test: update succeeds, then audit insert fails FK -> task update rolls back!
    let today = chrono::NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
    let updated_candidate = apply_carry_forward(
        valid_ask.clone(),
        today,
        0,
        clock.now_utc_iso(),
    )
    .unwrap();

    let tx_err = db
        .transaction(|tx| {
            task_repo::update_manual(tx, &updated_candidate)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: Uuid::now_v7().to_string(),
                    task_execution_id: "nonexistent-task".into(),
                    event_type: TaskEventType::CarriedOver,
                    old_value: None,
                    new_value: None,
                    occurred_at: clock.now_utc_iso(),
                    device_id: "dev".into(),
                },
            )?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(tx_err.code(), ErrorCode::DbError);

    let after = tasks.get_task(&valid_ask.id).unwrap();
    assert_eq!(after.scheduled_date.as_deref(), Some("2026-05-08"));
    assert_eq!(after.version, 1);
    assert_eq!(tasks.list_task_events(&valid_ask.id).unwrap().len(), 1);
}

#[test]
fn concurrent_run_rollover_calls_move_each_eligible_task_exactly_once() {
    let dir = TempDirGuard::new("g2b_concurrency");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into())).unwrap(),
    );
    let clock = Arc::new(SteppingClock::new(
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    ));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let rollover = Arc::new(RolloverService::new(Arc::clone(&db), clock, ids));

    let mut overdue_ids = Vec::new();
    for idx in 0..5 {
        let t = tasks
            .create_task(CreateTaskInput {
                title: format!("Concurrent overdue {idx}"),
                scheduled_date: Some("2026-05-08".into()),
                ..Default::default()
            })
            .unwrap();
        overdue_ids.push(t.id);
    }

    let threads = 6;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::with_capacity(threads);

    for _ in 0..threads {
        let svc = Arc::clone(&rollover);
        let b = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            b.wait();
            svc.run_rollover().expect("serialized run_rollover succeeds")
        }));
    }

    let mut total_carried = 0usize;
    for handle in handles {
        total_carried += handle.join().expect("thread join").carried_over.len();
    }

    assert_eq!(total_carried, overdue_ids.len());
    for id in overdue_ids {
        let task = tasks.get_task(&id).unwrap();
        assert_eq!(task.scheduled_date.as_deref(), Some("2026-05-10"));
        assert_eq!(task.original_date.as_deref(), Some("2026-05-08"));
        assert_eq!(task.version, 2);

        let events = tasks.list_task_events(&id).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].event_type, TaskEventType::CarriedOver);
    }
}

#[test]
fn disabled_auto_rollover_preserves_ask_prompts_and_allows_explicit_confirmation() {
    let (_dir, _db, _clock, settings, tasks, rollover) = setup_services(
        "g2b_auto_disabled",
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    );

    let cf_task = tasks
        .create_task(CreateTaskInput {
            title: "Overdue carry_forward".into(),
            scheduled_date: Some("2026-05-08".into()),
            planned_start: Some("09:00".into()),
            planned_end: Some("10:00".into()),
            rollover_policy: Some(RolloverPolicy::CarryForward),
            ..Default::default()
        })
        .unwrap();
    let ask_task = tasks
        .create_task(CreateTaskInput {
            title: "Overdue ask".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .unwrap();
    let never_task = tasks
        .create_task(CreateTaskInput {
            title: "Overdue never".into(),
            scheduled_date: Some("2026-05-08".into()),
            rollover_policy: Some(RolloverPolicy::Never),
            ..Default::default()
        })
        .unwrap();

    // 1. auto_rollover_enabled = false, ask_before_carry_forward = false:
    //    - carry_forward tasks do not move automatically
    //    - ask tasks remain visible in pending_asks & list_pending_rollover_tasks
    //    - never tasks remain untouched
    settings
        .update_settings(UpdateSettingsInput {
            auto_rollover_enabled: Some(false),
            ask_before_carry_forward: Some(false),
            ..Default::default()
        })
        .unwrap();

    let s1 = rollover.run_rollover().unwrap();
    let s2 = rollover.run_rollover().unwrap();
    assert!(!s1.auto_rollover_enabled);
    assert!(s1.carried_over.is_empty());
    assert!(s2.carried_over.is_empty());
    assert_eq!(s1.pending_asks.len(), 1);
    assert_eq!(s1.pending_asks[0].id, ask_task.id);
    assert_eq!(s2.pending_asks.len(), 1);
    assert_eq!(rollover.list_pending_rollover_tasks().unwrap().len(), 1);
    assert_eq!(
        tasks.get_task(&cf_task.id).unwrap().scheduled_date.as_deref(),
        Some("2026-05-08")
    );
    assert_eq!(tasks.list_task_events(&cf_task.id).unwrap().len(), 1);
    assert_eq!(tasks.list_task_events(&ask_task.id).unwrap().len(), 1);
    assert_eq!(tasks.list_task_events(&never_task.id).unwrap().len(), 1);

    // 2. auto_rollover_enabled = false, ask_before_carry_forward = true:
    //    - both carry_forward and ask surface as prompts
    //    - repeated calls do not move tasks or create duplicate audit events
    settings
        .update_settings(UpdateSettingsInput {
            ask_before_carry_forward: Some(true),
            ..Default::default()
        })
        .unwrap();

    let p1 = rollover.run_rollover().unwrap();
    let p2 = rollover.run_rollover().unwrap();
    assert!(p1.carried_over.is_empty());
    assert!(p2.carried_over.is_empty());
    assert_eq!(p1.pending_asks.len(), 2);
    assert_eq!(p2.pending_asks.len(), 2);
    assert_eq!(rollover.list_pending_rollover_tasks().unwrap().len(), 2);
    assert_eq!(tasks.list_task_events(&cf_task.id).unwrap().len(), 1);
    assert_eq!(tasks.list_task_events(&ask_task.id).unwrap().len(), 1);

    // Reset ask_before_carry_forward = false before testing explicit confirm on both
    // carry_forward and ask while auto_rollover_enabled remains false.
    settings
        .update_settings(UpdateSettingsInput {
            ask_before_carry_forward: Some(false),
            ..Default::default()
        })
        .unwrap();

    // 3. Explicit confirmation works for both ask and carry_forward when auto rollover is off;
    //    never still remains rejected.
    assert!(
        rollover
            .confirm_task_rollover(vec![never_task.id.clone()])
            .is_err()
    );
    let confirmed = rollover
        .confirm_task_rollover(vec![ask_task.id.clone(), cf_task.id.clone()])
        .expect("explicit confirmation succeeds even when auto_rollover_enabled = false");
    assert_eq!(confirmed.len(), 2);
    assert_eq!(confirmed[0].scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(confirmed[1].scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(confirmed[1].original_date.as_deref(), Some("2026-05-08"));
    assert_eq!(confirmed[1].planned_start, None);
    assert_eq!(confirmed[1].planned_end, None);

    // 4. Subsequent run_rollover calls after confirmation remain idempotent with no duplicates.
    let post = rollover.run_rollover().unwrap();
    assert!(post.carried_over.is_empty());
    assert!(post.pending_asks.is_empty());
    assert_eq!(tasks.list_task_events(&ask_task.id).unwrap().len(), 2);
    assert_eq!(tasks.list_task_events(&cf_task.id).unwrap().len(), 2);
    assert_eq!(
        tasks.get_task(&never_task.id).unwrap().scheduled_date.as_deref(),
        Some("2026-05-08")
    );
    assert_eq!(tasks.list_task_events(&never_task.id).unwrap().len(), 1);
}

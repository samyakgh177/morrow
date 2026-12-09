use std::path::PathBuf;
use std::sync::{Arc, Barrier, Mutex};

use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::params;
use uuid::Uuid;

use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::{AppError, ErrorCode};
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::settings::{Priority, RolloverPolicy, UpdateSettingsInput};
use morrow_lib::domain::task::{
    CreateTaskInput, RescheduleTaskInput, TaskEvent, TaskEventType, TaskExecution, TaskFilter,
    TaskSource, TaskStatus, UpdateTaskInput,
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
        self.path.join("morrow_tasks_test.sqlite")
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

    fn advance(&self, delta: Duration) {
        let mut guard = self.now.lock().expect("clock lock");
        *guard += delta;
    }
}

impl Clock for SteppingClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
}

fn setup_service(
    prefix: &str,
) -> (
    TempDirGuard,
    Arc<Database>,
    Arc<SteppingClock>,
    TaskService,
) {
    let dir = TempDirGuard::new(prefix);
    let db = Arc::new(Database::open(dir.db_path()).expect("open test db"));
    let clock = Arc::new(SteppingClock::new(
        Utc.with_ymd_and_hms(2026, 5, 10, 9, 0, 0).unwrap(),
    ));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    let service = TaskService::new(Arc::clone(&db), clock.clone(), ids);
    (dir, db, clock, service)
}

#[test]
fn create_get_list_update_duplicate_and_reorder_manual_tasks() {
    let (_dir, db, clock, service) = setup_service("g2a_crud");

    // Customize default settings so we verify created tasks inherit them when omitted.
    let settings_service = SettingsService::new(Arc::clone(&db), clock.clone());
    settings_service
        .update_settings(UpdateSettingsInput {
            default_priority: Some(Priority::High),
            default_rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .expect("update settings");

    let created = service
        .create_task(CreateTaskInput {
            title: "  Write Gate 2A tests  ".into(),
            description: Some("Cover CRUD and invariants".into()),
            scheduled_date: Some("2026-05-10".into()),
            planned_start: Some("09:30".into()),
            planned_end: Some("10:30".into()),
            estimated_minutes: Some(60),
            notes: Some("Initial notes".into()),
            ..Default::default()
        })
        .expect("create task");

    assert_eq!(created.title, "Write Gate 2A tests");
    assert_eq!(created.source, TaskSource::Manual);
    assert_eq!(created.status, TaskStatus::Todo);
    assert_eq!(created.priority, Priority::High);
    assert_eq!(created.rollover_policy, RolloverPolicy::Ask);
    assert_eq!(created.scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(created.original_date.as_deref(), Some("2026-05-10"));
    assert_eq!(created.planned_start.as_deref(), Some("09:30"));
    assert_eq!(created.planned_end.as_deref(), Some("10:30"));
    assert_eq!(created.estimated_minutes, Some(60));
    assert_eq!(created.sort_order, 0);
    assert_eq!(created.version, 1);

    let fetched = service.get_task(&created.id).expect("get task");
    assert_eq!(fetched, created);

    // Update some fields, keep others (None), and explicitly clear description/notes (Some(None)).
    clock.advance(Duration::minutes(5));
    let updated = service
        .update_task(UpdateTaskInput {
            id: created.id.clone(),
            title: Some("Write comprehensive Gate 2A tests".into()),
            description: Some(None),
            priority: Some(Priority::Urgent),
            estimated_minutes: Some(Some(90)),
            notes: Some(None),
            rollover_policy: Some(RolloverPolicy::Never),
            ..Default::default()
        })
        .expect("update task");

    assert_eq!(updated.version, 2);
    assert_eq!(updated.title, "Write comprehensive Gate 2A tests");
    assert_eq!(updated.description, None);
    assert_eq!(updated.notes, None);
    assert_eq!(updated.priority, Priority::Urgent);
    assert_eq!(updated.estimated_minutes, Some(90));
    assert_eq!(updated.rollover_policy, RolloverPolicy::Never);
    assert_eq!(updated.scheduled_date.as_deref(), Some("2026-05-10"));
    assert_eq!(updated.original_date.as_deref(), Some("2026-05-10"));

    // Duplicate task creates an independent Todo manual copy at the next sort order.
    let _ = service
        .set_task_status(&updated.id, TaskStatus::Done)
        .expect("mark original done");
    let duplicate = service.duplicate_task(&updated.id).expect("duplicate task");
    assert_ne!(duplicate.id, updated.id);
    assert_eq!(duplicate.title, "Write comprehensive Gate 2A tests");
    assert_eq!(duplicate.status, TaskStatus::Todo);
    assert_eq!(duplicate.completed_at, None);
    assert_eq!(duplicate.sort_order, 1);
    assert_eq!(duplicate.version, 1);

    // Create a third task and test list filtering + reorder_tasks.
    let third = service
        .create_task(CreateTaskInput {
            title: "Third task".into(),
            scheduled_date: Some("2026-05-11".into()),
            ..Default::default()
        })
        .expect("create third");
    assert_eq!(third.sort_order, 0);

    let may10_tasks = service
        .list_tasks(TaskFilter {
            scheduled_date: Some("2026-05-10".into()),
            ..Default::default()
        })
        .expect("list may10");
    assert_eq!(may10_tasks.len(), 2);

    let todo_tasks = service
        .list_tasks(TaskFilter {
            status: Some(TaskStatus::Todo),
            ..Default::default()
        })
        .expect("list todo");
    assert_eq!(todo_tasks.len(), 2);

    // Reorder the complete 2026-05-10 schedule group cleanly and verify versions incremented.
    service
        .reorder_tasks(vec![duplicate.id.clone(), updated.id.clone()])
        .expect("reorder 2026-05-10 tasks");
    assert_eq!(service.get_task(&duplicate.id).unwrap().sort_order, 0);
    assert_eq!(service.get_task(&duplicate.id).unwrap().version, 2);
    assert_eq!(service.get_task(&updated.id).unwrap().sort_order, 1);
    assert_eq!(service.get_task(&updated.id).unwrap().version, 4);
    assert_eq!(service.get_task(&third.id).unwrap().sort_order, 0);
    assert_eq!(service.get_task(&third.id).unwrap().version, 1);

    // Duplicate IDs in reorder must be rejected cleanly without partial changes.
    let dup_err = service
        .reorder_tasks(vec![third.id.clone(), third.id.clone()])
        .unwrap_err();
    assert_eq!(dup_err.code(), ErrorCode::Validation);
}

#[test]
fn validation_rejects_invalid_titles_dates_times_and_estimates() {
    let (_dir, _db, _clock, service) = setup_service("g2a_validation");

    let empty_title = service
        .create_task(CreateTaskInput {
            title: "   ".into(),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(empty_title.code(), ErrorCode::Validation);

    let bad_date = service
        .create_task(CreateTaskInput {
            title: "Bad date".into(),
            scheduled_date: Some("2026-02-30".into()),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(bad_date.code(), ErrorCode::Validation);

    let bad_time = service
        .create_task(CreateTaskInput {
            title: "Bad time".into(),
            planned_start: Some("25:00".into()),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(bad_time.code(), ErrorCode::Validation);

    let end_before_start = service
        .create_task(CreateTaskInput {
            title: "Bad range".into(),
            planned_start: Some("14:00".into()),
            planned_end: Some("13:00".into()),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(end_before_start.code(), ErrorCode::Validation);

    let zero_estimate = service
        .create_task(CreateTaskInput {
            title: "Zero est".into(),
            estimated_minutes: Some(0),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(zero_estimate.code(), ErrorCode::Validation);

    // Valid task then rejected updates/reschedules preserve existing state.
    let valid = service
        .create_task(CreateTaskInput {
            title: "Valid task".into(),
            scheduled_date: Some("2026-05-10".into()),
            planned_start: Some("09:00".into()),
            planned_end: Some("10:00".into()),
            ..Default::default()
        })
        .expect("create valid");

    let bad_update = service
        .update_task(UpdateTaskInput {
            id: valid.id.clone(),
            estimated_minutes: Some(Some(-15)),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(bad_update.code(), ErrorCode::Validation);

    let bad_reschedule = service
        .reschedule_task(RescheduleTaskInput {
            id: valid.id.clone(),
            planned_start: Some(Some("12:00".into())),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(bad_reschedule.code(), ErrorCode::Validation);
    assert_eq!(service.get_task(&valid.id).unwrap().version, 1);
}

#[test]
fn status_transitions_and_timestamps_are_enforced_and_audited() {
    let (_dir, _db, clock, service) = setup_service("g2a_transitions");

    let task = service
        .create_task(CreateTaskInput {
            title: "Transition check".into(),
            ..Default::default()
        })
        .expect("create");

    // Todo -> InProgress
    clock.advance(Duration::minutes(10));
    let in_prog = service
        .set_task_status(&task.id, TaskStatus::InProgress)
        .expect("todo -> in_progress");
    assert_eq!(in_prog.status, TaskStatus::InProgress);
    assert_eq!(in_prog.completed_at, None);
    assert_eq!(in_prog.cancelled_at, None);
    assert_eq!(in_prog.version, 2);

    // InProgress -> Done sets completed_at
    clock.advance(Duration::minutes(20));
    let done_at = clock.now_utc_iso();
    let done = service
        .set_task_status(&task.id, TaskStatus::Done)
        .expect("in_progress -> done");
    assert_eq!(done.status, TaskStatus::Done);
    assert_eq!(done.completed_at.as_deref(), Some(done_at.as_str()));
    assert_eq!(done.cancelled_at, None);
    assert_eq!(done.version, 3);

    // Invalid: Done -> Cancelled, Done -> Done, Done -> Missed, Done -> Skipped
    for invalid in [
        TaskStatus::Cancelled,
        TaskStatus::Done,
        TaskStatus::Missed,
        TaskStatus::Skipped,
    ] {
        let err = service.set_task_status(&task.id, invalid).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTransition);
    }

    // Reopen: Done -> Todo clears completed_at
    clock.advance(Duration::minutes(5));
    let reopened = service
        .set_task_status(&task.id, TaskStatus::Todo)
        .expect("done -> todo");
    assert_eq!(reopened.status, TaskStatus::Todo);
    assert_eq!(reopened.completed_at, None);
    assert_eq!(reopened.cancelled_at, None);
    assert_eq!(reopened.version, 4);

    // Todo -> Cancelled sets cancelled_at
    clock.advance(Duration::minutes(5));
    let cancelled_at = clock.now_utc_iso();
    let cancelled = service
        .set_task_status(&task.id, TaskStatus::Cancelled)
        .expect("todo -> cancelled");
    assert_eq!(cancelled.status, TaskStatus::Cancelled);
    assert_eq!(cancelled.cancelled_at.as_deref(), Some(cancelled_at.as_str()));
    assert_eq!(cancelled.completed_at, None);
    assert_eq!(cancelled.version, 5);

    // Invalid: Cancelled -> Done
    let err = service
        .set_task_status(&task.id, TaskStatus::Done)
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidTransition);

    // Cancelled -> Todo clears cancelled_at
    let reopened_cancel = service
        .set_task_status(&task.id, TaskStatus::Todo)
        .expect("cancelled -> todo");
    assert_eq!(reopened_cancel.cancelled_at, None);
    assert_eq!(reopened_cancel.version, 6);

    let events = service.list_task_events(&task.id).expect("events");
    assert_eq!(events.len(), 6);
    assert_eq!(events[0].event_type, TaskEventType::Created);
    assert!(events[1..]
        .iter()
        .all(|e| e.event_type == TaskEventType::StatusChanged));
}

#[test]
fn rescheduling_initializes_and_preserves_original_date() {
    let (_dir, _db, clock, service) = setup_service("g2a_reschedule");

    // Unscheduled initially -> original_date is None.
    let task = service
        .create_task(CreateTaskInput {
            title: "Move around".into(),
            ..Default::default()
        })
        .expect("create unscheduled");
    assert_eq!(task.scheduled_date, None);
    assert_eq!(task.original_date, None);

    // First schedule initializes both scheduled_date and original_date.
    clock.advance(Duration::minutes(1));
    let first = service
        .reschedule_task(RescheduleTaskInput {
            id: task.id.clone(),
            scheduled_date: Some(Some("2026-05-12".into())),
            planned_start: Some(Some("10:00".into())),
            planned_end: Some(Some("11:00".into())),
        })
        .expect("first schedule");
    assert_eq!(first.scheduled_date.as_deref(), Some("2026-05-12"));
    assert_eq!(first.original_date.as_deref(), Some("2026-05-12"));
    assert_eq!(first.version, 2);

    // Subsequent reschedule preserves original_date = 2026-05-12.
    clock.advance(Duration::minutes(1));
    let second = service
        .reschedule_task(RescheduleTaskInput {
            id: task.id.clone(),
            scheduled_date: Some(Some("2026-05-15".into())),
            ..Default::default()
        })
        .expect("second reschedule");
    assert_eq!(second.scheduled_date.as_deref(), Some("2026-05-15"));
    assert_eq!(second.original_date.as_deref(), Some("2026-05-12"));
    assert_eq!(second.planned_start.as_deref(), Some("10:00"));
    assert_eq!(second.version, 3);

    // Unscheduling via update_task also preserves original_date and emits Rescheduled.
    clock.advance(Duration::minutes(1));
    let unscheduled = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            scheduled_date: Some(None),
            ..Default::default()
        })
        .expect("clear scheduled_date");
    assert_eq!(unscheduled.scheduled_date, None);
    assert_eq!(unscheduled.original_date.as_deref(), Some("2026-05-12"));

    let events = service.list_task_events(&task.id).expect("events");
    assert_eq!(events.len(), 4);
    assert_eq!(events[1].event_type, TaskEventType::Rescheduled);
    assert_eq!(events[2].event_type, TaskEventType::Rescheduled);
    assert_eq!(events[3].event_type, TaskEventType::Rescheduled);
}

#[test]
fn soft_delete_restore_and_audit_event_immutability_work() {
    let (_dir, db, clock, service) = setup_service("g2a_soft_delete");

    let task = service
        .create_task(CreateTaskInput {
            title: "Audited task".into(),
            scheduled_date: Some("2026-05-10".into()),
            ..Default::default()
        })
        .expect("create");

    clock.advance(Duration::minutes(5));
    service.delete_task(&task.id).expect("soft delete");

    // Standard reads exclude soft-deleted tasks.
    assert_eq!(
        service.get_task(&task.id).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert!(service.list_tasks(TaskFilter::default()).unwrap().is_empty());

    // include_deleted returns soft-deleted tasks; events remain intact.
    let all = service
        .list_tasks(TaskFilter {
            include_deleted: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].deleted_at.is_some());
    assert_eq!(all[0].version, 2);

    // Deleting an already soft-deleted task returns NotFound.
    assert_eq!(
        service.delete_task(&task.id).unwrap_err().code(),
        ErrorCode::NotFound
    );

    // Restore brings task back.
    clock.advance(Duration::minutes(5));
    let restored = service.restore_task(&task.id).expect("restore");
    assert_eq!(restored.deleted_at, None);
    assert_eq!(restored.version, 3);
    assert_eq!(service.get_task(&task.id).unwrap().id, task.id);

    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(
        events.iter().map(|e| e.event_type).collect::<Vec<_>>(),
        vec![
            TaskEventType::Created,
            TaskEventType::Deleted,
            TaskEventType::Restored,
        ]
    );

    // ON DELETE RESTRICT prevents deleting a task_executions row that has audit events.
    let fk_err = db
        .transaction(|tx| {
            tx.execute("DELETE FROM task_executions WHERE id = ?1", params![task.id])
                .map_err(map_sqlite_error)?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(fk_err.code(), ErrorCode::DbError);
}

#[test]
fn transaction_rolls_back_when_task_write_or_event_insert_fails() {
    let (_dir, db, clock, service) = setup_service("g2a_tx_rollback");

    let initial = service
        .create_task(CreateTaskInput {
            title: "Original title".into(),
            ..Default::default()
        })
        .expect("create initial");

    // Failure after task_repo::insert_manual (invalid FK on task_event_repo::insert) must roll back the task row.
    let new_task = TaskExecution::new_manual(
        Uuid::now_v7().to_string(),
        CreateTaskInput {
            title: "Should roll back".into(),
            ..Default::default()
        },
        Priority::Medium,
        RolloverPolicy::CarryForward,
        clock.now_utc_iso(),
    )
    .unwrap();
    let orphan_id = new_task.id.clone();

    let err = db
        .transaction(|tx| {
            task_repo::insert_manual(tx, &new_task)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: Uuid::now_v7().to_string(),
                    task_execution_id: "nonexistent-task-id".into(),
                    event_type: TaskEventType::Created,
                    old_value: None,
                    new_value: None,
                    occurred_at: clock.now_utc_iso(),
                    device_id: "dev".into(),
                },
            )?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::DbError);
    assert_eq!(
        service.get_task(&orphan_id).unwrap_err().code(),
        ErrorCode::NotFound
    );

    // Failure after task_repo::update_manual must roll back both title and version increment.
    let mut modified = initial.clone();
    modified.title = "Rolled back title".into();
    modified.updated_at = clock.now_utc_iso();

    let err2 = db
        .transaction(|tx| {
            let _ = task_repo::update_manual(tx, &modified)?;
            Err::<(), _>(AppError::Validation("simulated event failure".into()))
        })
        .unwrap_err();
    assert_eq!(err2.code(), ErrorCode::Validation);

    let after = service.get_task(&initial.id).expect("get initial");
    assert_eq!(after.title, "Original title");
    assert_eq!(after.version, 1);
    assert_eq!(service.list_task_events(&initial.id).unwrap().len(), 1);
}

#[test]
fn manual_task_operations_are_isolated_from_plan_and_recurring_executions() {
    let (_dir, db, clock, service) = setup_service("g2a_isolation");
    let now = clock.now_utc_iso();

    let plan_exec_id = Uuid::now_v7().to_string();
    let rec_exec_id = Uuid::now_v7().to_string();

    db.transaction(|tx| {
        let plan_id = Uuid::now_v7().to_string();
        let plan_day_id = Uuid::now_v7().to_string();
        let plan_task_id = Uuid::now_v7().to_string();
        let enrollment_id = Uuid::now_v7().to_string();
        let session_id = Uuid::now_v7().to_string();

        tx.execute(
            "INSERT INTO plans (id, title, created_at, updated_at) VALUES (?1, 'Rust Plan', ?2, ?2)",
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
             VALUES (?1, ?2, 'Read Ch 1', 1, ?3, ?3)",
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
             VALUES (?1, ?2, ?3, ?4, 1, 'active', '2026-05-10', ?5, ?5)",
            params![session_id, plan_id, enrollment_id, plan_day_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, rollover_policy, sort_order,
                plan_task_id, plan_day_session_id, snapshot_plan_name, snapshot_day_number,
                created_at, updated_at, version
             ) VALUES (
                ?1, 'plan', 'Read Ch 1', 'todo', 'medium', 'carry_forward', 1,
                ?2, ?3, 'Rust Plan', 1, ?4, ?4, 1
             )",
            params![plan_exec_id, plan_task_id, session_id, now],
        )
        .map_err(map_sqlite_error)?;

        let rec_task_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
             VALUES (?1, 'Gym', ?2, ?2)",
            params![rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, scheduled_date, original_date,
                rollover_policy, sort_order, recurring_task_id, created_at, updated_at, version
             ) VALUES (
                ?1, 'recurring', 'Gym', 'todo', 'medium', '2026-05-10', '2026-05-10',
                'never', 1, ?2, ?3, ?3, 1
             )",
            params![rec_exec_id, rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    })
    .expect("seed non-manual executions");

    for non_manual_id in [&plan_exec_id, &rec_exec_id] {
        assert_eq!(
            service
                .update_task(UpdateTaskInput {
                    id: non_manual_id.clone(),
                    title: Some("Hijacked".into()),
                    ..Default::default()
                })
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service
                .set_task_status(non_manual_id, TaskStatus::Done)
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service
                .reschedule_task(RescheduleTaskInput {
                    id: non_manual_id.clone(),
                    scheduled_date: Some(Some("2026-05-20".into())),
                    ..Default::default()
                })
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service.delete_task(non_manual_id).unwrap_err().code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service.restore_task(non_manual_id).unwrap_err().code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service.duplicate_task(non_manual_id).unwrap_err().code(),
            ErrorCode::Validation
        );
        assert_eq!(
            service
                .reorder_tasks(vec![non_manual_id.clone()])
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
    }

    // Repository manual-only SQL guards also refuse non-manual rows directly.
    db.transaction(|tx| {
        let mut plan_row = task_repo::get(tx, &plan_exec_id, false)?;
        assert_eq!(plan_row.source, TaskSource::Plan);
        plan_row.title = "Bypass attempt".into();
        assert_eq!(
            task_repo::update_manual(tx, &plan_row).unwrap_err().code(),
            ErrorCode::Validation
        );
        assert_eq!(
            task_repo::soft_delete_manual(tx, &rec_exec_id, 1, &now)
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
        assert_eq!(
            task_repo::update_sort_order_manual(tx, &plan_exec_id, 99, 1, &now)
                .unwrap_err()
                .code(),
            ErrorCode::Validation
        );
        Ok(())
    })
    .expect("repo isolation checks");

    // Verify original rows remained completely untouched.
    assert_eq!(service.get_task(&plan_exec_id).unwrap().title, "Read Ch 1");
    assert_eq!(service.get_task(&plan_exec_id).unwrap().version, 1);
    assert_eq!(service.get_task(&rec_exec_id).unwrap().title, "Gym");
    assert_eq!(service.get_task(&rec_exec_id).unwrap().version, 1);
}

#[test]
fn concurrent_serialized_task_writes_preserve_versions_and_audit_events() {
    let dir = TempDirGuard::new("g2a_concurrency");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock = Arc::new(SteppingClock::new(
        Utc.with_ymd_and_hms(2026, 5, 10, 12, 0, 0).unwrap(),
    ));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    let service = Arc::new(TaskService::new(db, clock, ids));

    let shared = service
        .create_task(CreateTaskInput {
            title: "Shared task".into(),
            ..Default::default()
        })
        .expect("create shared");

    let threads = 6;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::with_capacity(threads);

    for idx in 0..threads {
        let svc = Arc::clone(&service);
        let b = Arc::clone(&barrier);
        let shared_id = shared.id.clone();

        handles.push(std::thread::spawn(move || {
            b.wait();
            let own = svc
                .create_task(CreateTaskInput {
                    title: format!("Worker task {idx}"),
                    scheduled_date: Some("2026-05-10".into()),
                    ..Default::default()
                })
                .expect("create worker task");
            svc.update_task(UpdateTaskInput {
                id: own.id.clone(),
                estimated_minutes: Some(Some((idx as i32 + 1) * 10)),
                ..Default::default()
            })
            .expect("update worker task");
            svc.update_task(UpdateTaskInput {
                id: shared_id,
                notes: Some(Some(format!("Updated by worker {idx}"))),
                ..Default::default()
            })
            .expect("update shared task");
        }));
    }

    for handle in handles {
        handle.join().expect("thread join");
    }

    let tasks = service.list_tasks(TaskFilter::default()).expect("list all");
    assert_eq!(tasks.len(), threads + 1);

    let final_shared = service.get_task(&shared.id).expect("get shared");
    assert_eq!(final_shared.version, (threads as i32) + 1);

    let shared_events = service.list_task_events(&shared.id).expect("shared events");
    assert_eq!(shared_events.len(), threads + 1);
}

#[test]
fn update_task_audit_events_cover_ordinary_scheduling_combined_noop_and_rollback() {
    let (_dir, db, clock, service) = setup_service("g2a_fix1_audit");

    let task = service
        .create_task(CreateTaskInput {
            title: "Audit precision".into(),
            scheduled_date: Some("2026-05-10".into()),
            planned_start: Some("09:00".into()),
            planned_end: Some("10:00".into()),
            notes: Some("v1".into()),
            ..Default::default()
        })
        .expect("create");
    assert_eq!(task.version, 1);

    // 1. Ordinary field change only -> emits Updated only.
    clock.advance(Duration::minutes(1));
    let v2 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            notes: Some(Some("v2".into())),
            ..Default::default()
        })
        .expect("ordinary update");
    assert_eq!(v2.version, 2);
    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].event_type, TaskEventType::Updated);

    // 2. Date changed via update_task -> emits Rescheduled only with old/new schedule snapshots.
    clock.advance(Duration::minutes(1));
    let v3 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            scheduled_date: Some(Some("2026-05-12".into())),
            ..Default::default()
        })
        .expect("date changed");
    assert_eq!(v3.version, 3);
    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[2].event_type, TaskEventType::Rescheduled);
    let old_snap: serde_json::Value =
        serde_json::from_str(events[2].old_value.as_deref().unwrap()).unwrap();
    let new_snap: serde_json::Value =
        serde_json::from_str(events[2].new_value.as_deref().unwrap()).unwrap();
    assert_eq!(old_snap["scheduledDate"], "2026-05-10");
    assert_eq!(new_snap["scheduledDate"], "2026-05-12");

    // 3. Planned time changed (including clearing planned_end to null) -> emits Rescheduled only.
    clock.advance(Duration::minutes(1));
    let v4 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            planned_start: Some(Some("11:00".into())),
            planned_end: Some(None),
            ..Default::default()
        })
        .expect("time changed");
    assert_eq!(v4.version, 4);
    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(events.len(), 4);
    assert_eq!(events[3].event_type, TaskEventType::Rescheduled);
    let old_snap: serde_json::Value =
        serde_json::from_str(events[3].old_value.as_deref().unwrap()).unwrap();
    let new_snap: serde_json::Value =
        serde_json::from_str(events[3].new_value.as_deref().unwrap()).unwrap();
    assert_eq!(old_snap["plannedStart"], "09:00");
    assert_eq!(old_snap["plannedEnd"], "10:00");
    assert_eq!(new_snap["plannedStart"], "11:00");
    assert!(new_snap.get("plannedEnd").unwrap().is_null());

    // 4. Date cleared via update_task -> emits Rescheduled only with explicit null in snapshot.
    clock.advance(Duration::minutes(1));
    let v5 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            scheduled_date: Some(None),
            ..Default::default()
        })
        .expect("date cleared");
    assert_eq!(v5.version, 5);
    assert_eq!(v5.original_date.as_deref(), Some("2026-05-10"));
    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(events.len(), 5);
    assert_eq!(events[4].event_type, TaskEventType::Rescheduled);
    let old_snap: serde_json::Value =
        serde_json::from_str(events[4].old_value.as_deref().unwrap()).unwrap();
    let new_snap: serde_json::Value =
        serde_json::from_str(events[4].new_value.as_deref().unwrap()).unwrap();
    assert_eq!(old_snap["scheduledDate"], "2026-05-12");
    assert!(new_snap.get("scheduledDate").unwrap().is_null());

    // 5. Scheduling and ordinary fields changed together -> emits BOTH Updated and Rescheduled.
    clock.advance(Duration::minutes(1));
    let v6 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            title: Some("Audit precision updated".into()),
            scheduled_date: Some(Some("2026-05-14".into())),
            planned_start: Some(Some("13:00".into())),
            ..Default::default()
        })
        .expect("combined update");
    assert_eq!(v6.version, 6);
    let events = service.list_task_events(&task.id).unwrap();
    assert_eq!(events.len(), 7);
    let new_types: Vec<TaskEventType> = events[5..].iter().map(|e| e.event_type).collect();
    assert!(new_types.contains(&TaskEventType::Updated));
    assert!(new_types.contains(&TaskEventType::Rescheduled));

    // 6. No-op updates (empty patch OR identical normalized values) emit NO events and keep version 6.
    clock.advance(Duration::minutes(1));
    let noop1 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            ..Default::default()
        })
        .expect("empty noop");
    assert_eq!(noop1.version, 6);

    let noop2 = service
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            title: Some("  Audit precision updated  ".into()),
            scheduled_date: Some(Some("2026-05-14".into())),
            planned_start: Some(Some("13:00".into())),
            notes: Some(Some("v2".into())),
            ..Default::default()
        })
        .expect("identical values noop");
    assert_eq!(noop2.version, 6);
    assert_eq!(service.list_task_events(&task.id).unwrap().len(), 7);

    // 7. Audit rollback: if an event insert fails after task update and an earlier event insert,
    // both the task row update and all events in that transaction roll back atomically.
    let mut candidate = v6.clone();
    candidate.title = "Should roll back with event".into();
    candidate.scheduled_date = Some("2026-05-20".into());
    candidate.updated_at = clock.now_utc_iso();

    let rollback_err = db
        .transaction(|tx| {
            let saved = task_repo::update_manual(tx, &candidate)?;
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: Uuid::now_v7().to_string(),
                    task_execution_id: saved.id.clone(),
                    event_type: TaskEventType::Updated,
                    old_value: None,
                    new_value: None,
                    occurred_at: clock.now_utc_iso(),
                    device_id: "test-dev".into(),
                },
            )?;
            // Second event insert fails FK constraint -> rolls back task update AND first event.
            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: Uuid::now_v7().to_string(),
                    task_execution_id: "nonexistent-task".into(),
                    event_type: TaskEventType::Rescheduled,
                    old_value: None,
                    new_value: None,
                    occurred_at: clock.now_utc_iso(),
                    device_id: "test-dev".into(),
                },
            )?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(rollback_err.code(), ErrorCode::DbError);

    let after_rollback = service.get_task(&task.id).unwrap();
    assert_eq!(after_rollback.title, "Audit precision updated");
    assert_eq!(after_rollback.scheduled_date.as_deref(), Some("2026-05-14"));
    assert_eq!(after_rollback.version, 6);
    assert_eq!(service.list_task_events(&task.id).unwrap().len(), 7);
}

#[test]
fn reorder_tasks_enforces_complete_deterministic_schedule_group_and_rollback() {
    let (_dir, db, clock, service) = setup_service("g2a_fix3_reorder");
    let now = clock.now_utc_iso();

    // Empty database + empty list returns Validation cleanly.
    let empty_err = service.reorder_tasks(vec![]).unwrap_err();
    assert_eq!(empty_err.code(), ErrorCode::Validation);

    // Seed tasks with duplicate/gapped initial sort orders on 2026-05-10.
    let a = service
        .create_task(CreateTaskInput {
            title: "Task A".into(),
            scheduled_date: Some("2026-05-10".into()),
            sort_order: Some(5),
            ..Default::default()
        })
        .expect("create A");
    let b = service
        .create_task(CreateTaskInput {
            title: "Task B".into(),
            scheduled_date: Some("2026-05-10".into()),
            sort_order: Some(5),
            ..Default::default()
        })
        .expect("create B");
    let c = service
        .create_task(CreateTaskInput {
            title: "Task C".into(),
            scheduled_date: Some("2026-05-10".into()),
            sort_order: Some(9),
            ..Default::default()
        })
        .expect("create C");

    // Soft-deleted task on the same date does NOT belong to the active group.
    let deleted_same_day = service
        .create_task(CreateTaskInput {
            title: "Deleted A".into(),
            scheduled_date: Some("2026-05-10".into()),
            ..Default::default()
        })
        .expect("create deleted");
    service.delete_task(&deleted_same_day.id).expect("delete");

    // Other-day task and unscheduled tasks form distinct schedule groups.
    let other_day = service
        .create_task(CreateTaskInput {
            title: "Other Day".into(),
            scheduled_date: Some("2026-05-11".into()),
            ..Default::default()
        })
        .expect("create other day");
    let unsched_1 = service
        .create_task(CreateTaskInput {
            title: "Unscheduled 1".into(),
            ..Default::default()
        })
        .expect("create unsched 1");
    let unsched_2 = service
        .create_task(CreateTaskInput {
            title: "Unscheduled 2".into(),
            ..Default::default()
        })
        .expect("create unsched 2");

    // Non-manual recurring task on 2026-05-10 does not block manual group or participate.
    let rec_exec_id = Uuid::now_v7().to_string();
    db.transaction(|tx| {
        let rec_task_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
             VALUES (?1, 'Daily Standup', ?2, ?2)",
            params![rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;
        tx.execute(
            "INSERT INTO task_executions (
                id, source, title, status, priority, scheduled_date, original_date,
                rollover_policy, sort_order, recurring_task_id, created_at, updated_at, version
             ) VALUES (
                ?1, 'recurring', 'Daily Standup', 'todo', 'medium', '2026-05-10', '2026-05-10',
                'never', 99, ?2, ?3, ?3, 1
             )",
            params![rec_exec_id, rec_task_id, now],
        )
        .map_err(map_sqlite_error)?;
        Ok(())
    })
    .expect("seed recurring");

    // 1. Populated DB + empty list returns Validation.
    assert_eq!(
        service.reorder_tasks(vec![]).unwrap_err().code(),
        ErrorCode::Validation
    );

    // 2. Partial reorder (omits C) is rejected with Validation and changes nothing.
    assert_eq!(
        service
            .reorder_tasks(vec![b.id.clone(), a.id.clone()])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert_eq!(service.get_task(&a.id).unwrap().sort_order, 5);
    assert_eq!(service.get_task(&b.id).unwrap().sort_order, 5);

    // 3. Duplicate IDs rejected.
    assert_eq!(
        service
            .reorder_tasks(vec![a.id.clone(), b.id.clone(), a.id.clone()])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );

    // 4. Foreign-group task IDs (other date, unscheduled, or non-manual on same date) rejected.
    assert_eq!(
        service
            .reorder_tasks(vec![a.id.clone(), b.id.clone(), c.id.clone(), other_day.id.clone()])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert_eq!(
        service
            .reorder_tasks(vec![a.id.clone(), other_day.id.clone()])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert_eq!(
        service
            .reorder_tasks(vec![a.id.clone(), b.id.clone(), c.id.clone(), unsched_1.id.clone()])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert_eq!(
        service
            .reorder_tasks(vec![a.id.clone(), b.id.clone(), c.id.clone(), rec_exec_id])
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    // Deleted task in same date is rejected too.
    assert_eq!(
        service
            .reorder_tasks(vec![
                a.id.clone(),
                b.id.clone(),
                c.id.clone(),
                deleted_same_day.id.clone()
            ])
            .unwrap_err()
            .code(),
        ErrorCode::NotFound
    );

    // 5. Complete valid reorder assigns consecutive 0..n positions with zero duplicates.
    service
        .reorder_tasks(vec![c.id.clone(), a.id.clone(), b.id.clone()])
        .expect("complete 2026-05-10 reorder");

    let group_after = service
        .list_tasks(TaskFilter {
            source: Some(TaskSource::Manual),
            scheduled_date: Some("2026-05-10".into()),
            ..Default::default()
        })
        .unwrap();
    let ordered_ids: Vec<String> = group_after.iter().map(|t| t.id.clone()).collect();
    let ordered_positions: Vec<i32> = group_after.iter().map(|t| t.sort_order).collect();
    assert_eq!(ordered_ids, vec![c.id.clone(), a.id.clone(), b.id.clone()]);
    assert_eq!(ordered_positions, vec![0, 1, 2]);

    // Unscheduled (None) group reorders independently when complete.
    service
        .reorder_tasks(vec![unsched_2.id.clone(), unsched_1.id.clone()])
        .expect("complete unscheduled reorder");
    assert_eq!(service.get_task(&unsched_2.id).unwrap().sort_order, 0);
    assert_eq!(service.get_task(&unsched_1.id).unwrap().sort_order, 1);

    // 6. Rollback if one update fails mid-transaction: C succeeds then A fails on stale version.
    let err = db
        .transaction(|tx| {
            task_repo::update_sort_order_manual(tx, &c.id, 2, 2, &now)?;
            task_repo::update_sort_order_manual(tx, &a.id, 0, 999, &now)?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::Validation);
    assert_eq!(service.get_task(&c.id).unwrap().sort_order, 0);
    assert_eq!(service.get_task(&a.id).unwrap().sort_order, 1);
    assert_eq!(service.get_task(&b.id).unwrap().sort_order, 2);
}

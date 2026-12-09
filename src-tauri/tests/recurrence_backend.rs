use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::Connection;
use uuid::Uuid;

use morrow_lib::application::recurrence_service::RecurrenceService;
use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::recurrence::{
    CreateRecurringTaskInput, RecurrenceEditScope, RecurrenceFrequency, RecurringTaskStatus,
    UpdateRecurringOccurrenceInput, UpdateRecurringSeriesInput,
};
use morrow_lib::domain::settings::{MissedPolicy, Priority};
use morrow_lib::domain::task::{TaskEventType, TaskFilter, TaskStatus};
use morrow_lib::domain::time_log::CreateManualTimeLogInput;
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::migrations::migrations;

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
        self.path.join("morrow_recurrence_test.sqlite")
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

    fn advance(&self, delta: Duration) {
        *self.now.lock().expect("clock lock") += delta;
    }
}

impl Clock for MutableClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
}

fn setup(
    prefix: &str,
    initial_utc: DateTime<Utc>,
) -> (
    TempDirGuard,
    Arc<Database>,
    Arc<MutableClock>,
    RecurrenceService,
    TimerService,
    RolloverService,
) {
    let dir = TempDirGuard::new(prefix);
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock = Arc::new(MutableClock::new(initial_utc));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);

    let recurrence_service = RecurrenceService::new(Arc::clone(&db), clock.clone(), Arc::clone(&ids));
    let timer_service = TimerService::new(Arc::clone(&db), clock.clone(), Arc::clone(&ids));
    let rollover_service = RolloverService::new(Arc::clone(&db), clock.clone(), ids);

    (dir, db, clock, recurrence_service, timer_service, rollover_service)
}

fn daily_input(title: &str, start_date: &str, missed_policy: MissedPolicy) -> CreateRecurringTaskInput {
    CreateRecurringTaskInput {
        title: title.to_string(),
        description: None,
        priority: Some(Priority::Medium),
        planned_start: None,
        planned_end: None,
        estimated_minutes: Some(15),
        notes: None,
        area_id: None,
        project_id: None,
        goal_id: None,
        missed_policy: Some(missed_policy),
        frequency: RecurrenceFrequency::Daily,
        interval_value: Some(1),
        weekdays: None,
        month_day: None,
        month_last_day: None,
        timezone: Some("UTC".to_string()),
        start_date: start_date.to_string(),
        end_date: None,
        max_occurrences: None,
    }
}

#[test]
fn migration_0010_adds_catchup_cursor_and_preserves_existing_rules() {
    let dir = TempDirGuard::new("m4_mig_0010");
    let mut conn = Connection::open(dir.db_path()).expect("open raw sqlite");
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();

    migrations().to_version(&mut conn, 9).expect("migrate to 9");
    conn.execute(
        "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
         VALUES ('rt-1', 'Existing', '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO recurrence_rules (
            id, recurring_task_id, frequency, interval_value, timezone, start_date, created_at, updated_at
        ) VALUES ('rr-1', 'rt-1', 'daily', 1, 'UTC', '2026-12-01', '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z')",
        [],
    )
    .unwrap();

    migrations().to_latest(&mut conn).expect("migrate to latest");
    let uv: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert!(uv >= 10);

    let cursor: Option<String> = conn
        .query_row(
            "SELECT catchup_cursor_date FROM recurrence_rules WHERE id = 'rr-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cursor, None);
}

#[test]
fn bounded_catchup_advances_cursor_across_runs_without_skipping() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, _clock, recurrence, _timer, _rollover) = setup("m4_catchup", t0);

    // 2026-09-01 to 2026-12-08 is 99 past days (> MAX_CATCHUP_BATCH_SIZE = 60).
    let created = recurrence
        .create_recurring_task(daily_input("Long offline", "2026-09-01", MissedPolicy::KeepAsMissed))
        .expect("create series");
    // Initial create processes first 60 past days (2026-09-01 .. 2026-10-30).
    assert_eq!(
        created.rule.catchup_cursor_date.as_deref(),
        Some("2026-10-30")
    );

    // First evaluate_and_generate catches up the remaining 39 past days (2026-10-31 .. 2026-12-08)
    // and marks all 99 past occurrences missed (within 100-row missed batch).
    let eval1 = recurrence.evaluate_and_generate().expect("eval 1");
    assert_eq!(eval1.generated_count, 39);
    assert!(!eval1.catchup_remaining);
    assert_eq!(eval1.auto_missed_count, 99);

    let series_after = recurrence.get_recurring_series(&created.definition.id).unwrap();
    assert_eq!(
        series_after.rule.catchup_cursor_date.as_deref(),
        Some("2026-12-08")
    );

    // Total occurrences = 99 past + 30 horizon = 129, zero duplicates.
    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    assert_eq!(occs.len(), 129);

    // Repeated evaluation is a no-op.
    let eval2 = recurrence.evaluate_and_generate().expect("eval 2");
    assert_eq!(eval2.generated_count, 0);
    assert_eq!(eval2.auto_missed_count, 0);
}

#[test]
fn bounded_missed_policy_evaluation_prevents_ask_starvation() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, _clock, recurrence, _timer, _rollover) = setup("m4_missed_starve", t0);

    // Create `ask` series starting 2026-08-01 (130 past days).
    let ask_series = recurrence
        .create_recurring_task(daily_input("Ask habit", "2026-08-01", MissedPolicy::Ask))
        .unwrap();
    // Create `skip` series starting 2026-08-15 (116 past days).
    let skip_series = recurrence
        .create_recurring_task(daily_input("Skip task", "2026-08-15", MissedPolicy::Skip))
        .unwrap();

    // Catch up remaining batches.
    let eval1 = recurrence.evaluate_and_generate().unwrap();
    let eval2 = recurrence.evaluate_and_generate().unwrap();
    let total_skipped = eval1.auto_skipped_count + eval2.auto_skipped_count;
    assert_eq!(total_skipped, 116);
    assert!(!eval2.catchup_remaining);
    assert_eq!(eval2.pending_missed_prompts.len(), 100); // Bounded LIMIT 100 on ask prompts

    // Ask occurrences remain `todo`, skip occurrences are `skipped`.
    let ask_occs = recurrence
        .list_occurrences_for_series(&ask_series.definition.id, false)
        .unwrap();
    assert!(ask_occs.iter().filter(|o| o.scheduled_date.as_deref() < Some("2026-12-09")).all(|o| o.status == TaskStatus::Todo));

    let skip_occs = recurrence
        .list_occurrences_for_series(&skip_series.definition.id, false)
        .unwrap();
    assert!(skip_occs.iter().filter(|o| o.scheduled_date.as_deref() < Some("2026-12-09")).all(|o| o.status == TaskStatus::Skipped));
}

#[test]
fn soft_deleted_occurrence_consumes_ordinal_and_never_regenerates() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, _clock, recurrence, _timer, _rollover) = setup("m4_soft_delete", t0);

    let mut input = daily_input("Limited", "2026-12-09", MissedPolicy::KeepAsMissed);
    input.max_occurrences = Some(3);
    let created = recurrence.create_recurring_task(input).unwrap();

    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    assert_eq!(occs.len(), 3);

    // Delete occurrence #2 (2026-12-10).
    recurrence.delete_occurrence(&occs[1].id).unwrap();

    // Re-evaluating must NOT regenerate 2026-12-10 and must NOT shift ordinal 4 into 2026-12-12.
    let eval = recurrence.evaluate_and_generate().unwrap();
    assert_eq!(eval.generated_count, 0);

    let active_after = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    assert_eq!(active_after.len(), 2);

    // Restoring occurrence #2 recovers the original row.
    let restored = recurrence.restore_occurrence(&occs[1].id).unwrap();
    assert_eq!(restored.id, occs[1].id);
    assert_eq!(
        recurrence
            .list_occurrences_for_series(&created.definition.id, false)
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn rollover_never_touches_recurring_occurrences() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, _clock, recurrence, _timer, rollover) = setup("m4_rollover_iso", t0);

    let created = recurrence
        .create_recurring_task(daily_input("Ask series", "2026-12-08", MissedPolicy::Ask))
        .unwrap();
    let roll = rollover.run_rollover().unwrap();
    assert!(roll.carried_over.is_empty());
    assert!(roll.pending_asks.is_empty());

    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    assert_eq!(occs[0].scheduled_date.as_deref(), Some("2026-12-08"));
}

#[test]
fn pause_resume_end_and_timer_autostop_on_missed_skip_complete_delete() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, _db, clock, recurrence, timer, _rollover) = setup("m4_timer_lifecycle", t0);

    let created = recurrence
        .create_recurring_task(daily_input("Timer series", "2026-12-09", MissedPolicy::KeepAsMissed))
        .unwrap();
    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();

    // Start timer on today's occurrence (2026-12-09), then advance past 04:00 next day.
    timer.start_timer(&occs[0].id, None).unwrap();
    clock.advance(Duration::hours(24));

    // Evaluating missed policy stops the running timer atomically.
    let eval = recurrence.evaluate_and_generate().unwrap();
    assert_eq!(eval.auto_missed_count, 1);
    assert!(eval.stopped_active_timer);
    assert!(timer.get_active_timer().unwrap().is_none());

    // Recover missed -> done, and also test pause/end.
    let recovered = recurrence
        .set_occurrence_status(&occs[0].id, TaskStatus::Done)
        .unwrap();
    assert_eq!(recovered.occurrence.status, TaskStatus::Done);

    // Start timer on occs[1], then delete_occurrence stops it atomically.
    timer.start_timer(&occs[1].id, None).unwrap();
    assert!(recurrence.delete_occurrence(&occs[1].id).unwrap());
    assert!(timer.get_active_timer().unwrap().is_none());

    // Pause stops generation when advancing days; resume generates again.
    let paused = recurrence.pause_series(&created.definition.id).unwrap();
    assert_eq!(paused.definition.status, RecurringTaskStatus::Paused);
    clock.advance(Duration::days(5));
    let eval_paused = recurrence.evaluate_and_generate().unwrap();
    assert_eq!(eval_paused.generated_count, 0);

    recurrence.resume_series(&created.definition.id).unwrap();
    let ended = recurrence.end_series(&created.definition.id).unwrap();
    assert_eq!(ended.definition.status, RecurringTaskStatus::Ended);
}

#[test]
fn edit_scopes_protect_in_progress_and_all_time_log_history_and_keep_monotonic_cursor() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 12, 0, 0).unwrap();
    let (_dir, _db, _clock, recurrence, timer, _rollover) = setup("m4_edit_scopes", t0);

    let created = recurrence
        .create_recurring_task(daily_input("Original", "2026-12-09", MissedPolicy::KeepAsMissed))
        .unwrap();
    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();

    // 1. occs[0] (2026-12-09): this_occurrence_only edit.
    let single = recurrence
        .update_occurrence(UpdateRecurringOccurrenceInput {
            occurrence_id: occs[0].id.clone(),
            title: Some("Only today".into()),
            description: None,
            priority: None,
            scheduled_date: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
        })
        .unwrap();
    assert_eq!(single.title, "Only today");

    // 2. occs[1] (2026-12-10): start & stop a timer -> has closed timer work.
    timer.start_timer(&occs[1].id, None).unwrap();
    timer.stop_active_timer(None).unwrap();

    // 3. occs[2] (2026-12-11): log manual time then soft-delete it -> soft-deleted log still protects!
    let mlog = timer
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: occs[2].id.clone(),
            start_at: "2026-12-09T10:00:00.000Z".into(),
            end_at: "2026-12-09T10:05:00.000Z".into(),
            note: None,
        })
        .unwrap();
    timer.delete_manual_time_log(&mlog.id, mlog.version).unwrap();

    // 4. Edit this_and_future anchored at 2026-12-10, even moving start_date earlier to 2026-12-01!
    let updated_series = recurrence
        .update_series(UpdateRecurringSeriesInput {
            recurring_task_id: created.definition.id.clone(),
            scope: RecurrenceEditScope::ThisAndFuture,
            anchor_date: Some("2026-12-10".into()),
            title: Some("Updated future".into()),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            missed_policy: None,
            frequency: None,
            interval_value: None,
            weekdays: None,
            month_day: None,
            month_last_day: None,
            timezone: None,
            start_date: Some("2026-12-01".into()),
            end_date: None,
            max_occurrences: None,
            area_id: None,
            project_id: None,
            goal_id: None,
        })
        .unwrap();

    // Cursor must NEVER reset to NULL or move earlier than anchor - 1 day (2026-12-09).
    assert_eq!(
        updated_series.rule.catchup_cursor_date.as_deref(),
        Some("2026-12-09")
    );

    // Evaluate after moving start_date earlier -> must NOT backfill 2026-12-01..2026-12-08!
    let eval = recurrence.evaluate_and_generate().unwrap();
    assert_eq!(eval.generated_count, 0);

    let after = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    // occs[0] before anchor: unchanged ("Only today")
    assert_eq!(after[0].title, "Only today");
    // occs[1] in_progress + timer log: protected ("Original")
    assert_eq!(after[1].title, "Original");
    // occs[2] todo + soft-deleted manual log: protected ("Original")
    assert_eq!(after[2].title, "Original");
    // occs[3] (2026-12-12) work-free todo: updated ("Updated future")
    assert_eq!(after[3].title, "Updated future");
}

#[test]
fn concurrent_evaluate_and_generate_is_idempotent() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap();
    let (_dir, db, clock, recurrence, _timer, _rollover) = setup("m4_concurrent", t0);

    let created = recurrence
        .create_recurring_task(daily_input("Concurrent", "2026-12-01", MissedPolicy::KeepAsMissed))
        .unwrap();

    let s1 = Arc::new(RecurrenceService::new(
        Arc::clone(&db),
        clock.clone(),
        Arc::new(UuidV7Generator),
    ));
    let s2 = Arc::new(RecurrenceService::new(
        Arc::clone(&db),
        clock.clone(),
        Arc::new(UuidV7Generator),
    ));

    let h1 = thread::spawn(move || s1.evaluate_and_generate().unwrap());
    let h2 = thread::spawn(move || s2.evaluate_and_generate().unwrap());
    h1.join().unwrap();
    h2.join().unwrap();

    let occs = recurrence
        .list_occurrences_for_series(&created.definition.id, false)
        .unwrap();
    // 8 past + 30 horizon = 38, zero duplicates.
    assert_eq!(occs.len(), 38);
}

#[test]
fn end_series_preserves_all_occurrences_while_delete_series_cleans_only_future_work_free_todo_by_origin() {
    use morrow_lib::domain::activity::ActivityEntityType;
    use morrow_lib::infrastructure::sqlite_repos::activity_event_repo;

    // 2026-12-09 03:30 UTC -> logical_today is 2026-12-08 (because default day_start_time is 04:00)
    let t0 = Utc.with_ymd_and_hms(2026, 12, 9, 3, 30, 0).unwrap();
    let (_dir, db, clock, recurrence, timer, _rollover) = setup("m4_end_delete_cleanup", t0);
    let settings_svc = morrow_lib::application::settings_service::SettingsService::new(
        Arc::clone(&db),
        clock.clone(),
    );
    settings_svc
        .update_settings(morrow_lib::domain::settings::UpdateSettingsInput {
            timezone: Some("UTC".into()),
            ..Default::default()
        })
        .unwrap();
    let tasks_svc = TaskService::new(Arc::clone(&db), clock.clone(), Arc::new(UuidV7Generator));

    // --- 1. End series (unbounded): preserves ALL existing occurrences & stops generation ---
    let input_end = daily_input("End Preserves All", "2026-12-07", MissedPolicy::KeepAsMissed);
    let ended_series = recurrence.create_recurring_task(input_end).unwrap();

    let occs = recurrence
        .list_occurrences_for_series(&ended_series.definition.id, false)
        .unwrap();
    let initial_count = occs.len();
    assert!(initial_count >= 30);
    recurrence
        .set_occurrence_status(&occs[2].id, TaskStatus::InProgress)
        .unwrap();
    recurrence
        .set_occurrence_status(&occs[3].id, TaskStatus::Done)
        .unwrap();
    let log = timer
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: occs[4].id.clone(),
            start_at: "2026-12-09T01:00:00.000Z".into(),
            end_at: "2026-12-09T01:15:00.000Z".into(),
            note: Some("work".into()),
        })
        .unwrap();
    timer.delete_manual_time_log(&log.id, log.version).unwrap();

    type TimeLogRow = (
        String,
        String,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<String>,
        i32,
    );
    type TaskEventRow = (String, String, Option<String>, Option<String>, String);

    let capture_snapshot = || {
        let current_occs = recurrence
            .list_occurrences_for_series(&ended_series.definition.id, true)
            .unwrap();
        current_occs
            .into_iter()
            .map(|o| {
                let logs: Vec<TimeLogRow> = db
                    .read(|tx| {
                        let mut stmt = tx
                            .prepare(
                                "SELECT id, start_at, end_at, duration_seconds, note, deleted_at, version
                                 FROM task_time_logs
                                 WHERE task_execution_id = ?1
                                 ORDER BY id ASC",
                            )
                            .unwrap();
                        let rows = stmt
                            .query_map([&o.id], |r| {
                                Ok((
                                    r.get(0)?,
                                    r.get(1)?,
                                    r.get(2)?,
                                    r.get(3)?,
                                    r.get(4)?,
                                    r.get(5)?,
                                    r.get(6)?,
                                ))
                            })
                            .unwrap();
                        Ok(rows.map(|r| r.unwrap()).collect())
                    })
                    .unwrap();
                let events: Vec<TaskEventRow> = tasks_svc
                    .list_task_events(&o.id)
                    .unwrap()
                    .into_iter()
                    .map(|e| (e.id, e.event_type.as_str().to_string(), e.old_value, e.new_value, e.occurred_at))
                    .collect();
                (
                    o.id,
                    o.original_date,
                    o.scheduled_date,
                    o.status,
                    o.version,
                    logs,
                    events,
                )
            })
            .collect::<Vec<_>>()
    };

    let snapshot_before = capture_snapshot();

    let ended = recurrence.end_series(&ended_series.definition.id).unwrap();
    assert_eq!(ended.definition.status, RecurringTaskStatus::Ended);

    // Every existing occurrence, time log (active and soft-deleted), and task event is unchanged
    assert_eq!(capture_snapshot(), snapshot_before);

    // Advancing clock beyond the 30-day generation horizon and running evaluate_and_generate
    // must NOT generate any new occurrences for the ended unbounded series
    clock.advance(Duration::days(45));
    recurrence.evaluate_and_generate().unwrap();
    assert_eq!(
        recurrence
            .list_occurrences_for_series(&ended_series.definition.id, true)
            .unwrap()
            .len(),
        initial_count
    );

    // Repeating end_series is idempotent and records only one "ended" lifecycle audit event
    let _ = recurrence.end_series(&ended_series.definition.id).unwrap();
    let end_events = db
        .read(|tx| {
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::RecurringTask.as_str(),
                &ended_series.definition.id,
            )
        })
        .unwrap();
    assert_eq!(
        end_events.iter().filter(|e| e.event_type == "ended").count(),
        1
    );

    // Reset clock back to Dec 9 03:30 UTC (logical_today = 2026-12-08) for delete_series tests
    *clock.now.lock().unwrap() = t0;

    // --- 2. Delete series: original_date classification, time-log protection, rollback & idempotency ---
    let mut input_del = daily_input("Delete Cleanup", "2026-12-07", MissedPolicy::KeepAsMissed);
    input_del.max_occurrences = Some(6); // Dec 7, 8, 9, 10, 11, 12
    let del_series = recurrence.create_recurring_task(input_del).unwrap();
    let del_occs = recurrence
        .list_occurrences_for_series(&del_series.definition.id, false)
        .unwrap();
    assert_eq!(del_occs.len(), 6);

    // Reschedule past Dec 7 (< logical_today) to future Dec 15 -> MUST still be preserved (original_date = Dec 7)
    recurrence
        .update_occurrence(
            serde_json::from_value(serde_json::json!({
                "occurrenceId": del_occs[0].id,
                "scheduledDate": "2026-12-15"
            }))
            .unwrap(),
        )
        .unwrap();
    // Reschedule future Dec 8 (>= logical_today) to past Dec 6 -> MUST still be soft-deleted (original_date = Dec 8)
    recurrence
        .update_occurrence(
            serde_json::from_value(serde_json::json!({
                "occurrenceId": del_occs[1].id,
                "scheduledDate": "2026-12-06"
            }))
            .unwrap(),
        )
        .unwrap();
    // Dec 9: skipped -> preserved
    recurrence
        .set_occurrence_status(&del_occs[2].id, TaskStatus::Skipped)
        .unwrap();
    // Dec 10: future todo with soft-deleted time log -> preserved
    let del_log = timer
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: del_occs[3].id.clone(),
            start_at: "2026-12-09T02:00:00.000Z".into(),
            end_at: "2026-12-09T02:10:00.000Z".into(),
            note: None,
        })
        .unwrap();
    timer
        .delete_manual_time_log(&del_log.id, del_log.version)
        .unwrap();
    // Dec 11: cancelled -> preserved; Dec 12: work-free future todo -> soft-deleted
    recurrence
        .set_occurrence_status(&del_occs[4].id, TaskStatus::Cancelled)
        .unwrap();

    // Inject a temporary trigger that fails TaskEventType::Deleted inserts to prove atomicity
    db.transaction(|tx| {
        tx.execute_batch(
            "CREATE TRIGGER test_fail_deleted_event
             BEFORE INSERT ON task_events
             WHEN NEW.event_type = 'deleted'
             BEGIN
                 SELECT RAISE(ABORT, 'injected audit failure');
             END;",
        )
        .unwrap();
        Ok(())
    })
    .unwrap();

    let failed_del = recurrence.delete_series(&del_series.definition.id);
    assert!(failed_del.is_err());

    // Series, activity_events, and all 6 occurrences must be rolled back atomically
    let still_active = recurrence
        .get_recurring_series(&del_series.definition.id)
        .expect("series rolled back");
    assert!(still_active.definition.deleted_at.is_none());
    assert_eq!(
        recurrence
            .list_occurrences_for_series(&del_series.definition.id, false)
            .unwrap()
            .len(),
        6
    );
    let del_events_rolled_back = db
        .read(|tx| {
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::RecurringTask.as_str(),
                &del_series.definition.id,
            )
        })
        .unwrap();
    assert!(del_events_rolled_back.is_empty());

    db.transaction(|tx| {
        tx.execute_batch("DROP TRIGGER test_fail_deleted_event;").unwrap();
        Ok(())
    })
    .unwrap();

    recurrence.delete_series(&del_series.definition.id).unwrap();
    let after_del: Vec<_> = tasks_svc
        .list_tasks(TaskFilter::default())
        .unwrap()
        .into_iter()
        .filter(|t| t.recurring_task_id.as_deref() == Some(del_series.definition.id.as_str()))
        .collect();
    let mut after_del_dates: Vec<&str> = after_del
        .iter()
        .map(|t| t.original_date.as_deref().unwrap())
        .collect();
    after_del_dates.sort();
    // Preserved: Dec 7 (past original_date despite future scheduled_date), Dec 9 (skipped),
    // Dec 10 (soft-deleted time log), Dec 11 (cancelled).
    // Soft-deleted: Dec 8 (future original_date despite past scheduled_date) & Dec 12.
    assert_eq!(
        after_del_dates,
        vec!["2026-12-07", "2026-12-09", "2026-12-10", "2026-12-11"]
    );
    assert!(
        tasks_svc
            .list_task_events(&del_occs[1].id)
            .unwrap()
            .iter()
            .any(|e| e.event_type == TaskEventType::Deleted)
    );
    assert!(
        tasks_svc
            .list_task_events(&del_occs[5].id)
            .unwrap()
            .iter()
            .any(|e| e.event_type == TaskEventType::Deleted)
    );

    // Repeating delete_series is safe and does not duplicate activity or task deletion events
    recurrence.delete_series(&del_series.definition.id).unwrap();
    let del_events = db
        .read(|tx| {
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::RecurringTask.as_str(),
                &del_series.definition.id,
            )
        })
        .unwrap();
    assert_eq!(
        del_events.iter().filter(|e| e.event_type == "deleted").count(),
        1
    );

    // Advancing clock and running evaluate_and_generate never regenerates deleted series occurrences
    clock.advance(Duration::days(10));
    recurrence.evaluate_and_generate().unwrap();
    let all_including_deleted = recurrence
        .list_occurrences_for_series(&del_series.definition.id, true)
        .unwrap();
    assert_eq!(all_including_deleted.len(), 6);
}

#[test]
fn concurrent_evaluate_and_delete_series_produces_no_partial_writes_or_duplicates() {
    use std::sync::Barrier;

    let t0 = Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap();
    let (_dir, db, clock, recurrence, _timer, _rollover) = setup("m4_race_del", t0);
    let tasks_svc = TaskService::new(Arc::clone(&db), clock, Arc::new(UuidV7Generator));
    let series = recurrence
        .create_recurring_task(daily_input("Race", "2026-12-10", MissedPolicy::KeepAsMissed))
        .unwrap();

    let recurrence = Arc::new(recurrence);
    let barrier = Arc::new(Barrier::new(2));
    let r1 = Arc::clone(&recurrence);
    let r2 = Arc::clone(&recurrence);
    let b1 = Arc::clone(&barrier);
    let b2 = Arc::clone(&barrier);
    let sid = series.definition.id.clone();

    let h1 = std::thread::spawn(move || {
        b1.wait();
        r1.evaluate_and_generate()
    });
    let h2 = std::thread::spawn(move || {
        b2.wait();
        r2.delete_series(&sid)
    });

    h1.join().unwrap().unwrap();
    h2.join().unwrap().unwrap();

    // After both finish, series is deleted and no active future todo occurrences remain
    assert!(recurrence.get_recurring_series(&series.definition.id).is_err());
    let active_tasks: Vec<_> = tasks_svc
        .list_tasks(TaskFilter::default())
        .unwrap()
        .into_iter()
        .filter(|t| t.recurring_task_id.as_deref() == Some(series.definition.id.as_str()))
        .collect();
    assert!(active_tasks.is_empty());
}

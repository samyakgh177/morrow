use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::Connection;
use uuid::Uuid;

use morrow_lib::application::recurrence_service::RecurrenceService;
use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::recurrence::{
    CreateRecurringTaskInput, RecurrenceEditScope, RecurrenceFrequency, RecurringTaskStatus,
    UpdateRecurringOccurrenceInput, UpdateRecurringSeriesInput,
};
use morrow_lib::domain::settings::{MissedPolicy, Priority};
use morrow_lib::domain::task::TaskStatus;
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

    migrations().to_latest(&mut conn).expect("migrate to 10");
    let uv: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(uv, 10);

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

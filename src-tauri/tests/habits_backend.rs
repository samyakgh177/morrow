use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use morrow_lib::application::habit_service::HabitService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::habit::{
    CreateHabitInput, HabitFilter, HabitFrequency, HabitLogFilter, HabitLogStatus, HabitStatus,
    HabitTrackingType, LogHabitInput, UpdateHabitInput, UpdateHabitLogInput,
};
use morrow_lib::domain::settings::{UpdateSettingsInput, WeekStart};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;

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
        self.path.join("morrow_habits_test.sqlite")
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
struct TestClock {
    now: Mutex<DateTime<Utc>>,
}

impl TestClock {
    fn new(now: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(now),
        }
    }

    fn set(&self, now: DateTime<Utc>) {
        *self.now.lock().expect("clock lock") = now;
    }
}

impl Clock for TestClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
}

struct Harness {
    _dir: TempDirGuard,
    db: Arc<Database>,
    clock: Arc<TestClock>,
    habits: HabitService,
}

fn setup_harness(now: DateTime<Utc>) -> Harness {
    let dir = TempDirGuard::new("morrow_habits");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open test db"),
    );
    let clock = Arc::new(TestClock::new(now));
    let ids = Arc::new(UuidV7Generator);
    let habits = HabitService::new(Arc::clone(&db), clock.clone(), ids);
    Harness {
        _dir: dir,
        db,
        clock,
        habits,
    }
}

#[test]
fn habit_crud_lifecycle_optimistic_concurrency_and_atomic_activity_events() {
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 10, 8, 0, 0).unwrap());

    let created = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Morning Walk".into(),
            tracking_type: Some(HabitTrackingType::Duration),
            frequency: HabitFrequency::Daily,
            target_value: Some(1800.0),
            min_threshold: Some(600.0),
            unit: Some("sec".into()),
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .expect("create habit");
    assert_eq!(created.version, 1);
    assert_eq!(created.status, HabitStatus::Active);

    // No-op update does NOT increment version or emit activity
    h.clock
        .set(Utc.with_ymd_and_hms(2026, 12, 10, 8, 5, 0).unwrap());
    let noop = h
        .habits
        .update_habit(UpdateHabitInput {
            id: created.id.clone(),
            expected_version: 1,
            name: Some("Morning Walk".into()),
            ..Default::default()
        })
        .expect("noop");
    assert_eq!(noop.version, 1);
    assert_eq!(h.habits.list_habit_activity(&created.id).unwrap().len(), 1);

    // Real update -> version 2
    let updated = h
        .habits
        .update_habit(UpdateHabitInput {
            id: created.id.clone(),
            expected_version: 1,
            description: Some(Some("Outside brisk walk".into())),
            ..Default::default()
        })
        .expect("update");
    assert_eq!(updated.version, 2);

    // Stale expected_version fails
    let stale = h.habits.update_habit(UpdateHabitInput {
        id: created.id.clone(),
        expected_version: 1,
        name: Some("Stale".into()),
        ..Default::default()
    });
    assert!(matches!(stale, Err(AppError::Validation(_))));

    // Pause -> Resume -> Archive -> Delete -> Restore
    let paused = h.habits.pause_habit(&created.id, 2).expect("pause");
    assert_eq!(paused.status, HabitStatus::Paused);
    assert_eq!(paused.version, 3);

    // Pausing again fails InvalidTransition
    assert!(matches!(
        h.habits.pause_habit(&created.id, 3),
        Err(AppError::InvalidTransition(_))
    ));

    let resumed = h.habits.resume_habit(&created.id, 3).expect("resume");
    assert_eq!(resumed.status, HabitStatus::Active);
    assert_eq!(resumed.version, 4);

    let archived = h.habits.archive_habit(&created.id, 4).expect("archive");
    assert_eq!(archived.status, HabitStatus::Archived);
    assert_eq!(archived.version, 5);

    let deleted = h.habits.delete_habit(&created.id, 5).expect("delete");
    assert!(deleted.deleted_at.is_some());
    assert_eq!(deleted.version, 6);
    assert!(matches!(
        h.habits.get_habit(&created.id),
        Err(AppError::NotFound(_))
    ));

    let restored = h.habits.restore_habit(&created.id, 6).expect("restore");
    assert!(restored.deleted_at.is_none());
    assert_eq!(restored.version, 7);

    let activity = h.habits.list_habit_activity(&created.id).unwrap();
    let types: Vec<&str> = activity.iter().map(|a| a.event_type.as_str()).collect();
    assert_eq!(
        types,
        vec![
            "created",
            "updated",
            "paused",
            "resumed",
            "archived",
            "deleted",
            "restored"
        ]
    );
    assert!(activity.iter().all(|a| a.entity_type == "habit"));

    // Verify rollback when activity insert fails
    h.db.transaction(|tx| {
        tx.execute_batch(
            "CREATE TRIGGER test_fail_habit_activity
             BEFORE INSERT ON activity_events
             WHEN NEW.entity_type = 'habit' AND NEW.event_type = 'paused'
             BEGIN
                 SELECT RAISE(ABORT, 'injected habit activity failure');
             END;",
        )
        .unwrap();
        Ok(())
    })
    .unwrap();

    // Resume from archived first so we can attempt pause
    let active_again = h.habits.resume_habit(&created.id, 7).unwrap();
    let failed_pause = h.habits.pause_habit(&created.id, active_again.version);
    assert!(failed_pause.is_err());
    let still_active = h.habits.get_habit(&created.id).unwrap();
    assert_eq!(still_active.status, HabitStatus::Active);
    assert_eq!(still_active.version, active_again.version);

    let all = h.habits.list_habits(HabitFilter::default()).unwrap();
    assert_eq!(all.len(), 1);
}

#[test]
fn boolean_uniqueness_numeric_multi_entry_and_conflict_rejection_work() {
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap());

    // 1. Boolean habit: at most one active log per date
    let bool_habit = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Read 10 pages".into(),
            tracking_type: Some(HabitTrackingType::Boolean),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .unwrap();

    let bool_log = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: bool_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: None,
            note: Some("Chapter 1".into()),
        })
        .expect("first boolean completion");

    // Duplicate boolean completion rejected
    let dup_bool = h.habits.log_habit(LogHabitInput {
        habit_id: bool_habit.id.clone(),
        log_date: "2026-12-10".into(),
        status: HabitLogStatus::Completed,
        numeric_value: None,
        duration_seconds: None,
        note: None,
    });
    assert!(matches!(dup_bool, Err(AppError::Validation(_))));

    // Mixing skipped/rest with completed rejected
    let conflict_skip = h.habits.log_habit(LogHabitInput {
        habit_id: bool_habit.id.clone(),
        log_date: "2026-12-10".into(),
        status: HabitLogStatus::Skipped,
        numeric_value: None,
        duration_seconds: None,
        note: None,
    });
    assert!(matches!(conflict_skip, Err(AppError::Validation(_))));

    // After soft-deleting the completed log, skipped can be logged
    h.habits
        .delete_habit_log(&bool_log.id, bool_log.version)
        .expect("delete bool log");
    let skip_log = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: bool_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Skipped,
            numeric_value: None,
            duration_seconds: None,
            note: Some("Travelling".into()),
        })
        .expect("skip after delete");

    // Mixing completed after skipped/rest is also rejected
    let conflict_complete = h.habits.log_habit(LogHabitInput {
        habit_id: bool_habit.id.clone(),
        log_date: "2026-12-10".into(),
        status: HabitLogStatus::Completed,
        numeric_value: None,
        duration_seconds: None,
        note: None,
    });
    assert!(matches!(conflict_complete, Err(AppError::Validation(_))));
    assert_eq!(skip_log.status, HabitLogStatus::Skipped);

    // 2. Numeric habit: multiple completed entries per date + edit + delete
    let num_habit = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Drink Water".into(),
            tracking_type: Some(HabitTrackingType::Numeric),
            frequency: HabitFrequency::Daily,
            target_value: Some(2.5),
            min_threshold: Some(1.5),
            unit: Some("L".into()),
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .unwrap();

    let e1 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: num_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(0.5),
            duration_seconds: None,
            note: Some("Morning".into()),
        })
        .unwrap();
    let e2 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: num_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(1.0),
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    let updated_e1 = h
        .habits
        .update_habit_log(UpdateHabitLogInput {
            id: e1.id.clone(),
            expected_version: 1,
            numeric_value: Some(0.75),
            duration_seconds: None,
            note: Some(None),
        })
        .unwrap();
    assert_eq!(updated_e1.version, 2);
    assert_eq!(updated_e1.numeric_value, Some(0.75));
    assert!(updated_e1.note.is_none());

    let logs = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: num_habit.id.clone(),
            date_from: Some("2026-12-10".into()),
            date_to: Some("2026-12-10".into()),
            include_deleted: None,
        })
        .unwrap();
    assert_eq!(logs.len(), 2);

    // Deleting e2 leaves only e1
    h.habits.delete_habit_log(&e2.id, e2.version).unwrap();
    let logs_after = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: num_habit.id.clone(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(logs_after.len(), 1);
    assert_eq!(logs_after[0].id, e1.id);
}

#[test]
fn duration_multi_entry_and_habit_log_restore_with_conflict_and_version_checks() {
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap());

    // 1. Duration habit: multiple completed entries on one date + delete + restore
    let dur_habit = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Meditation".into(),
            tracking_type: Some(HabitTrackingType::Duration),
            frequency: HabitFrequency::Daily,
            target_value: Some(1200.0),
            unit: Some("sec".into()),
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .unwrap();

    let d1 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: dur_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: Some(300),
            note: Some("Morning".into()),
        })
        .unwrap();
    let d2 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: dur_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: Some(600),
            note: Some("Evening".into()),
        })
        .unwrap();

    let del_d2 = h.habits.delete_habit_log(&d2.id, d2.version).unwrap();
    assert!(del_d2.deleted_at.is_some());
    assert_eq!(del_d2.version, 2);

    // Version mismatch prevents restoration and leaves deleted row unchanged
    let stale_restore = h.habits.restore_habit_log(&d2.id, 1);
    assert!(matches!(stale_restore, Err(AppError::Validation(_))));
    let still_deleted = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: dur_habit.id.clone(),
            include_deleted: Some(true),
            ..Default::default()
        })
        .unwrap();
    let d2_after_stale = still_deleted.iter().find(|l| l.id == d2.id).unwrap();
    assert!(d2_after_stale.deleted_at.is_some());
    assert_eq!(d2_after_stale.version, 2);

    // Successful restore with matching expected_version
    let restored_d2 = h
        .habits
        .restore_habit_log(&d2.id, del_d2.version)
        .expect("restore d2");
    assert!(restored_d2.deleted_at.is_none());
    assert_eq!(restored_d2.version, 3);
    assert_eq!(restored_d2.duration_seconds, Some(600));
    assert_eq!(restored_d2.note.as_deref(), Some("Evening"));

    let active_dur = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: dur_habit.id.clone(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(active_dur.len(), 2);
    let _ = d1;

    // 2. Boolean/Rest conflict rejects restoration and leaves deleted row unchanged
    let bool_habit = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Journal".into(),
            tracking_type: Some(HabitTrackingType::Boolean),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .unwrap();

    let b1 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: bool_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: None,
            note: None,
        })
        .unwrap();
    let del_b1 = h.habits.delete_habit_log(&b1.id, b1.version).unwrap();

    // Record a conflicting Rest log on the same date
    let _rest = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: bool_habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Rest,
            numeric_value: None,
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    let conflict_restore = h.habits.restore_habit_log(&b1.id, del_b1.version);
    assert!(matches!(conflict_restore, Err(AppError::Validation(_))));

    // Failed restore leaves deleted_at and version untouched
    let all_bool = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: bool_habit.id.clone(),
            include_deleted: Some(true),
            ..Default::default()
        })
        .unwrap();
    let b1_unchanged = all_bool.iter().find(|l| l.id == b1.id).unwrap();
    assert!(b1_unchanged.deleted_at.is_some());
    assert_eq!(b1_unchanged.version, del_b1.version);
}

#[test]
fn habit_progress_respects_timezone_logical_day_week_start_and_log_mutations() {
    // 2026-12-10 03:30 UTC -> in UTC with 04:00 day_start, logical_today is 2026-12-09
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 10, 3, 30, 0).unwrap());
    let settings_svc = SettingsService::new(Arc::clone(&h.db), h.clock.clone());

    let habit = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Water".into(),
            tracking_type: Some(HabitTrackingType::Numeric),
            frequency: HabitFrequency::Weekly,
            target_count: Some(2),
            target_value: Some(2.0),
            min_threshold: Some(1.0),
            unit: Some("L".into()),
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();

    // Log 1.0 L on 2026-12-07 and 1.0 L on 2026-12-09
    let l1 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: habit.id.clone(),
            log_date: "2026-12-07".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(1.0),
            duration_seconds: None,
            note: None,
        })
        .unwrap();
    let l2 = h
        .habits
        .log_habit(LogHabitInput {
            habit_id: habit.id.clone(),
            log_date: "2026-12-09".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(1.0),
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    // Under UTC + Monday start: current week is 2026-12-07..2026-12-13, completed 2/2 -> streak 1
    let p_utc = h.habits.get_habit_progress(&habit.id).unwrap();
    assert_eq!(p_utc.logical_today, "2026-12-09");
    assert_eq!(p_utc.current_period.period_start, "2026-12-07");
    assert_eq!(p_utc.current_period.completed_count, 2);
    assert_eq!(p_utc.current_streak, 1);

    // Soft-deleting l2 drops completed_count to 1 and streak to 0
    let del_l2 = h.habits.delete_habit_log(&l2.id, l2.version).unwrap();
    let p_after_del = h.habits.get_habit_progress(&habit.id).unwrap();
    assert_eq!(p_after_del.current_period.completed_count, 1);
    assert_eq!(p_after_del.current_streak, 0);

    // Restoring l2 restores completed_count to 2 and streak to 1
    h.habits.restore_habit_log(&del_l2.id, del_l2.version).unwrap();
    let p_after_restore = h.habits.get_habit_progress(&habit.id).unwrap();
    assert_eq!(p_after_restore.current_period.completed_count, 2);
    assert_eq!(p_after_restore.current_streak, 1);

    // Updating l1 below min_threshold (0.5 < 1.0) drops completed_count to 1
    h.habits
        .update_habit_log(UpdateHabitLogInput {
            id: l1.id.clone(),
            expected_version: l1.version,
            numeric_value: Some(0.5),
            ..Default::default()
        })
        .unwrap();
    let p_after_edit = h.habits.get_habit_progress(&habit.id).unwrap();
    assert_eq!(p_after_edit.current_period.completed_count, 1);

    // Switching timezone to Asia/Tokyo (+09:00 -> 12:30 local on 2026-12-10) and week_starts_on = Sunday
    // shifts logical_today to 2026-12-10 and week_start to 2026-12-06 without rewriting stored log_dates!
    settings_svc
        .update_settings(UpdateSettingsInput {
            timezone: Some("Asia/Tokyo".into()),
            week_starts_on: Some(WeekStart::Sunday),
            ..Default::default()
        })
        .unwrap();
    let list_with = h
        .habits
        .list_habits_with_progress(HabitFilter::default())
        .unwrap();
    assert_eq!(list_with.len(), 1);
    assert_eq!(list_with[0].progress.logical_today, "2026-12-10");
    assert_eq!(list_with[0].progress.current_period.period_start, "2026-12-06");

    // Stored log_dates remain unchanged
    let raw_logs = h
        .habits
        .list_habit_logs(HabitLogFilter {
            habit_id: habit.id,
            ..Default::default()
        })
        .unwrap();
    let dates: Vec<&str> = raw_logs.iter().map(|l| l.log_date.as_str()).collect();
    assert_eq!(dates, vec!["2026-12-09", "2026-12-07"]);
}

#[test]
fn list_habits_for_date_filters_lifecycle_dates_aggregates_logs_and_respects_logical_date() {
    use morrow_lib::domain::habit::HabitPeriodState;
    use morrow_lib::domain::recurrence::RecurrenceWeekday;

    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap());

    // 1. Active boolean habit due on Dec 10 (Thursday)
    let bool_active = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Read".into(),
            tracking_type: Some(HabitTrackingType::Boolean),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();
    h.habits
        .log_habit(LogHabitInput {
            habit_id: bool_active.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    // 2. Active numeric habit with multiple completed entries on Dec 10
    let num_active = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Water".into(),
            tracking_type: Some(HabitTrackingType::Numeric),
            frequency: HabitFrequency::Daily,
            target_value: Some(2.0),
            min_threshold: Some(1.5),
            unit: Some("L".into()),
            start_date: "2026-12-10".into(),
            ..Default::default()
        })
        .unwrap();
    h.habits
        .log_habit(LogHabitInput {
            habit_id: num_active.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(0.5),
            duration_seconds: None,
            note: None,
        })
        .unwrap();
    h.habits
        .log_habit(LogHabitInput {
            habit_id: num_active.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: Some(1.0),
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    // 3. Active duration habit on configured rest day (Thursday)
    let dur_rest = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Run".into(),
            tracking_type: Some(HabitTrackingType::Duration),
            frequency: HabitFrequency::Daily,
            rest_days: Some(vec![RecurrenceWeekday::Thu]),
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();

    // 4. Active habit unscheduled on Thursday (only Mon/Wed)
    let unscheduled = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Weights".into(),
            tracking_type: Some(HabitTrackingType::Boolean),
            frequency: HabitFrequency::Daily,
            weekdays: Some(vec![RecurrenceWeekday::Mon, RecurrenceWeekday::Wed]),
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();

    // Excluded: paused, archived, deleted, future-starting, ended
    let paused = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Paused".into(),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();
    h.habits.pause_habit(&paused.id, paused.version).unwrap();

    let archived = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Archived".into(),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();
    h.habits.archive_habit(&archived.id, archived.version).unwrap();

    let deleted = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Deleted".into(),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-01".into(),
            ..Default::default()
        })
        .unwrap();
    h.habits.delete_habit(&deleted.id, deleted.version).unwrap();

    let _future = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Future".into(),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-11".into(),
            ..Default::default()
        })
        .unwrap();

    let _ended = h
        .habits
        .create_habit(CreateHabitInput {
            name: "Ended".into(),
            frequency: HabitFrequency::Daily,
            start_date: "2026-12-01".into(),
            end_date: Some("2026-12-09".into()),
            ..Default::default()
        })
        .unwrap();

    let summaries = h.habits.list_habits_for_date("2026-12-10").unwrap();
    let names: Vec<&str> = summaries.iter().map(|s| s.habit.name.as_str()).collect();
    assert_eq!(names, vec!["Read", "Water", "Run", "Weights"]);

    let read_sum = &summaries[0];
    assert_eq!(read_sum.date, "2026-12-10");
    assert_eq!(read_sum.log_status, Some(HabitLogStatus::Completed));
    assert_eq!(read_sum.logs.len(), 1);
    assert!(read_sum.today_qualified);
    assert_eq!(read_sum.period_state, HabitPeriodState::Completed);

    let water_sum = &summaries[1];
    assert!((water_sum.numeric_total - 1.5).abs() < 1e-9);
    assert_eq!(water_sum.logs.len(), 2);
    assert!(water_sum.today_qualified);

    let run_sum = &summaries[2];
    assert_eq!(run_sum.habit.id, dur_rest.id);
    assert!(run_sum.is_rest_day);
    assert_eq!(run_sum.period_state, HabitPeriodState::Rest);

    let weights_sum = &summaries[3];
    assert_eq!(weights_sum.habit.id, unscheduled.id);
    assert!(!weights_sum.is_scheduled);
    assert_eq!(weights_sum.period_state, HabitPeriodState::Rest);

    // Querying an earlier logical date (2026-12-09) uses the supplied date consistently
    let dec9 = h.habits.list_habits_for_date("2026-12-09").unwrap();
    let dec9_names: Vec<&str> = dec9.iter().map(|s| s.habit.name.as_str()).collect();
    assert_eq!(dec9_names, vec!["Read", "Run", "Weights", "Ended"]);
    assert_eq!(dec9[0].log_status, None);
    assert!(!dec9[0].today_qualified);
}

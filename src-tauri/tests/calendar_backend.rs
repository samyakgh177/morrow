use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use morrow_lib::application::calendar_service::CalendarService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::domain::calendar::{
    CalendarRangeQuery, CreateCalendarEventInput, UpdateCalendarEventInput,
};
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::settings::UpdateSettingsInput;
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
        self.path.join("morrow_calendar_test.sqlite")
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
    clock: Arc<TestClock>,
    settings: SettingsService,
    calendar: CalendarService,
}

fn setup_harness(now: DateTime<Utc>, timezone: &str) -> Harness {
    let dir = TempDirGuard::new("morrow_cal");
    let tz = timezone.to_string();
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), move || Some(tz))
            .expect("open test db"),
    );
    let clock = Arc::new(TestClock::new(now));
    let ids = Arc::new(UuidV7Generator);
    let settings = SettingsService::new(Arc::clone(&db), clock.clone());
    let calendar = CalendarService::new(db, clock.clone(), ids);
    Harness {
        _dir: dir,
        clock,
        settings,
        calendar,
    }
}

#[test]
fn all_day_single_and_multi_day_inclusive_range_queries() {
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap(), "UTC");

    let single = h
        .calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Dentist".into(),
            all_day: true,
            start_date: Some("2026-12-10".into()),
            location: Some("Downtown".into()),
            color: Some("#0ea5e9".into()),
            reminder_minutes: Some(30),
            ..Default::default()
        })
        .expect("create single");
    assert_eq!(single.start_date.as_deref(), Some("2026-12-10"));
    assert_eq!(single.end_date.as_deref(), Some("2026-12-10"));

    let multi = h
        .calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Offsite".into(),
            all_day: true,
            start_date: Some("2026-12-10".into()),
            end_date: Some("2026-12-12".into()),
            ..Default::default()
        })
        .expect("create multi");

    let dec_9 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-12-09".into(),
            range_end_date: "2026-12-09".into(),
            include_deleted: None,
        })
        .expect("dec 9");
    assert!(dec_9.is_empty());

    let dec_10 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-12-10".into(),
            range_end_date: "2026-12-10".into(),
            include_deleted: None,
        })
        .expect("dec 10");
    assert_eq!(dec_10.len(), 2);

    let dec_12 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-12-12".into(),
            range_end_date: "2026-12-12".into(),
            include_deleted: None,
        })
        .expect("dec 12");
    assert_eq!(dec_12.len(), 1);
    assert_eq!(dec_12[0].id, multi.id);

    let dec_13 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-12-13".into(),
            range_end_date: "2026-12-13".into(),
            include_deleted: None,
        })
        .expect("dec 13");
    assert!(dec_13.is_empty());
}

#[test]
fn timed_events_respect_configured_timezone_and_dst_boundaries() {
    let h = setup_harness(
        Utc.with_ymd_and_hms(2026, 3, 8, 12, 0, 0).unwrap(),
        "America/New_York",
    );

    // 2026-03-08 is US spring-forward day (EST -05:00 -> EDT -04:00 at 02:00).
    // 2026-03-08 23:30 EDT = 2026-03-09T03:30:00.000Z (still March 8 in New York, March 9 in UTC).
    let late_ny = h
        .calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Late NY Event".into(),
            all_day: false,
            start_at: Some("2026-03-09T03:30:00.000Z".into()),
            end_at: Some("2026-03-09T04:00:00.000Z".into()),
            ..Default::default()
        })
        .expect("create timed");

    // Zero-duration boundary at 2026-03-08 00:00 EST (2026-03-08T05:00:00.000Z)
    let midnight_point = h
        .calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Midnight Milestone".into(),
            all_day: false,
            start_at: Some("2026-03-08T05:00:00.000Z".into()),
            end_at: Some("2026-03-08T05:00:00.000Z".into()),
            ..Default::default()
        })
        .expect("create point");

    let mar_8 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-03-08".into(),
            range_end_date: "2026-03-08".into(),
            include_deleted: None,
        })
        .expect("mar 8");
    assert_eq!(mar_8.len(), 2);
    assert_eq!(mar_8[0].id, midnight_point.id);
    assert_eq!(mar_8[1].id, late_ny.id);

    // Half-open [start, end): ending at 2026-03-09T04:00:00.000Z (00:00 EDT on Mar 9) does NOT bleed into Mar 9.
    let mar_9 = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-03-09".into(),
            range_end_date: "2026-03-09".into(),
            include_deleted: None,
        })
        .expect("mar 9");
    assert!(mar_9.is_empty());

    // Also test a timezone with midnight DST gap (America/Sao_Paulo historical spring-forward)
    h.settings
        .update_settings(UpdateSettingsInput {
            timezone: Some("America/Sao_Paulo".into()),
            ..Default::default()
        })
        .expect("update tz");
    let _ = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2018-11-04".into(),
            range_end_date: "2018-11-04".into(),
            include_deleted: None,
        })
        .expect("midnight DST gap resolves cleanly");
}

#[test]
fn update_delete_restore_optimistic_concurrency_and_atomic_activity_history() {
    let h = setup_harness(Utc.with_ymd_and_hms(2026, 12, 9, 9, 0, 0).unwrap(), "UTC");

    let created = h
        .calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Team Sync".into(),
            description: Some("Weekly".into()),
            all_day: false,
            start_at: Some("2026-12-10T10:00:00.000Z".into()),
            end_at: Some("2026-12-10T11:00:00.000Z".into()),
            ..Default::default()
        })
        .expect("create");
    assert_eq!(created.version, 1);

    // No-op update must NOT increment version or insert an activity event
    h.clock
        .set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 5, 0).unwrap());
    let noop = h
        .calendar
        .update_calendar_event(UpdateCalendarEventInput {
            id: created.id.clone(),
            expected_version: 1,
            title: Some("Team Sync".into()),
            ..Default::default()
        })
        .expect("noop update");
    assert_eq!(noop.version, 1);
    assert_eq!(noop.updated_at, created.updated_at);
    let activity_after_noop = h
        .calendar
        .list_calendar_event_activity(&created.id)
        .expect("activity");
    assert_eq!(activity_after_noop.len(), 1);
    assert_eq!(activity_after_noop[0].event_type, "created");

    // Real update increments version and records "updated"
    h.clock
        .set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 10, 0).unwrap());
    let updated = h
        .calendar
        .update_calendar_event(UpdateCalendarEventInput {
            id: created.id.clone(),
            expected_version: 1,
            location: Some(Some("Room 4B".into())),
            description: Some(None),
            ..Default::default()
        })
        .expect("update");
    assert_eq!(updated.version, 2);
    assert_eq!(updated.location.as_deref(), Some("Room 4B"));
    assert!(updated.description.is_none());

    // Stale expected_version is rejected
    let stale_err = h.calendar.update_calendar_event(UpdateCalendarEventInput {
        id: created.id.clone(),
        expected_version: 1,
        title: Some("Stale".into()),
        ..Default::default()
    });
    assert!(matches!(stale_err, Err(AppError::Validation(_))));

    // Soft delete hides from get & range list, records "deleted"
    h.clock
        .set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 15, 0).unwrap());
    let deleted = h
        .calendar
        .delete_calendar_event(&created.id, 2)
        .expect("soft delete");
    assert_eq!(deleted.version, 3);
    assert!(deleted.deleted_at.is_some());
    assert!(matches!(
        h.calendar.get_calendar_event(&created.id),
        Err(AppError::NotFound(_))
    ));
    let listed = h
        .calendar
        .list_calendar_events_in_range(CalendarRangeQuery {
            range_start_date: "2026-12-10".into(),
            range_end_date: "2026-12-10".into(),
            include_deleted: None,
        })
        .expect("list after delete");
    assert!(listed.is_empty());

    // Restore brings it back, increments version, records "restored"
    h.clock
        .set(Utc.with_ymd_and_hms(2026, 12, 9, 9, 20, 0).unwrap());
    let restored = h
        .calendar
        .restore_calendar_event(&created.id, 3)
        .expect("restore");
    assert_eq!(restored.version, 4);
    assert!(restored.deleted_at.is_none());

    let activity = h
        .calendar
        .list_calendar_event_activity(&created.id)
        .expect("full activity");
    let types: Vec<&str> = activity.iter().map(|a| a.event_type.as_str()).collect();
    assert_eq!(types, vec!["created", "updated", "deleted", "restored"]);
    assert!(activity.iter().all(|a| a.entity_type == "calendar_event"));
}

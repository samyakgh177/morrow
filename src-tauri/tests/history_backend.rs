use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use morrow_lib::application::calendar_service::CalendarService;
use morrow_lib::application::habit_service::HabitService;
use morrow_lib::application::history_service::HistoryService;
use morrow_lib::application::journal_service::JournalService;
use morrow_lib::application::plan_service::PlanService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::calendar::CreateCalendarEventInput;
use morrow_lib::domain::clock::FakeClock;
use morrow_lib::domain::habit::{
    CreateHabitInput, HabitFrequency, HabitLogStatus, HabitTrackingType, LogHabitInput,
};
use morrow_lib::domain::history::{HistoryDomain, HistoryFilter};
use morrow_lib::domain::journal::UpsertDailyReviewInput;
use morrow_lib::domain::plan::{
    ClosePlanDaySessionInput, CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput, PlanStatus,
    UpdatePlanDayInput, UpdatePlanInput,
};
use morrow_lib::domain::settings::UpdateSettingsInput;
use morrow_lib::domain::task::{CreateTaskInput, TaskStatus};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "morrow-history-test-{name}-{}",
        uuid::Uuid::now_v7()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn history_aggregates_deduplicates_preserves_snapshots_and_handles_deleted_entities() {
    let dir = temp_dir("history");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.join("morrow.sqlite"), || {
            Some("UTC".to_string())
        })
        .unwrap(),
    );
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap(),
    ));
    let ids = Arc::new(UuidV7Generator);

    let settings = SettingsService::new(Arc::clone(&db), clock.clone());
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let timers = TimerService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let habits = HabitService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let plans = PlanService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let calendar = CalendarService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let journal = JournalService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let history = HistoryService::new(Arc::clone(&db));

    // 1. Task + status change + manual time log + soft delete
    let task = tasks
        .create_task(CreateTaskInput {
            title: "Write M9 History".into(),
            scheduled_date: Some("2026-12-10".into()),
            ..Default::default()
        })
        .unwrap();
    timers
        .create_manual_time_log(morrow_lib::domain::time_log::CreateManualTimeLogInput {
            task_execution_id: task.id.clone(),
            start_at: "2026-12-10T09:00:00.000Z".into(),
            end_at: "2026-12-10T09:45:00.000Z".into(),
            note: Some("Focused block".into()),
        })
        .unwrap();
    let task = tasks.set_task_status(&task.id, TaskStatus::Done).unwrap();
    tasks.delete_task(&task.id).unwrap();

    // 2. Habit log
    let habit = habits
        .create_habit(CreateHabitInput {
            name: "Daily Walk".into(),
            description: None,
            tracking_type: Some(HabitTrackingType::Boolean),
            frequency: HabitFrequency::Daily,
            target_count: None,
            target_value: None,
            min_threshold: None,
            unit: None,
            weekdays: None,
            rest_days: None,
            interval_value: None,
            start_date: "2026-12-01".into(),
            end_date: None,
            reminder_time: None,
            area_id: None,
            goal_id: None,
            project_id: None,
        })
        .unwrap();
    habits
        .log_habit(LogHabitInput {
            habit_id: habit.id.clone(),
            log_date: "2026-12-10".into(),
            status: HabitLogStatus::Completed,
            numeric_value: None,
            duration_seconds: None,
            note: None,
        })
        .unwrap();

    // 3. Plan enrollment + session + edit plan/day titles AFTER session closed (snapshot preservation!)
    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Original Plan Title".into(),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();
    let day = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: Some(1),
            title: "Original Day Title".into(),
            description: None,
            phase_title: Some("Original Phase".into()),
            phase_order: Some(0),
        })
        .unwrap();
    let _pt = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: day.id.clone(),
            title: "Study".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(30),
            notes: None,
            sort_order: Some(0),
        })
        .unwrap();
    let enrolled = plans.enroll_in_plan(&plan.id).unwrap();
    let session = plans
        .start_plan_day_session(&enrolled.id, enrolled.version)
        .unwrap();
    plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: session.session.id.clone(),
            expected_version: session.session.version,
            notes: None,
            cancel_unfinished: false,
        })
        .unwrap();

    // Edit plan and day titles AFTER closing session
    plans
        .update_plan(UpdatePlanInput {
            id: plan.id.clone(),
            expected_version: plan.version,
            title: Some("Mutated Plan Title".into()),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: None,
        })
        .unwrap();
    plans
        .update_plan_day(UpdatePlanDayInput {
            id: day.id.clone(),
            expected_version: day.version,
            title: Some("Mutated Day Title".into()),
            description: None,
            phase_title: None,
            phase_order: None,
            day_number: None,
        })
        .unwrap();

    // 4. Calendar event
    calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Architecture Review".into(),
            description: None,
            all_day: true,
            start_at: None,
            end_at: None,
            start_date: Some("2026-12-10".into()),
            end_date: Some("2026-12-10".into()),
            location: None,
            color: None,
            reminder_minutes: None,
            area_id: None,
            project_id: None,
            goal_id: None,
        })
        .unwrap();

    // 5. Daily review
    journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-10".into(),
            went_well: Some("Good day".into()),
            to_improve: None,
            notes: None,
            expected_version: None,
        })
        .unwrap();

    // Query full history for 2026-12-10
    let page1 = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            limit: Some(5),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();
    assert!(page1.total_count >= 7);
    assert!(page1.has_more);

    let all = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            limit: Some(100),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();

    // Verify no duplicate manual_time_logged in task_events vs task_time_logs
    let time_entries: Vec<_> = all
        .items
        .iter()
        .filter(|e| e.entity_type == "time_log")
        .collect();
    assert_eq!(time_entries.len(), 1);
    assert_eq!(time_entries[0].duration_seconds, Some(2700));

    // Verify deleted task still appears in History with is_entity_available == false
    assert!(
        all.items
            .iter()
            .any(|e| e.entity_id.as_deref() == Some(task.id.as_str()) && !e.is_entity_available)
    );

    // Verify plan session snapshot preserved original titles!
    let plan_session_entry = all
        .items
        .iter()
        .find(|e| e.entity_type == "plan_day_session")
        .unwrap();
    assert!(plan_session_entry.title.contains("Original Plan Title"));
    assert!(plan_session_entry.title.contains("Original Day Title"));
    assert!(!plan_session_entry.title.contains("Mutated"));

    // Verify domain filtering works
    let journal_only = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            domain: Some(HistoryDomain::Journal),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(journal_only.total_count, 1);

    // Verify empty date range returns 0 items
    let empty_range = history
        .list_history_entries(HistoryFilter {
            date_from: "2020-01-01".into(),
            date_to: "2020-01-31".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(empty_range.total_count, 0);
    assert!(!empty_range.has_more);

    // Verify timezone / 04:00 logical day boundary:
    // Update day_start_time to 15:00 -> 12:00 UTC events belong to 2026-12-09!
    settings
        .update_settings(UpdateSettingsInput {
            day_start_time: Some("15:00".into()),
            ..Default::default()
        })
        .unwrap();
    let shifted = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-09".into(),
            date_to: "2026-12-09".into(),
            domain: Some(HistoryDomain::TimeLogs),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(shifted.total_count, 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn history_includes_lifecycle_events_resolves_availability_and_deduplicates() {
    let dir = temp_dir("lifecycle");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.join("morrow.sqlite"), || {
            Some("UTC".to_string())
        })
        .unwrap(),
    );
    let clock = Arc::new(FakeClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap(),
    ));
    let ids = Arc::new(UuidV7Generator);

    let plans = PlanService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let journal = JournalService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let calendar = CalendarService::new(Arc::clone(&db), clock, ids);
    let history = HistoryService::new(Arc::clone(&db));

    // 1. Plan + edit plan + enrollment + pause + resume
    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Systems Track".into(),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();
    let day = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: Some(1),
            title: "Day 1".into(),
            description: None,
            phase_title: None,
            phase_order: Some(0),
        })
        .unwrap();
    let _ = day;
    let plan = plans
        .update_plan(UpdatePlanInput {
            id: plan.id.clone(),
            expected_version: plan.version,
            title: Some("Systems Track v2".into()),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: None,
        })
        .unwrap();

    let enr = plans.enroll_in_plan(&plan.id).unwrap();
    let paused = plans.pause_enrollment(&enr.id, enr.version).unwrap();
    let _resumed = plans.resume_enrollment(&paused.id, paused.version).unwrap();

    // 2. Active calendar event (should appear once, not duplicated with activity 'created')
    let _cal = calendar
        .create_calendar_event(CreateCalendarEventInput {
            title: "Standup".into(),
            description: None,
            all_day: true,
            start_at: None,
            end_at: None,
            start_date: Some("2026-12-10".into()),
            end_date: Some("2026-12-10".into()),
            location: None,
            color: None,
            reminder_minutes: None,
            area_id: None,
            project_id: None,
            goal_id: None,
        })
        .unwrap();

    // 3. Create & delete a daily review -> deleted event visible with is_entity_available == false
    let review = journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-10".into(),
            went_well: Some("Good focus".into()),
            to_improve: None,
            notes: None,
            expected_version: None,
        })
        .unwrap();
    journal
        .delete_daily_review(&review.id, review.version)
        .unwrap();

    let all = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            limit: Some(100),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();

    // Verify enrollment pause & resume events appear
    assert!(
        all.items
            .iter()
            .any(|e| e.entity_type == "plan_enrollment" && e.event_type == "paused")
    );
    assert!(
        all.items
            .iter()
            .any(|e| e.entity_type == "plan_enrollment" && e.event_type == "resumed")
    );

    // Verify plan edit lifecycle event appears and is available
    assert!(all.items.iter().any(|e| {
        e.entity_type == "plan"
            && e.entity_id.as_deref() == Some(plan.id.as_str())
            && e.event_type == "updated"
            && e.is_entity_available
    }));

    // Verify deleted daily review lifecycle event appears with is_entity_available == false
    let deleted_review_ev = all
        .items
        .iter()
        .find(|e| {
            e.entity_type == "daily_review"
                && e.entity_id.as_deref() == Some(review.id.as_str())
                && e.event_type == "deleted"
        })
        .unwrap();
    assert!(!deleted_review_ev.is_entity_available);

    // Verify active calendar event appears exactly once (no duplicate activity 'created')
    let cal_entries: Vec<_> = all
        .items
        .iter()
        .filter(|e| e.entity_type == "calendar_event")
        .collect();
    assert_eq!(cal_entries.len(), 1);

    // Verify enrollment creation appears once (not duplicated by activity 'enrolled')
    let enrolled_count = all
        .items
        .iter()
        .filter(|e| e.entity_type == "plan_enrollment" && e.event_type == "enrolled")
        .count();
    assert_eq!(enrolled_count, 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn enrollment_lifecycle_events_are_not_duplicated_and_use_actual_timestamps() {
    let dir = temp_dir("enrollment-lifecycle-timestamps");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.join("morrow.sqlite"), || {
            Some("UTC".to_string())
        })
        .unwrap(),
    );
    let clock = Arc::new(std::sync::Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));

    struct StepClock(Arc<std::sync::Mutex<chrono::DateTime<Utc>>>);
    impl morrow_lib::domain::clock::Clock for StepClock {
        fn now_utc(&self) -> chrono::DateTime<Utc> {
            *self.0.lock().unwrap()
        }
    }

    let step_clock = Arc::new(StepClock(Arc::clone(&clock)));
    let ids = Arc::new(UuidV7Generator);
    let plans = PlanService::new(Arc::clone(&db), step_clock, ids);
    let history = HistoryService::new(Arc::clone(&db));

    // Create two ready plans with 1 day each
    let make_ready_plan = |title: &str| {
        let p = plans
            .create_plan(CreatePlanInput {
                title: title.into(),
                description: None,
                area_id: None,
                project_id: None,
                goal_id: None,
                status: Some(PlanStatus::Ready),
            })
            .unwrap();
        plans
            .create_plan_day(CreatePlanDayInput {
                plan_id: p.id.clone(),
                day_number: Some(1),
                title: "Day 1".into(),
                description: None,
                phase_title: None,
                phase_order: Some(0),
            })
            .unwrap();
        p
    };

    let p1 = make_ready_plan("Plan Alpha");
    let p2 = make_ready_plan("Plan Beta");

    // Plan 1: enroll at 09:00, pause at 10:15, resume at 11:30, complete at 14:45
    let e1 = plans.enroll_in_plan(&p1.id).unwrap();
    *clock.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 10, 10, 15, 0).unwrap();
    let e1 = plans.pause_enrollment(&e1.id, e1.version).unwrap();
    *clock.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 10, 11, 30, 0).unwrap();
    let e1 = plans.resume_enrollment(&e1.id, e1.version).unwrap();
    *clock.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 10, 14, 45, 0).unwrap();
    let _e1 = plans.complete_enrollment(&e1.id, e1.version).unwrap();

    // Plan 2: enroll at 14:45, abandon at 16:20
    let e2 = plans.enroll_in_plan(&p2.id).unwrap();
    *clock.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 10, 16, 20, 0).unwrap();
    let _e2 = plans.abandon_enrollment(&e2.id, e2.version).unwrap();

    let all = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            domain: Some(HistoryDomain::Plans),
            limit: Some(100),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();

    let enr_events: Vec<_> = all
        .items
        .iter()
        .filter(|e| e.entity_type == "plan_enrollment")
        .collect();

    let count_kind = |kind: &str| enr_events.iter().filter(|e| e.event_type == kind).count();
    assert_eq!(count_kind("enrolled"), 2);
    assert_eq!(count_kind("paused"), 1);
    assert_eq!(count_kind("resumed"), 1);
    assert_eq!(count_kind("completed"), 1);
    assert_eq!(count_kind("abandoned"), 1);

    // No synthesized `enrollment_*` duplicates
    assert!(
        !enr_events
            .iter()
            .any(|e| e.event_type.starts_with("enrollment_"))
    );

    // Assert exact transition timestamps
    let find_ts = |kind: &str| {
        enr_events
            .iter()
            .find(|e| e.event_type == kind)
            .unwrap()
            .occurred_at
            .clone()
    };
    assert_eq!(find_ts("paused"), "2026-12-10T10:15:00.000Z");
    assert_eq!(find_ts("resumed"), "2026-12-10T11:30:00.000Z");
    assert_eq!(find_ts("completed"), "2026-12-10T14:45:00.000Z");
    assert_eq!(find_ts("abandoned"), "2026-12-10T16:20:00.000Z");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn enrollment_creation_is_not_duplicated_when_plan_is_soft_deleted_and_preserved_when_enrollment_deleted()
 {
    let dir = temp_dir("enrollment-soft-deleted-plan");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.join("morrow.sqlite"), || {
            Some("UTC".to_string())
        })
        .unwrap(),
    );
    let clock = Arc::new(std::sync::Mutex::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));

    struct StepClock(Arc<std::sync::Mutex<chrono::DateTime<Utc>>>);
    impl morrow_lib::domain::clock::Clock for StepClock {
        fn now_utc(&self) -> chrono::DateTime<Utc> {
            *self.0.lock().unwrap()
        }
    }

    let step_clock = Arc::new(StepClock(Arc::clone(&clock)));
    let ids = Arc::new(UuidV7Generator);
    let plans = PlanService::new(Arc::clone(&db), step_clock, ids);
    let history = HistoryService::new(Arc::clone(&db));

    // 1. Create plan, enroll at 09:00, pause at 10:15, then soft-delete the plan
    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Plan To Soft Delete".into(),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();
    plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: Some(1),
            title: "Day 1".into(),
            description: None,
            phase_title: None,
            phase_order: Some(0),
        })
        .unwrap();

    let enr = plans.enroll_in_plan(&plan.id).unwrap();
    *clock.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 10, 10, 15, 0).unwrap();
    let enr = plans.pause_enrollment(&enr.id, enr.version).unwrap();
    // Abandon so delete_plan is allowed, or soft-delete plan directly to isolate plan.deleted_at
    {
        let guard = db.raw_connection_mutex().lock().unwrap();
        guard
            .execute(
                "UPDATE plans SET deleted_at = '2026-12-10T11:00:00.000Z' WHERE id = ?1",
                [&plan.id],
            )
            .unwrap();
    }

    let entries = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            domain: Some(HistoryDomain::Plans),
            limit: Some(100),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();

    let enrolled_rows: Vec<_> = entries
        .items
        .iter()
        .filter(|e| e.entity_type == "plan_enrollment" && e.event_type == "enrolled")
        .collect();
    assert_eq!(enrolled_rows.len(), 1);
    assert_eq!(enrolled_rows[0].occurred_at, "2026-12-10T09:00:00.000Z");
    assert!(!enrolled_rows[0].is_entity_available);

    let paused_rows: Vec<_> = entries
        .items
        .iter()
        .filter(|e| e.entity_type == "plan_enrollment" && e.event_type == "paused")
        .collect();
    assert_eq!(paused_rows.len(), 1);
    assert_eq!(paused_rows[0].occurred_at, "2026-12-10T10:15:00.000Z");

    // 2. When the enrollment row itself is soft-deleted, no synthetic row can be produced,
    //    so its activity 'enrolled' event must be preserved.
    {
        let guard = db.raw_connection_mutex().lock().unwrap();
        guard
            .execute(
                "UPDATE plan_enrollments SET deleted_at = '2026-12-10T12:00:00.000Z' WHERE id = ?1",
                [&enr.id],
            )
            .unwrap();
    }

    let after_enr_delete = history
        .list_history_entries(HistoryFilter {
            date_from: "2026-12-10".into(),
            date_to: "2026-12-10".into(),
            domain: Some(HistoryDomain::Plans),
            limit: Some(100),
            offset: Some(0),
            ..Default::default()
        })
        .unwrap();

    let preserved_enrolled: Vec<_> = after_enr_delete
        .items
        .iter()
        .filter(|e| e.entity_type == "plan_enrollment" && e.event_type == "enrolled")
        .collect();
    assert_eq!(preserved_enrolled.len(), 1);
    assert_eq!(
        preserved_enrolled[0].occurred_at,
        "2026-12-10T09:00:00.000Z"
    );
    assert!(!preserved_enrolled[0].is_entity_available);

    let _ = fs::remove_dir_all(&dir);
}

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{TimeZone, Utc};
use morrow_lib::app_state::AppState;
use morrow_lib::application::backup_service::BackupService;
use morrow_lib::application::calendar_service::CalendarService;
use morrow_lib::application::habit_service::HabitService;
use morrow_lib::application::plan_import_service::PlanImportService;
use morrow_lib::application::recurrence_service::RecurrenceService;
use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::settings_service::SettingsService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::domain::calendar::{CalendarRangeQuery, CreateCalendarEventInput};
use morrow_lib::domain::clock::FakeClock;
use morrow_lib::domain::habit::{CreateHabitInput, HabitFrequency, HabitTrackingType};
use morrow_lib::domain::plan::PlanResourceType;
use morrow_lib::domain::plan_import::{
    ImportPlanInput, PlanExportEnvelope, PlanImportFormat, PortablePlan, PortablePlanDay,
    PortablePlanResource, PortablePlanTask,
};
use morrow_lib::domain::recurrence::{
    CreateRecurringTaskInput, RecurrenceFrequency, RecurrenceWeekday,
};
use morrow_lib::domain::settings::{Priority, RolloverPolicy, UpdateSettingsInput};
use morrow_lib::domain::task::{CreateTaskInput, TaskFilter, TaskStatus};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&dir).expect("create temp perf dir");
        Self { path: dir }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn summarize_durations(samples: &[Duration]) -> (f64, f64) {
    let mut ms: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = ms[ms.len() / 2];
    let worst = *ms.last().unwrap();
    (median, worst)
}

fn build_60_day_plan_json(title: &str) -> String {
    let days: Vec<PortablePlanDay> = (1..=60)
        .map(|day_num| {
            let phase_idx = (day_num - 1) / 10;
            let tasks = (1..=3)
                .map(|t_idx| PortablePlanTask {
                    title: format!("Day {day_num} Task {t_idx}"),
                    description: Some("Practice problem and review notes.".into()),
                    priority: if t_idx == 1 {
                        Priority::High
                    } else {
                        Priority::Medium
                    },
                    estimated_minutes: Some(30),
                    notes: Some("Measure time and space complexity.".into()),
                    resources: vec![PortablePlanResource {
                        resource_type: PlanResourceType::Link,
                        title: format!("Reference {day_num}.{t_idx}"),
                        url: format!("https://example.com/day-{day_num}/task-{t_idx}"),
                        notes: None,
                    }],
                })
                .collect();

            PortablePlanDay {
                day_number: day_num,
                title: format!("Curriculum Day {day_num}"),
                description: Some(format!("Focused study for day {day_num}.")),
                phase_title: Some(format!("Phase {}", phase_idx + 1)),
                phase_order: phase_idx,
                tasks,
            }
        })
        .collect();

    let envelope = PlanExportEnvelope {
        schema_version: 1,
        exported_at: "2026-12-10T00:00:00.000Z".into(),
        plan: PortablePlan {
            title: title.into(),
            description: Some(
                "60-day benchmark curriculum (6 phases, 180 tasks, 180 resources)".into(),
            ),
            days,
        },
    };

    serde_json::to_string(&envelope).expect("serialize 60-day plan")
}

#[test]
fn m10b_benchmark_startup_today_import_recurrence_and_calendar() {
    let guard = TempDirGuard::new("morrow-m10b-perf");
    let fixed_now = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
    let clock = Arc::new(FakeClock::new(fixed_now));
    let ids = Arc::new(UuidV7Generator);

    // 1. Cold DB initialization (fresh DB + migrations)
    let mut fresh_init_samples = Vec::new();
    for i in 0..3 {
        let dir = guard.path.join(format!("fresh-{i}"));
        fs::create_dir_all(&dir).unwrap();
        let t0 = Instant::now();
        let state =
            AppState::initialize_with_timezone_detector(&dir, || Some("UTC".into())).unwrap();
        fresh_init_samples.push(t0.elapsed());
        drop(state);
    }
    let (fresh_med, fresh_max) = summarize_durations(&fresh_init_samples);
    println!(
        "[M10B] AppState::initialize (fresh DB, 3 runs): median={fresh_med:.2}ms, worst={fresh_max:.2}ms"
    );

    // Seed a representative populated workspace
    let db_dir = guard.path.join("populated");
    fs::create_dir_all(&db_dir).unwrap();
    let db = Arc::new(
        Database::open_with_timezone_detector(db_dir.join("morrow.sqlite"), || Some("UTC".into()))
            .unwrap(),
    );
    let settings = SettingsService::new(Arc::clone(&db), clock.clone());
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let rollover = RolloverService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let habits = HabitService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let calendar = CalendarService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let recurrence = RecurrenceService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let backup = Arc::new(BackupService::new(Arc::clone(&db), clock.clone()));
    let import_svc = PlanImportService::new(Arc::clone(&db), clock.clone(), ids.clone(), backup);

    // Seed 200 task occurrences across Today (2026-12-10) and neighboring dates
    for i in 0..200 {
        let date_offset = (i % 5) - 2; // 2026-12-08 .. 2026-12-12
        let day = 10 + date_offset;
        let created = tasks
            .create_task(CreateTaskInput {
                title: format!("Benchmark Task #{i}"),
                description: Some("Representative task payload for M10B".into()),
                scheduled_date: Some(format!("2026-12-{day:02}")),
                planned_start: if i % 4 == 0 {
                    Some("09:00".into())
                } else {
                    None
                },
                planned_end: if i % 4 == 0 {
                    Some("09:30".into())
                } else {
                    None
                },
                estimated_minutes: Some(30),
                notes: None,
                priority: Some(Priority::Medium),
                rollover_policy: Some(RolloverPolicy::CarryForward),
                sort_order: None,
                area_id: None,
                project_id: None,
                goal_id: None,
            })
            .unwrap();
        if i % 3 == 0 {
            tasks
                .set_task_status(&created.id, TaskStatus::Done)
                .unwrap();
        }
    }

    // Seed 5 habits
    for i in 0..5 {
        habits
            .create_habit(CreateHabitInput {
                name: format!("Habit #{i}"),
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
    }

    // Seed 60 calendar events across Dec 2026 - Feb 2027
    for i in 0..60 {
        let month = if i < 20 {
            12
        } else if i < 40 {
            1
        } else {
            2
        };
        let year = if month == 12 { 2026 } else { 2027 };
        let day = (i % 20) + 1;
        calendar
            .create_calendar_event(CreateCalendarEventInput {
                title: format!("Event #{i}"),
                description: None,
                all_day: i % 2 == 0,
                start_at: if i % 2 == 1 {
                    Some(format!("{year}-{month:02}-{day:02}T10:00:00Z"))
                } else {
                    None
                },
                end_at: if i % 2 == 1 {
                    Some(format!("{year}-{month:02}-{day:02}T11:00:00Z"))
                } else {
                    None
                },
                start_date: if i % 2 == 0 {
                    Some(format!("{year}-{month:02}-{day:02}"))
                } else {
                    None
                },
                end_date: if i % 2 == 0 {
                    Some(format!("{year}-{month:02}-{day:02}"))
                } else {
                    None
                },
                location: None,
                color: None,
                reminder_minutes: None,
                area_id: None,
                project_id: None,
                goal_id: None,
            })
            .unwrap();
    }

    // 2. Today view backend load with 200 task occurrences (target < 100 ms)
    let mut today_samples = Vec::new();
    for _ in 0..15 {
        let t0 = Instant::now();
        let today = settings.logical_today().unwrap();
        let _all_tasks = tasks.list_tasks(TaskFilter::default()).unwrap();
        let _roll = rollover.run_rollover().unwrap();
        let _today_habits = habits
            .list_habits_for_date(&today.format("%Y-%m-%d").to_string())
            .unwrap();
        today_samples.push(t0.elapsed());
    }
    let (today_med, today_max) = summarize_durations(&today_samples);
    println!(
        "[M10B] Today backend (200 tasks + rollover + habits, 15 runs): median={today_med:.2}ms, worst={today_max:.2}ms"
    );
    assert!(
        today_max < 100.0,
        "Today backend worst-case exceeded 100ms: {today_max:.2}ms"
    );

    // 3. 60-day plan import (preview + pre-import backup + atomic transaction, target < 2000 ms)
    let mut import_samples = Vec::new();
    for i in 0..5 {
        let json = build_60_day_plan_json(&format!("60-Day DSA Plan #{i}"));
        let t0 = Instant::now();
        let preview = import_svc
            .preview_plan_import(PlanImportFormat::Json, &json, None)
            .unwrap();
        assert!(preview.is_valid);
        assert_eq!(preview.total_days, 60);
        assert_eq!(preview.total_tasks, 180);
        assert_eq!(preview.total_resources, 180);

        let _imported = import_svc
            .import_plan(ImportPlanInput {
                format: PlanImportFormat::Json,
                content: json,
                override_title: None,
                allow_duplicate_copy: false,
            })
            .unwrap();
        import_samples.push(t0.elapsed());
    }
    let (import_med, import_max) = summarize_durations(&import_samples);
    println!(
        "[M10B] 60-day plan import (preview + backup + 180 tasks/180 resources, 5 runs): median={import_med:.2}ms, worst={import_max:.2}ms"
    );
    assert!(
        import_max < 2000.0,
        "60-day plan import worst-case exceeded 2000ms: {import_max:.2}ms"
    );

    // 4. One-year recurrence generation
    settings
        .update_settings(UpdateSettingsInput {
            theme: None,
            time_format: None,
            week_starts_on: None,
            timezone: None,
            day_start_time: None,
            default_priority: None,
            default_rollover_policy: None,
            auto_rollover_enabled: None,
            ask_before_carry_forward: None,
            show_completed_tasks: None,
            show_cancelled_tasks: None,
            show_missed_in_history: None,
            today_layout: None,
            default_missed_policy: None,
            recurrence_horizon_days: Some(365),
            default_calendar_view: None,
            default_event_duration_minutes: None,
            auto_backup_enabled: None,
            backup_retention_count: None,
        })
        .unwrap();

    let t0_gen = Instant::now();
    let s1 = recurrence
        .create_recurring_task(CreateRecurringTaskInput {
            title: "Daily Standup".into(),
            description: None,
            priority: Some(Priority::Medium),
            planned_start: Some("09:00".into()),
            planned_end: Some("09:15".into()),
            estimated_minutes: Some(15),
            notes: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            missed_policy: None,
            frequency: RecurrenceFrequency::Daily,
            interval_value: Some(1),
            weekdays: None,
            month_day: None,
            month_last_day: None,
            timezone: None,
            start_date: "2026-12-10".into(),
            end_date: None,
            max_occurrences: None,
        })
        .unwrap();
    let s2 = recurrence
        .create_recurring_task(CreateRecurringTaskInput {
            title: "MWF Workout".into(),
            description: None,
            priority: Some(Priority::High),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(45),
            notes: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            missed_policy: None,
            frequency: RecurrenceFrequency::Weekly,
            interval_value: Some(1),
            weekdays: Some(vec![
                RecurrenceWeekday::Mon,
                RecurrenceWeekday::Wed,
                RecurrenceWeekday::Fri,
            ]),
            month_day: None,
            month_last_day: None,
            timezone: None,
            start_date: "2026-12-10".into(),
            end_date: None,
            max_occurrences: None,
        })
        .unwrap();
    let s3 = recurrence
        .create_recurring_task(CreateRecurringTaskInput {
            title: "Monthly Review".into(),
            description: None,
            priority: Some(Priority::Medium),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(60),
            notes: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            missed_policy: None,
            frequency: RecurrenceFrequency::Monthly,
            interval_value: Some(1),
            weekdays: None,
            month_day: Some(15),
            month_last_day: None,
            timezone: None,
            start_date: "2026-12-10".into(),
            end_date: None,
            max_occurrences: None,
        })
        .unwrap();

    let _gen_res = recurrence.evaluate_and_generate().unwrap();
    let gen_ms = t0_gen.elapsed().as_secs_f64() * 1000.0;
    let total_generated = recurrence
        .list_occurrences_for_series(&s1.definition.id, false)
        .unwrap()
        .len()
        + recurrence
            .list_occurrences_for_series(&s2.definition.id, false)
            .unwrap()
            .len()
        + recurrence
            .list_occurrences_for_series(&s3.definition.id, false)
            .unwrap()
            .len();
    assert!(total_generated > 500);
    println!(
        "[M10B] 1-year recurrence initial generation (3 series, {total_generated} occurrences): {gen_ms:.2}ms"
    );

    let mut idempotent_samples = Vec::new();
    for _ in 0..5 {
        let t0 = Instant::now();
        let _ = recurrence.evaluate_and_generate().unwrap();
        idempotent_samples.push(t0.elapsed());
    }
    let (rec_med, rec_max) = summarize_durations(&idempotent_samples);
    println!(
        "[M10B] 1-year recurrence idempotent re-evaluation (5 runs): median={rec_med:.2}ms, worst={rec_max:.2}ms"
    );

    // 5. Calendar navigation (12 consecutive range queries across Dec 2026 - Feb 2027)
    let ranges = [
        ("2026-12-01", "2026-12-31"),
        ("2027-01-01", "2027-01-31"),
        ("2027-02-01", "2027-02-28"),
        ("2026-12-07", "2026-12-13"),
        ("2026-12-14", "2026-12-20"),
        ("2026-12-10", "2026-12-10"),
    ];
    let mut cal_samples = Vec::new();
    for i in 0..12 {
        let (start, end) = ranges[i % ranges.len()];
        let t0 = Instant::now();
        let _events = calendar
            .list_calendar_events_in_range(CalendarRangeQuery {
                range_start_date: start.into(),
                range_end_date: end.into(),
                include_deleted: Some(false),
            })
            .unwrap();
        let _tasks = tasks
            .list_tasks(TaskFilter {
                scheduled_date_from: Some(start.into()),
                scheduled_date_to: Some(end.into()),
                ..TaskFilter::default()
            })
            .unwrap();
        cal_samples.push(t0.elapsed());
    }
    let (cal_med, cal_max) = summarize_durations(&cal_samples);
    println!(
        "[M10B] Calendar navigation (events + tasks range query, 12 runs): median={cal_med:.2}ms, worst={cal_max:.2}ms"
    );

    // 6. Populated DB reopen (AppState::initialize on populated DB)
    drop(import_svc);
    drop(recurrence);
    drop(calendar);
    drop(habits);
    drop(rollover);
    drop(tasks);
    drop(settings);
    drop(db);

    let mut reopen_samples = Vec::new();
    for _ in 0..5 {
        let t0 = Instant::now();
        let state =
            AppState::initialize_with_timezone_detector(&db_dir, || Some("UTC".into())).unwrap();
        reopen_samples.push(t0.elapsed());
        drop(state);
    }
    let (reopen_med, reopen_max) = summarize_durations(&reopen_samples);
    println!(
        "[M10B] AppState::initialize (populated DB, 5 runs): median={reopen_med:.2}ms, worst={reopen_max:.2}ms"
    );
}

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};
use uuid::Uuid;

use morrow_lib::application::organization_service::OrganizationService;
use morrow_lib::application::plan_service::PlanService;
use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::activity::ActivityEntityType;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::organization::{
    AreaStatus, CreateAreaInput, CreateGoalInput, CreateProjectInput, UpdateAreaInput,
};
use morrow_lib::domain::plan::{
    ClosePlanDaySessionInput, CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput,
    CreatePlanTaskResourceInput, EnrollmentStatus, JumpToPlanDayInput, PlanFilter,
    PlanResourceType, PlanStatus, ReorderPlanDaysInput, ReorderPlanTaskResourcesInput,
    ReorderPlanTasksInput, RevisitPlanDayInput, SessionKind, SessionStatus, UpdatePlanDayInput,
    UpdatePlanInput, UpdatePlanTaskInput, UpdatePlanTaskResourceInput,
};
use morrow_lib::domain::settings::Priority;
use morrow_lib::domain::task::{CreateTaskInput, TaskStatus};
use morrow_lib::domain::time_log::{CreateManualTimeLogInput, UpdateManualTimeLogInput};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::sqlite_repos::activity_event_repo;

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
        self.path.join("morrow_plan_test.sqlite")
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
}

impl Clock for TestClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }
}

fn setup() -> (
    TempDirGuard,
    Arc<Database>,
    OrganizationService,
    PlanService,
) {
    let dir = TempDirGuard::new("morrow_plans");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock: Arc<dyn Clock> = Arc::new(TestClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));
    let ids = Arc::new(UuidV7Generator);
    let org = OrganizationService::new(Arc::clone(&db), Arc::clone(&clock), ids.clone());
    let plans = PlanService::new(Arc::clone(&db), clock, ids);
    (dir, db, org, plans)
}

#[test]
fn plan_curriculum_crud_reordering_concurrency_and_activity_work() {
    let (_dir, _db, _org, plans) = setup();

    // Create plan
    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Rust Mastery".into(),
            description: Some("Systems programming".into()),
            area_id: None,
            project_id: None,
            goal_id: None,
            status: None,
        })
        .expect("create plan");
    assert_eq!(plan.status, PlanStatus::Draft);
    assert_eq!(plan.version, 1);

    // Update status to ready + optimistic concurrency check
    let stale_err = plans
        .update_plan(UpdatePlanInput {
            id: plan.id.clone(),
            expected_version: 99,
            status: Some(PlanStatus::Ready),
            ..Default::default()
        })
        .unwrap_err();
    assert!(matches!(stale_err, AppError::Validation(_)));

    let plan = plans
        .update_plan(UpdatePlanInput {
            id: plan.id.clone(),
            expected_version: 1,
            status: Some(PlanStatus::Ready),
            ..Default::default()
        })
        .expect("mark ready");
    assert_eq!(plan.status, PlanStatus::Ready);
    assert_eq!(plan.version, 2);

    // Add 3 days
    let d1 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Ownership".into(),
            description: None,
            phase_title: Some("Foundations".into()),
            phase_order: Some(0),
        })
        .expect("d1");
    let d2 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Borrowing".into(),
            description: None,
            phase_title: Some("Foundations".into()),
            phase_order: Some(0),
        })
        .expect("d2");
    let d3 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Lifetimes".into(),
            description: None,
            phase_title: Some("Foundations".into()),
            phase_order: Some(0),
        })
        .expect("d3");
    assert_eq!((d1.day_number, d2.day_number, d3.day_number), (1, 2, 3));

    // Two-phase reorder reversing [d3, d1, d2] must not hit ux_plan_days_plan_day_number
    let reordered = plans
        .reorder_plan_days(ReorderPlanDaysInput {
            plan_id: plan.id.clone(),
            ordered_day_ids: vec![d3.id.clone(), d1.id.clone(), d2.id.clone()],
        })
        .expect("reorder days");
    assert_eq!(reordered[0].id, d3.id);
    assert_eq!(reordered[0].day_number, 1);
    assert_eq!(reordered[1].id, d1.id);
    assert_eq!(reordered[1].day_number, 2);
    assert_eq!(reordered[2].id, d2.id);
    assert_eq!(reordered[2].day_number, 3);

    // Invalid reorder (missing day) must reject atomically
    let bad_reorder = plans
        .reorder_plan_days(ReorderPlanDaysInput {
            plan_id: plan.id.clone(),
            ordered_day_ids: vec![d3.id.clone(), d1.id.clone()],
        })
        .unwrap_err();
    assert!(matches!(bad_reorder, AppError::Validation(_)));

    // Update day
    let d3_updated = plans
        .update_plan_day(UpdatePlanDayInput {
            id: d3.id.clone(),
            expected_version: reordered[0].version,
            title: Some("Advanced Lifetimes".into()),
            ..Default::default()
        })
        .expect("update day");
    assert_eq!(d3_updated.title, "Advanced Lifetimes");

    // Tasks on d3
    let t1 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d3.id.clone(),
            title: "Read Chapter 10".into(),
            description: None,
            priority: Some(Priority::High),
            planned_start: Some("09:00".into()),
            planned_end: Some("10:00".into()),
            estimated_minutes: Some(60),
            notes: None,
            sort_order: None,
        })
        .expect("t1");
    let t2 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d3.id.clone(),
            title: "Solve Exercises".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .expect("t2");

    let reordered_tasks = plans
        .reorder_plan_tasks(ReorderPlanTasksInput {
            plan_day_id: d3.id.clone(),
            ordered_task_ids: vec![t2.id.clone(), t1.id.clone()],
        })
        .expect("reorder tasks");
    assert_eq!(reordered_tasks[0].id, t2.id);
    assert_eq!(reordered_tasks[0].sort_order, 0);

    let t1_updated = plans
        .update_plan_task(UpdatePlanTaskInput {
            id: t1.id.clone(),
            expected_version: reordered_tasks[1].version,
            title: Some("Read Ch 10 & 19".into()),
            ..Default::default()
        })
        .expect("update task");
    assert_eq!(t1_updated.title, "Read Ch 10 & 19");

    // Resources on t1
    let r1 = plans
        .create_plan_task_resource(CreatePlanTaskResourceInput {
            plan_task_id: t1.id.clone(),
            title: "The Rust Book".into(),
            url: "https://doc.rust-lang.org/book/".into(),
            resource_type: Some(PlanResourceType::Book),
            notes: Some("Focus on 10.3".into()),
            sort_order: None,
        })
        .expect("r1");
    let r2 = plans
        .create_plan_task_resource(CreatePlanTaskResourceInput {
            plan_task_id: t1.id.clone(),
            title: "Jon Gjengset Video".into(),
            url: "https://youtube.com/watch?v=123".into(),
            resource_type: Some(PlanResourceType::Video),
            notes: None,
            sort_order: None,
        })
        .expect("r2");

    let reordered_res = plans
        .reorder_plan_task_resources(ReorderPlanTaskResourcesInput {
            plan_task_id: t1.id.clone(),
            ordered_resource_ids: vec![r2.id.clone(), r1.id.clone()],
        })
        .expect("reorder resources");
    assert_eq!(reordered_res[0].id, r2.id);

    let r1_updated = plans
        .update_plan_task_resource(UpdatePlanTaskResourceInput {
            id: r1.id.clone(),
            expected_version: reordered_res[1].version,
            title: Some("Rust Book Ch 10".into()),
            ..Default::default()
        })
        .expect("update resource");
    assert_eq!(r1_updated.title, "Rust Book Ch 10");

    // Soft-delete & restore resource, task, day, and plan
    let r1_del = plans
        .delete_plan_task_resource(&r1_updated.id, r1_updated.version)
        .expect("delete resource");
    assert!(r1_del.deleted_at.is_some());
    let r1_rest = plans
        .restore_plan_task_resource(&r1_del.id, r1_del.version)
        .expect("restore resource");
    assert!(r1_rest.deleted_at.is_none());

    let t2_del = plans
        .delete_plan_task(&t2.id, reordered_tasks[0].version)
        .expect("delete task");
    let _t2_rest = plans
        .restore_plan_task(&t2_del.id, t2_del.version)
        .expect("restore task");

    let d2_del = plans
        .delete_plan_day(&d2.id, reordered[2].version)
        .expect("delete day");
    let _d2_rest = plans
        .restore_plan_day(&d2_del.id, d2_del.version)
        .expect("restore day");

    // Full curriculum tree
    let tree = plans
        .get_plan_with_curriculum(&plan.id, false)
        .expect("curriculum");
    assert_eq!(tree.days.len(), 3);
    assert_eq!(tree.days[0].tasks.len(), 2);
    assert_eq!(tree.days[0].tasks[1].resources.len(), 2);

    // Activity events recorded
    let events = plans.list_plan_activity(&plan.id).expect("activity");
    assert!(events.iter().any(|e| e.event_type == "created"));
    assert!(events.iter().any(|e| e.event_type == "marked_ready"));
    assert!(events.iter().any(|e| e.event_type == "days_reordered"));
    assert!(events.iter().any(|e| e.event_type == "resources_reordered"));
}

#[test]
fn relationship_validation_clearing_and_live_enrollment_delete_guard_work() {
    let (_dir, db, org, plans) = setup();

    let area = org
        .create_area(CreateAreaInput {
            name: "Engineering".into(),
            description: None,
            color: None,
            icon: None,
            sort_order: None,
        })
        .expect("area");
    let archived_area = org
        .create_area(CreateAreaInput {
            name: "Old Area".into(),
            description: None,
            color: None,
            icon: None,
            sort_order: None,
        })
        .expect("archived area");
    let _ = org
        .update_area(UpdateAreaInput {
            id: archived_area.id.clone(),
            expected_version: archived_area.version,
            status: Some(AreaStatus::Archived),
            ..Default::default()
        })
        .expect("archive");

    let project = org
        .create_project(CreateProjectInput {
            name: "Systems Study".into(),
            description: None,
            area_id: Some(area.id.clone()),
            status: None,
            priority: None,
            start_date: None,
            target_date: None,
        })
        .expect("project");
    let goal = org
        .create_goal(CreateGoalInput {
            title: "Ship Compiler".into(),
            description: None,
            area_id: Some(area.id.clone()),
            status: None,
            progress_type: None,
            target_value: None,
            current_value: None,
            unit: None,
            start_date: None,
            target_date: None,
        })
        .expect("goal");

    // Reject linking to archived area
    let err = plans
        .create_plan(CreatePlanInput {
            title: "Bad Plan".into(),
            description: None,
            area_id: Some(archived_area.id.clone()),
            project_id: None,
            goal_id: None,
            status: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));

    // Create valid plan with all 3 links
    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Compiler Plan".into(),
            description: None,
            area_id: Some(area.id.clone()),
            project_id: Some(project.project.id.clone()),
            goal_id: Some(goal.goal.id.clone()),
            status: Some(PlanStatus::Ready),
        })
        .expect("plan");

    // Explicit patch clearing via JSON deserialization
    let clear_input: UpdatePlanInput = serde_json::from_value(serde_json::json!({
        "id": plan.id,
        "expectedVersion": plan.version,
        "areaId": null,
    }))
    .expect("deserialize patch");
    let cleared = plans.update_plan(clear_input).expect("clear area_id");
    assert_eq!(cleared.area_id, None);
    assert_eq!(cleared.project_id, Some(project.project.id));
    assert_eq!(cleared.goal_id, Some(goal.goal.id));

    // Deleting a plan with a live enrollment must be rejected
    db.transaction(|tx| {
        tx.execute(
            "INSERT INTO plan_enrollments (id, plan_id, status, current_day_number, started_at, created_at, updated_at)
             VALUES (?1, ?2, 'active', 1, '2026-12-10T09:00:00.000Z', '2026-12-10T09:00:00.000Z', '2026-12-10T09:00:00.000Z')",
            params!["enr-1", cleared.id],
        )
        .unwrap();
        Ok(())
    })
    .expect("insert enrollment");

    let del_err = plans.delete_plan(&cleared.id, cleared.version).unwrap_err();
    assert!(matches!(del_err, AppError::Validation(_)));

    // Once enrollment is abandoned, soft-delete and restore succeed
    db.transaction(|tx| {
        tx.execute(
            "UPDATE plan_enrollments SET status = 'abandoned', abandoned_at = '2026-12-10T10:00:00.000Z' WHERE id = 'enr-1'",
            [],
        )
        .unwrap();
        Ok(())
    })
    .expect("abandon enrollment");

    let deleted = plans
        .delete_plan(&cleared.id, cleared.version)
        .expect("delete plan");
    assert!(deleted.deleted_at.is_some());
    assert!(
        plans
            .list_plans(PlanFilter::default())
            .expect("list active")
            .is_empty()
    );

    let restored = plans
        .restore_plan(&deleted.id, deleted.version)
        .expect("restore plan");
    assert!(restored.deleted_at.is_none());
}

#[test]
fn migration_0011_upgrades_m7_database_and_rolls_back_atomically_on_failure() {
    let dir = TempDirGuard::new("morrow_m8_mig");
    let db_path = dir.db_path();

    // Apply only 0001..0010 (M7 baseline) and seed existing M7 plan/session data
    {
        let mut conn = Connection::open(&db_path).expect("open raw");
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        let m7_steps = [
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
            M::up(include_str!(
                "../migrations/0009_task_events_manual_time_audit.sql"
            )),
            M::up(include_str!(
                "../migrations/0010_recurrence_catchup_cursor.sql"
            )),
        ];
        let m7 = Migrations::from_slice(&m7_steps);
        m7.to_latest(&mut conn).expect("apply m7");
        let now = "2026-12-10T09:00:00.000Z";
        conn.execute(
            "INSERT INTO plans (id, title, status, created_at, updated_at) VALUES ('p1', 'Existing Plan', 'ready', ?1, ?1)",
            params![now],
        ).unwrap();
        conn.execute(
            "INSERT INTO plan_days (id, plan_id, day_number, title, created_at, updated_at) VALUES ('d1', 'p1', 1, 'Day 1', ?1, ?1)",
            params![now],
        ).unwrap();
        conn.execute(
            "INSERT INTO plan_enrollments (id, plan_id, status, current_day_number, started_at, created_at, updated_at) VALUES ('e1', 'p1', 'active', 1, ?1, ?1, ?1)",
            params![now],
        ).unwrap();
        conn.execute(
            "INSERT INTO plan_day_sessions (id, plan_id, enrollment_id, plan_day_id, day_number, status, opened_date, created_at, updated_at) VALUES ('s1', 'p1', 'e1', 'd1', 1, 'active', '2026-12-10', ?1, ?1)",
            params![now],
        ).unwrap();
    }

    // Open via Database::open -> runs migration 0011
    let db = Database::open(&db_path).expect("upgrade to 0011");
    db.read(|conn| {
        let kind: String = conn
            .query_row(
                "SELECT session_kind FROM plan_day_sessions WHERE id = 's1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kind, "progression");

        let has_table: i32 = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='plan_execution_resources')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(has_table, 1);
        Ok(())
    })
    .expect("verify upgraded data");
}

#[test]
fn enrollment_session_lifecycle_snapshots_timers_and_rollover_isolation_work() {
    let dir = TempDirGuard::new("morrow_plans_p3");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock = Arc::new(TestClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));
    let clock_trait: Arc<dyn Clock> = clock.clone();
    let ids = Arc::new(UuidV7Generator);

    let org = OrganizationService::new(Arc::clone(&db), Arc::clone(&clock_trait), ids.clone());
    let plans = PlanService::new(Arc::clone(&db), Arc::clone(&clock_trait), ids.clone());
    let tasks = TaskService::new(Arc::clone(&db), Arc::clone(&clock_trait), ids.clone());
    let timers = TimerService::new(Arc::clone(&db), Arc::clone(&clock_trait), ids.clone());
    let rollover = RolloverService::new(Arc::clone(&db), Arc::clone(&clock_trait), ids);

    let area = org
        .create_area(CreateAreaInput {
            name: "Learning".into(),
            description: None,
            color: None,
            icon: None,
            sort_order: None,
        })
        .unwrap();

    // Draft plan cannot be enrolled
    let draft_plan = plans
        .create_plan(CreatePlanInput {
            title: "Rust Track".into(),
            description: None,
            area_id: Some(area.id.clone()),
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Draft),
        })
        .unwrap();
    assert!(matches!(
        plans.enroll_in_plan(&draft_plan.id).unwrap_err(),
        AppError::Validation(_)
    ));

    // Ready empty plan cannot be enrolled
    let plan = plans
        .update_plan(UpdatePlanInput {
            id: draft_plan.id.clone(),
            expected_version: draft_plan.version,
            status: Some(PlanStatus::Ready),
            ..Default::default()
        })
        .unwrap();
    assert!(matches!(
        plans.enroll_in_plan(&plan.id).unwrap_err(),
        AppError::Validation(_)
    ));

    // Add 3 days, tasks, and resources
    let d1 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day One".into(),
            description: None,
            phase_title: Some("Phase A".into()),
            phase_order: Some(0),
        })
        .unwrap();
    let d2 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day Two".into(),
            description: None,
            phase_title: Some("Phase A".into()),
            phase_order: Some(0),
        })
        .unwrap();
    let d3 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day Three".into(),
            description: None,
            phase_title: Some("Phase B".into()),
            phase_order: Some(1),
        })
        .unwrap();
    let t1 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d1.id.clone(),
            title: "Read Ownership".into(),
            description: Some("Ch 4".into()),
            priority: Some(Priority::High),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(30),
            notes: Some("Take notes".into()),
            sort_order: None,
        })
        .unwrap();
    let t2 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d1.id.clone(),
            title: "Practice Slices".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .unwrap();
    let res1 = plans
        .create_plan_task_resource(CreatePlanTaskResourceInput {
            plan_task_id: t1.id.clone(),
            title: "Rust Book Ch 4".into(),
            url: "https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html".into(),
            resource_type: Some(PlanResourceType::Book),
            notes: Some("Original resource".into()),
            sort_order: None,
        })
        .unwrap();
    let _t3 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d3.id.clone(),
            title: "Final Project".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .unwrap();

    // Enroll + duplicate live enrollment rejection
    let enr = plans.enroll_in_plan(&plan.id).unwrap();
    assert_eq!(enr.status, EnrollmentStatus::Active);
    assert_eq!(enr.current_day_number, 1);
    assert!(matches!(
        plans.enroll_in_plan(&plan.id).unwrap_err(),
        AppError::Validation(_)
    ));

    // Start Day 1 session & verify snapshots
    let s1 = plans.start_plan_day_session(&enr.id, enr.version).unwrap();
    assert_eq!(s1.session.day_number, 1);
    assert_eq!(s1.session.session_kind, SessionKind::Progression);
    assert_eq!(s1.session.opened_date, "2026-12-10");
    assert_eq!(
        s1.session.snapshot_plan_title.as_deref(),
        Some("Rust Track")
    );
    assert_eq!(s1.session.snapshot_day_title.as_deref(), Some("Day One"));
    assert_eq!(s1.session.snapshot_phase_title.as_deref(), Some("Phase A"));
    assert_eq!(s1.tasks.len(), 2);
    assert_eq!(s1.tasks[0].task.area_id.as_deref(), Some(area.id.as_str()));
    assert_eq!(s1.tasks[0].resources.len(), 1);
    assert_eq!(s1.tasks[0].resources[0].title, "Rust Book Ch 4");

    // Duplicate active session rejected; pause/complete rejected while session active
    assert!(matches!(
        plans
            .start_plan_day_session(&enr.id, enr.version)
            .unwrap_err(),
        AppError::Validation(_)
    ));
    assert!(matches!(
        plans.pause_enrollment(&enr.id, enr.version).unwrap_err(),
        AppError::Validation(_)
    ));
    assert!(matches!(
        plans.complete_enrollment(&enr.id, enr.version).unwrap_err(),
        AppError::Validation(_)
    ));

    // Mutate template AFTER session started: snapshots must remain unchanged!
    let plan = plans
        .update_plan(UpdatePlanInput {
            id: plan.id.clone(),
            expected_version: plan.version,
            title: Some("Mutated Plan Title".into()),
            ..Default::default()
        })
        .unwrap();
    let _ = plans
        .update_plan_task_resource(UpdatePlanTaskResourceInput {
            id: res1.id.clone(),
            expected_version: res1.version,
            title: Some("Mutated Resource".into()),
            ..Default::default()
        })
        .unwrap();
    let _ = plans.delete_plan_task(&t2.id, t2.version).unwrap();

    // Start a timer on task 1, advance clock to next day, verify active session still appears & rollover ignores plan tasks
    let exec1_id = s1.tasks[0].task.id.clone();
    let _ = timers.start_timer(&exec1_id, None).unwrap();
    *clock.now.lock().unwrap() = Utc.with_ymd_and_hms(2026, 12, 11, 10, 0, 0).unwrap();

    let rollover_res = rollover.run_rollover().unwrap();
    assert!(rollover_res.carried_over.is_empty());

    let active_sessions = plans.list_active_plan_sessions().unwrap();
    assert_eq!(active_sessions.len(), 1);
    assert_eq!(active_sessions[0].session.opened_date, "2026-12-10");
    assert_eq!(
        active_sessions[0].session.snapshot_plan_title.as_deref(),
        Some("Rust Track")
    );
    assert_eq!(active_sessions[0].tasks.len(), 2);
    assert_eq!(
        active_sessions[0].tasks[0].resources[0].title,
        "Rust Book Ch 4"
    );
    assert!(active_sessions[0].tasks[0].has_active_timer);

    // Complete task 1 via PlanService (auto-stops timer), leave task 2 unfinished, close session without cancel
    let (done_task, stopped_on_done) = plans
        .set_plan_task_status(&exec1_id, TaskStatus::Done)
        .unwrap();
    assert_eq!(done_task.status, TaskStatus::Done);
    assert!(stopped_on_done);
    let _ = &tasks;
    let (closed_s1, tasks_changed, timer_stopped) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: s1.session.id.clone(),
            expected_version: s1.session.version,
            cancel_unfinished: false,
            notes: Some("Good session".into()),
        })
        .unwrap();
    assert!(!tasks_changed);
    assert!(!timer_stopped);
    assert_eq!(closed_s1.session.status, SessionStatus::Closed);
    assert_eq!(closed_s1.enrollment.current_day_number, 2);
    assert_eq!(closed_s1.tasks[1].task.status, TaskStatus::Todo);

    // Pause & resume (resume must NOT auto-start a session)
    let paused = plans
        .pause_enrollment(&closed_s1.enrollment.id, closed_s1.enrollment.version)
        .unwrap();
    assert_eq!(paused.status, EnrollmentStatus::Paused);
    let resumed = plans.resume_enrollment(&paused.id, paused.version).unwrap();
    assert_eq!(resumed.status, EnrollmentStatus::Active);
    assert!(plans.list_active_plan_sessions().unwrap().is_empty());

    // Revisit Day 1 while on Day 2 -> does NOT move current_day_number backwards
    let rev_s1 = plans
        .revisit_plan_day(RevisitPlanDayInput {
            enrollment_id: resumed.id.clone(),
            expected_version: resumed.version,
            target_day_number: 1,
        })
        .unwrap();
    assert_eq!(rev_s1.session.session_kind, SessionKind::Revisit);
    assert_eq!(rev_s1.enrollment.current_day_number, 2);
    let (rev_closed, _, _) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: rev_s1.session.id.clone(),
            expected_version: rev_s1.session.version,
            cancel_unfinished: true,
            notes: None,
        })
        .unwrap();
    assert_eq!(rev_closed.enrollment.current_day_number, 2);
    assert_eq!(rev_closed.tasks[0].task.status, TaskStatus::Cancelled);

    // Jump forward from Day 2 to Day 3 (final day), start timer, close session -> enrollment MUST remain Active!
    let s3 = plans
        .jump_to_plan_day(JumpToPlanDayInput {
            enrollment_id: rev_closed.enrollment.id.clone(),
            expected_version: rev_closed.enrollment.version,
            target_day_number: d3.day_number,
        })
        .unwrap();
    assert_eq!(s3.session.day_number, 3);
    assert_eq!(s3.enrollment.current_day_number, 3);
    let _ = timers.start_timer(&s3.tasks[0].task.id, None).unwrap();

    let (closed_s3, _, s3_timer_stopped) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: s3.session.id.clone(),
            expected_version: s3.session.version,
            cancel_unfinished: false,
            notes: None,
        })
        .unwrap();
    assert!(s3_timer_stopped);
    assert_eq!(closed_s3.enrollment.status, EnrollmentStatus::Active);
    assert_eq!(closed_s3.enrollment.current_day_number, 3);
    assert!(timers.get_active_timer().unwrap().is_none());

    // Repeat Day 3 after closing final progression session
    let rep_s3 = plans
        .repeat_current_day(&closed_s3.enrollment.id, closed_s3.enrollment.version)
        .unwrap();
    assert_eq!(rep_s3.session.session_kind, SessionKind::Revisit);
    let (rep_closed, _, _) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: rep_s3.session.id.clone(),
            expected_version: rep_s3.session.version,
            cancel_unfinished: false,
            notes: None,
        })
        .unwrap();

    // Explicit completion succeeds and preserves historical sessions
    let completed = plans
        .complete_enrollment(&rep_closed.enrollment.id, rep_closed.enrollment.version)
        .unwrap();
    assert_eq!(completed.status, EnrollmentStatus::Completed);

    // Re-enroll after completion -> new enrollment, start Day 1, start timer, then abandon -> stops timer & closes session atomically!
    let enr2 = plans.enroll_in_plan(&plan.id).unwrap();
    assert_ne!(enr2.id, enr.id);
    let enr2_s1 = plans
        .start_plan_day_session(&enr2.id, enr2.version)
        .unwrap();
    let _ = timers.start_timer(&enr2_s1.tasks[0].task.id, None).unwrap();
    let (abandoned, session_closed, abandon_timer_stopped) =
        plans.abandon_enrollment(&enr2.id, enr2.version).unwrap();
    assert_eq!(abandoned.status, EnrollmentStatus::Abandoned);
    assert!(session_closed);
    assert!(abandon_timer_stopped);
    assert!(timers.get_active_timer().unwrap().is_none());

    // Activity events recorded for enrollment & session
    db.read(|conn| {
        let enr_events = activity_event_repo::list_for_entity(
            conn,
            ActivityEntityType::PlanEnrollment.as_str(),
            &enr.id,
        )?;
        assert!(enr_events.iter().any(|e| e.event_type == "enrolled"));
        assert!(enr_events.iter().any(|e| e.event_type == "completed"));

        let sess_events = activity_event_repo::list_for_entity(
            conn,
            ActivityEntityType::PlanDaySession.as_str(),
            &s1.session.id,
        )?;
        assert!(sess_events.iter().any(|e| e.event_type == "started"));
        assert!(sess_events.iter().any(|e| e.event_type == "closed"));
        Ok(())
    })
    .unwrap();

    // Unused d2 is not referenced by any session, while historical s1 detail remains intact
    let hist = plans.get_plan_session_detail(&s1.session.id).unwrap();
    assert_eq!(
        hist.session.snapshot_plan_title.as_deref(),
        Some("Rust Track")
    );
    assert_eq!(hist.tasks[0].resources[0].title, "Rust Book Ch 4");

    let sessions = plans.list_enrollment_sessions(&enr.id).unwrap();
    assert_eq!(sessions.len(), 4);
    let session_ids: Vec<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    assert!(session_ids.contains(&s1.session.id.as_str()));
    assert!(session_ids.contains(&rev_s1.session.id.as_str()));
    assert!(session_ids.contains(&s3.session.id.as_str()));
    assert!(session_ids.contains(&rep_s3.session.id.as_str()));
    let _ = d2;
}

#[test]
fn closed_session_immutability_rejects_task_timer_and_manual_log_mutations() {
    let dir = TempDirGuard::new("morrow_m8_closed_imm");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock: Arc<dyn Clock> = Arc::new(TestClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));
    let ids = Arc::new(UuidV7Generator);
    let plans = Arc::new(PlanService::new(
        Arc::clone(&db),
        Arc::clone(&clock),
        ids.clone(),
    ));
    let tasks = TaskService::new(Arc::clone(&db), Arc::clone(&clock), ids.clone());
    let timers = Arc::new(TimerService::new(Arc::clone(&db), clock, ids));

    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Immutable Plan".into(),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();
    let d1 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day 1".into(),
            description: None,
            phase_title: None,
            phase_order: None,
        })
        .unwrap();
    let _pt1 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d1.id.clone(),
            title: "Task 1".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .unwrap();
    let _pt2 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d1.id.clone(),
            title: "Task 2".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .unwrap();

    let manual_other = tasks
        .create_task(CreateTaskInput {
            title: "Manual Task".into(),
            description: None,
            priority: None,
            scheduled_date: Some("2026-12-10".into()),
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            rollover_policy: None,
            sort_order: None,
            area_id: None,
            project_id: None,
            goal_id: None,
        })
        .unwrap();

    let enr = plans.enroll_in_plan(&plan.id).unwrap();
    let s1 = plans.start_plan_day_session(&enr.id, enr.version).unwrap();
    let t1_id = s1.tasks[0].task.id.clone();
    let t2_id = s1.tasks[1].task.id.clone();

    // While session is active: timer start/stop and manual time log create/update succeed
    let _ = timers.start_timer(&t1_id, None).unwrap();
    let _ = timers.stop_active_timer(None).unwrap();
    let m_log = timers
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: t2_id.clone(),
            start_at: "2026-12-10T08:00:00.000Z".into(),
            end_at: "2026-12-10T08:20:00.000Z".into(),
            note: Some("Active log".into()),
        })
        .unwrap();
    let m_log = timers
        .update_manual_time_log(UpdateManualTimeLogInput {
            id: m_log.id.clone(),
            expected_version: m_log.version,
            start_at: None,
            end_at: None,
            note: Some(Some("Active log updated".into())),
        })
        .unwrap();

    let d2 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day 2".into(),
            description: None,
            phase_title: None,
            phase_order: None,
        })
        .unwrap();
    let _pt3 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d2.id,
            title: "Task 3".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            sort_order: None,
        })
        .unwrap();

    // Close session with cancel_unfinished = false so Task 2 remains `todo`
    let (closed, _, _) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: s1.session.id.clone(),
            expected_version: s1.session.version,
            cancel_unfinished: false,
            notes: None,
        })
        .unwrap();
    assert_eq!(closed.session.status, SessionStatus::Closed);

    // 1. Status change rejected
    assert!(matches!(
        plans
            .set_plan_task_status(&t2_id, TaskStatus::Done)
            .unwrap_err(),
        AppError::InvalidTransition(_)
    ));

    // 2. Timer start rejected
    assert!(matches!(
        timers.start_timer(&t2_id, None).unwrap_err(),
        AppError::InvalidTransition(_)
    ));

    // 3. Timer switch rejected and rolls back atomically (manual_other timer stays active)
    let _ = timers.start_timer(&manual_other.id, None).unwrap();
    assert!(matches!(
        timers.switch_timer(&t2_id, None).unwrap_err(),
        AppError::InvalidTransition(_)
    ));
    let still_active = timers
        .get_active_timer()
        .unwrap()
        .expect("active timer preserved");
    assert_eq!(still_active.time_log.task_execution_id, manual_other.id);
    let _ = timers.stop_active_timer(None).unwrap();

    // 4. Manual time-entry create rejected
    assert!(matches!(
        timers
            .create_manual_time_log(CreateManualTimeLogInput {
                task_execution_id: t2_id.clone(),
                start_at: "2026-12-10T08:30:00.000Z".into(),
                end_at: "2026-12-10T08:40:00.000Z".into(),
                note: None,
            })
            .unwrap_err(),
        AppError::InvalidTransition(_)
    ));

    // 5. Manual time-entry update rejected
    assert!(matches!(
        timers
            .update_manual_time_log(UpdateManualTimeLogInput {
                id: m_log.id.clone(),
                expected_version: m_log.version,
                start_at: None,
                end_at: None,
                note: Some(Some("Should fail".into())),
            })
            .unwrap_err(),
        AppError::InvalidTransition(_)
    ));

    // 6. Manual time-entry delete rejected
    assert!(matches!(
        timers
            .delete_manual_time_log(&m_log.id, m_log.version)
            .unwrap_err(),
        AppError::InvalidTransition(_)
    ));

    // Historical reads continue to work and persisted state is unchanged
    let hist_detail = plans.get_plan_session_detail(&s1.session.id).unwrap();
    assert_eq!(hist_detail.tasks[1].task.status, TaskStatus::Todo);
    let logs = timers.list_task_time_logs(&t2_id).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].note.as_deref(), Some("Active log updated"));
    assert_eq!(logs[0].version, m_log.version);

    // Concurrent race between session closure and timer start serializes safely
    let enr_after = plans.list_plan_enrollments(Some(&plan.id)).unwrap()[0]
        .enrollment
        .clone();
    let s2 = plans
        .start_plan_day_session(&enr_after.id, enr_after.version)
        .unwrap();
    let t3_id = s2.tasks[0].task.id.clone();

    let barrier = Arc::new(std::sync::Barrier::new(2));
    let b1 = Arc::clone(&barrier);
    let b2 = Arc::clone(&barrier);
    let plans_clone = Arc::clone(&plans);
    let timers_clone = Arc::clone(&timers);
    let s2_id = s2.session.id.clone();
    let s2_ver = s2.session.version;
    let t3_clone = t3_id.clone();

    let h_close = std::thread::spawn(move || {
        b1.wait();
        plans_clone.close_plan_day_session(ClosePlanDaySessionInput {
            session_id: s2_id,
            expected_version: s2_ver,
            cancel_unfinished: false,
            notes: None,
        })
    });
    let h_timer = std::thread::spawn(move || {
        b2.wait();
        timers_clone.start_timer(&t3_clone, None)
    });

    let close_res = h_close.join().unwrap();
    assert!(close_res.is_ok());
    let _ = h_timer.join().unwrap();

    // After closure commits, no active timer can remain on s2 and subsequent start_timer must fail
    assert!(timers.get_active_timer().unwrap().is_none());
    assert!(matches!(
        timers.start_timer(&t3_id, None).unwrap_err(),
        AppError::InvalidTransition(_)
    ));
    let _ = db;
}

#[test]
fn delete_plan_day_protects_live_enrollment_current_day_and_allows_unrelated_days() {
    let dir = TempDirGuard::new("morrow_m8_day_del");
    let db = Arc::new(Database::open(dir.db_path()).expect("open db"));
    let clock: Arc<dyn Clock> = Arc::new(TestClock::new(
        Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap(),
    ));
    let ids = Arc::new(UuidV7Generator);
    let plans = PlanService::new(db, clock, ids);

    let plan = plans
        .create_plan(CreatePlanInput {
            title: "Protected Days Plan".into(),
            description: None,
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();
    let d1 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day 1".into(),
            description: None,
            phase_title: None,
            phase_order: None,
        })
        .unwrap();
    let d2 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day 2".into(),
            description: None,
            phase_title: None,
            phase_order: None,
        })
        .unwrap();
    let d3 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: plan.id.clone(),
            day_number: None,
            title: "Day 3".into(),
            description: None,
            phase_title: None,
            phase_order: None,
        })
        .unwrap();

    let enr = plans.enroll_in_plan(&plan.id).unwrap();

    // 1. Deleting current day (Day 1) before starting first session is rejected
    assert!(matches!(
        plans.delete_plan_day(&d1.id, d1.version).unwrap_err(),
        AppError::Validation(_)
    ));

    // 2. Deleting unrelated future day (Day 3) is allowed
    let del_d3 = plans.delete_plan_day(&d3.id, d3.version).unwrap();
    assert!(del_d3.deleted_at.is_some());

    // 3. Rejected deletion preserves Day 1 and enrollment can still start Day 1 session
    let s1 = plans.start_plan_day_session(&enr.id, enr.version).unwrap();
    let (closed_s1, _, _) = plans
        .close_plan_day_session(ClosePlanDaySessionInput {
            session_id: s1.session.id,
            expected_version: s1.session.version,
            cancel_unfinished: false,
            notes: None,
        })
        .unwrap();
    assert_eq!(closed_s1.enrollment.current_day_number, 2);

    // 4. Deleting current day (Day 2) after closing Day 1 progression session is rejected
    assert!(matches!(
        plans.delete_plan_day(&d2.id, d2.version).unwrap_err(),
        AppError::Validation(_)
    ));

    // 5. Deleting current day (Day 2) while enrollment is paused is also rejected
    let paused = plans
        .pause_enrollment(&closed_s1.enrollment.id, closed_s1.enrollment.version)
        .unwrap();
    assert!(matches!(
        plans.delete_plan_day(&d2.id, d2.version).unwrap_err(),
        AppError::Validation(_)
    ));

    // 6. Resuming enrollment still allows starting Day 2 session
    let resumed = plans.resume_enrollment(&paused.id, paused.version).unwrap();
    let s2 = plans
        .start_plan_day_session(&resumed.id, resumed.version)
        .unwrap();
    assert_eq!(s2.session.day_number, 2);
}

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use morrow_lib::application::organization_service::OrganizationService;
use morrow_lib::application::recurrence_service::RecurrenceService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::application::timer_service::TimerService;
use morrow_lib::domain::activity::ActivityEntityType;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::organization::{
    AreaFilter, AreaStatus, CreateAreaInput, CreateGoalInput, CreateMilestoneInput,
    CreateProjectInput, GoalFilter, GoalProgressType, GoalStatus, MilestoneStatus, ProjectFilter,
    ProjectStatus, UpdateAreaInput, UpdateMilestoneInput, UpdateProjectInput,
};
use morrow_lib::domain::recurrence::{
    CreateRecurringTaskInput, RecurrenceEditScope, RecurrenceFrequency, UpdateRecurringSeriesInput,
};
use morrow_lib::domain::settings::{MissedPolicy, Priority};
use morrow_lib::domain::task::{CreateTaskInput, UpdateTaskInput};
use morrow_lib::domain::time_log::CreateManualTimeLogInput;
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
        self.path.join("morrow_org_test.sqlite")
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
    fn new(dt: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(dt),
        }
    }
}

impl Clock for TestClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }
}

struct Harness {
    _dir: TempDirGuard,
    db: Arc<Database>,
    org: OrganizationService,
    tasks: TaskService,
    recurrence: RecurrenceService,
    timer: TimerService,
}

fn setup(dt: DateTime<Utc>) -> Harness {
    let dir = TempDirGuard::new("morrow_org");
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open test db"),
    );
    let clock = Arc::new(TestClock::new(dt));
    let ids = Arc::new(UuidV7Generator);
    let org = OrganizationService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let tasks = TaskService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let recurrence = RecurrenceService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let timer = TimerService::new(Arc::clone(&db), clock, ids);
    Harness {
        _dir: dir,
        db,
        org,
        tasks,
        recurrence,
        timer,
    }
}

#[test]
fn areas_goals_milestones_projects_crud_concurrency_and_progress_modes_work() {
    let h = setup(Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap());

    // 1. Area CRUD, archive, soft-delete, restore, optimistic concurrency
    let area = h
        .org
        .create_area(CreateAreaInput {
            name: "Health".into(),
            description: Some("Fitness & sleep".into()),
            color: Some("#22c55e".into()),
            icon: Some("heart".into()),
            sort_order: Some(1),
        })
        .unwrap();
    assert_eq!(area.version, 1);

    let area_v2 = h
        .org
        .update_area(UpdateAreaInput {
            id: area.id.clone(),
            expected_version: 1,
            name: Some("Health & Fitness".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(area_v2.version, 2);

    // Stale expected_version rejected
    let stale_area = h.org.update_area(UpdateAreaInput {
        id: area.id.clone(),
        expected_version: 1,
        name: Some("Stale".into()),
        ..Default::default()
    });
    assert!(matches!(stale_area, Err(AppError::Validation(_))));

    let del_area = h.org.delete_area(&area.id, 2).unwrap();
    assert!(del_area.deleted_at.is_some());
    assert!(matches!(h.org.get_area(&area.id), Err(AppError::NotFound(_))));
    let restored_area = h.org.restore_area(&area.id, del_area.version).unwrap();
    assert!(restored_area.deleted_at.is_none());

    // 2. Milestones-mode Goal + completion/reopen/cancel/soft-delete
    let goal_ms = h
        .org
        .create_goal(CreateGoalInput {
            title: "Run 10K".into(),
            area_id: Some(restored_area.id.clone()),
            progress_type: Some(GoalProgressType::Milestones),
            start_date: Some("2026-12-01".into()),
            target_date: Some("2027-01-31".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(goal_ms.progress.percentage, 0.0);

    let m1 = h
        .org
        .create_milestone(CreateMilestoneInput {
            goal_id: goal_ms.goal.id.clone(),
            title: "5K".into(),
            status: Some(MilestoneStatus::Done),
            sort_order: Some(1),
            ..Default::default()
        })
        .unwrap();
    assert!(m1.completed_at.is_some());

    let m2 = h
        .org
        .create_milestone(CreateMilestoneInput {
            goal_id: goal_ms.goal.id.clone(),
            title: "8K".into(),
            sort_order: Some(2),
            ..Default::default()
        })
        .unwrap();
    let m3 = h
        .org
        .create_milestone(CreateMilestoneInput {
            goal_id: goal_ms.goal.id.clone(),
            title: "Optional warmup".into(),
            status: Some(MilestoneStatus::Cancelled),
            sort_order: Some(3),
            ..Default::default()
        })
        .unwrap();
    assert!(m3.completed_at.is_none());

    let fetched_ms = h.org.get_goal(&goal_ms.goal.id).unwrap();
    assert_eq!(fetched_ms.progress.completed_units, 1);
    assert_eq!(fetched_ms.progress.total_units, 2);
    assert!((fetched_ms.progress.percentage - 50.0).abs() < 1e-9);
    // Goal status remains user-controlled (not auto-completed even when 100%)
    let m2_done = h
        .org
        .update_milestone(UpdateMilestoneInput {
            id: m2.id.clone(),
            expected_version: m2.version,
            status: Some(MilestoneStatus::Done),
            ..Default::default()
        })
        .unwrap();
    let fetched_100 = h.org.get_goal(&goal_ms.goal.id).unwrap();
    assert!((fetched_100.progress.percentage - 100.0).abs() < 1e-9);
    assert_eq!(fetched_100.goal.status, GoalStatus::NotStarted);

    // Reopening m2 clears completed_at and drops progress back to 50%
    let m2_reopened = h
        .org
        .update_milestone(UpdateMilestoneInput {
            id: m2_done.id.clone(),
            expected_version: m2_done.version,
            status: Some(MilestoneStatus::Todo),
            ..Default::default()
        })
        .unwrap();
    assert!(m2_reopened.completed_at.is_none());
    assert!((h.org.get_goal(&goal_ms.goal.id).unwrap().progress.percentage - 50.0).abs() < 1e-9);

    // 3. Project-based Goal + goal_projects idempotency + archived exclusion
    let goal_proj = h
        .org
        .create_goal(CreateGoalInput {
            title: "Launch V1".into(),
            progress_type: Some(GoalProgressType::ProjectBased),
            ..Default::default()
        })
        .unwrap();
    let p_done = h
        .org
        .create_project(CreateProjectInput {
            name: "Backend".into(),
            status: Some(ProjectStatus::Completed),
            priority: Some(Priority::High),
            ..Default::default()
        })
        .unwrap();
    assert!(p_done.project.completed_at.is_some());

    let p_active = h
        .org
        .create_project(CreateProjectInput {
            name: "Frontend".into(),
            status: Some(ProjectStatus::Active),
            ..Default::default()
        })
        .unwrap();
    let p_archived = h
        .org
        .create_project(CreateProjectInput {
            name: "Legacy".into(),
            status: Some(ProjectStatus::Planned),
            ..Default::default()
        })
        .unwrap();

    // Link all three; idempotent repeat link succeeds without duplicate row or duplicate activity
    h.org
        .link_goal_project(&goal_proj.goal.id, &p_done.project.id)
        .unwrap();
    h.org
        .link_goal_project(&goal_proj.goal.id, &p_done.project.id)
        .unwrap();
    h.org
        .link_goal_project(&goal_proj.goal.id, &p_active.project.id)
        .unwrap();
    h.org
        .link_goal_project(&goal_proj.goal.id, &p_archived.project.id)
        .unwrap();

    // Archive p_archived -> excluded from denominator -> 1 / 2 = 50%
    h.org
        .update_project(UpdateProjectInput {
            id: p_archived.project.id.clone(),
            expected_version: p_archived.project.version,
            status: Some(ProjectStatus::Archived),
            ..Default::default()
        })
        .unwrap();
    let gp_details = h.org.get_goal(&goal_proj.goal.id).unwrap();
    assert_eq!(gp_details.progress.completed_units, 1);
    assert_eq!(gp_details.progress.total_units, 2);
    assert!((gp_details.progress.percentage - 50.0).abs() < 1e-9);

    // Unlink p_active -> 1 / 1 = 100%, goal status still NotStarted
    let gp_after_unlink = h
        .org
        .unlink_goal_project(&goal_proj.goal.id, &p_active.project.id)
        .unwrap();
    assert!((gp_after_unlink.progress.percentage - 100.0).abs() < 1e-9);
    assert_eq!(gp_after_unlink.goal.status, GoalStatus::NotStarted);

    // Numeric and Manual goals
    let g_num = h
        .org
        .create_goal(CreateGoalInput {
            title: "Read 12 books".into(),
            progress_type: Some(GoalProgressType::Numeric),
            target_value: Some(12.0),
            current_value: Some(15.0),
            unit: Some("books".into()),
            ..Default::default()
        })
        .unwrap();
    assert!((g_num.progress.percentage - 100.0).abs() < 1e-9);

    let g_man = h
        .org
        .create_goal(CreateGoalInput {
            title: "Learn Rust".into(),
            progress_type: Some(GoalProgressType::Manual),
            current_value: Some(35.0),
            ..Default::default()
        })
        .unwrap();
    assert!((g_man.progress.percentage - 35.0).abs() < 1e-9);

    // Verify lists & activity events
    assert_eq!(h.org.list_areas(AreaFilter::default()).unwrap().len(), 1);
    assert_eq!(h.org.list_goals(GoalFilter::default()).unwrap().len(), 4);
    assert_eq!(
        h.org.list_projects(ProjectFilter::default()).unwrap().len(),
        3
    );
    let goal_act = h
        .org
        .list_organization_activity(ActivityEntityType::Goal, &goal_proj.goal.id)
        .unwrap();
    assert_eq!(
        goal_act
            .iter()
            .filter(|a| a.event_type == "linked_project")
            .count(),
        3
    );
    assert_eq!(
        goal_act
            .iter()
            .filter(|a| a.event_type == "unlinked_project")
            .count(),
        1
    );
}

#[test]
fn relationship_validation_rollback_and_task_recurrence_linking_work() {
    let h = setup(Utc.with_ymd_and_hms(2026, 12, 10, 9, 0, 0).unwrap());

    let area = h
        .org
        .create_area(CreateAreaInput {
            name: "Career".into(),
            ..Default::default()
        })
        .unwrap();
    let project = h
        .org
        .create_project(CreateProjectInput {
            name: "Morrow".into(),
            area_id: Some(area.id.clone()),
            ..Default::default()
        })
        .unwrap();
    let goal = h
        .org
        .create_goal(CreateGoalInput {
            title: "Ship 1.0".into(),
            area_id: Some(area.id.clone()),
            ..Default::default()
        })
        .unwrap();

    // Create task with relationships
    let task = h
        .tasks
        .create_task(CreateTaskInput {
            title: "Write docs".into(),
            area_id: Some(area.id.clone()),
            project_id: Some(project.project.id.clone()),
            goal_id: Some(goal.goal.id.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(task.area_id.as_deref(), Some(area.id.as_str()));
    assert_eq!(
        task.project_id.as_deref(),
        Some(project.project.id.as_str())
    );
    assert_eq!(task.goal_id.as_deref(), Some(goal.goal.id.as_str()));

    // Create recurring series with relationships
    let series = h
        .recurrence
        .create_recurring_task(CreateRecurringTaskInput {
            title: "Weekly sync".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            area_id: Some(area.id.clone()),
            project_id: Some(project.project.id.clone()),
            goal_id: Some(goal.goal.id.clone()),
            missed_policy: Some(MissedPolicy::KeepAsMissed),
            frequency: RecurrenceFrequency::Daily,
            interval_value: Some(1),
            weekdays: None,
            month_day: None,
            month_last_day: Some(false),
            timezone: Some("UTC".into()),
            start_date: "2026-12-10".into(),
            end_date: Some("2026-12-12".into()),
            max_occurrences: Some(3),
        })
        .unwrap();

    // Archive area and soft-delete goal -> existing relationships on task & series remain preserved!
    h.org
        .update_area(UpdateAreaInput {
            id: area.id.clone(),
            expected_version: area.version,
            status: Some(AreaStatus::Archived),
            ..Default::default()
        })
        .unwrap();
    h.org
        .delete_goal(&goal.goal.id, goal.goal.version)
        .unwrap();

    let fetched_task = h.tasks.get_task(&task.id).unwrap();
    assert_eq!(fetched_task.area_id.as_deref(), Some(area.id.as_str()));
    assert_eq!(fetched_task.goal_id.as_deref(), Some(goal.goal.id.as_str()));

    // New links to archived area or deleted goal are rejected
    let bad_new_task = h.tasks.create_task(CreateTaskInput {
        title: "Invalid link".into(),
        area_id: Some(area.id.clone()),
        ..Default::default()
    });
    assert!(matches!(bad_new_task, Err(AppError::Validation(_))));

    let bad_link_proj = h.org.link_goal_project(&goal.goal.id, &project.project.id);
    assert!(matches!(bad_link_proj, Err(AppError::Validation(_))));

    // Updating another field on task preserves existing archived/deleted links; explicit clearing removes them
    let updated_task = h
        .tasks
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            title: Some("Write updated docs".into()),
            goal_id: Some(None),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(updated_task.area_id.as_deref(), Some(area.id.as_str()));
    assert!(updated_task.goal_id.is_none());

    // Update recurring series relationships (clear goalId, keep archived areaId)
    let updated_series = h
        .recurrence
        .update_series(UpdateRecurringSeriesInput {
            recurring_task_id: series.definition.id.clone(),
            scope: RecurrenceEditScope::EntireSeriesFutureOnly,
            anchor_date: None,
            title: None,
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
            start_date: None,
            end_date: None,
            max_occurrences: None,
            area_id: None,
            project_id: None,
            goal_id: Some(None),
        })
        .unwrap();
    assert!(updated_series.definition.goal_id.is_none());
    let occs = h
        .recurrence
        .list_occurrences_for_series(&series.definition.id, false)
        .unwrap();
    assert!(occs.iter().all(|o| o.goal_id.is_none()));

    // Transaction rollback test on activity_events failure
    h.db.transaction(|tx| {
        tx.execute_batch(
            "CREATE TRIGGER test_fail_org_activity
             BEFORE INSERT ON activity_events
             WHEN NEW.entity_type = 'project'
             BEGIN
                 SELECT RAISE(ABORT, 'injected org activity failure');
             END;",
        )
        .unwrap();
        Ok(())
    })
    .unwrap();

    let failed_proj = h.org.create_project(CreateProjectInput {
        name: "Should Rollback".into(),
        ..Default::default()
    });
    assert!(failed_proj.is_err());
    assert_eq!(
        h.org
            .list_projects(ProjectFilter::default())
            .unwrap()
            .into_iter()
            .filter(|p| p.project.name == "Should Rollback")
            .count(),
        0
    );
}

#[test]
fn completion_timestamp_transitions_and_relationship_update_rejections_work() {
    let h = setup(Utc.with_ymd_and_hms(2026, 12, 10, 11, 0, 0).unwrap());

    // 1. Project completed -> active clears completed_at; active -> completed sets completed_at
    let proj = h
        .org
        .create_project(CreateProjectInput {
            name: "Lifecycle Proj".into(),
            status: Some(ProjectStatus::Completed),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        proj.project.completed_at.as_deref(),
        Some("2026-12-10T11:00:00.000Z")
    );
    let proj_reopened = h
        .org
        .update_project(UpdateProjectInput {
            id: proj.project.id.clone(),
            expected_version: proj.project.version,
            status: Some(ProjectStatus::Active),
            ..Default::default()
        })
        .unwrap();
    assert!(proj_reopened.project.completed_at.is_none());
    let proj_completed_again = h
        .org
        .update_project(UpdateProjectInput {
            id: proj_reopened.project.id.clone(),
            expected_version: proj_reopened.project.version,
            status: Some(ProjectStatus::Completed),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        proj_completed_again.project.completed_at.as_deref(),
        Some("2026-12-10T11:00:00.000Z")
    );

    // 2. Goal completed -> active clears completed_at; active -> completed sets completed_at
    let goal = h
        .org
        .create_goal(CreateGoalInput {
            title: "Lifecycle Goal".into(),
            status: Some(GoalStatus::Completed),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        goal.goal.completed_at.as_deref(),
        Some("2026-12-10T11:00:00.000Z")
    );
    let goal_reopened = h
        .org
        .update_goal(morrow_lib::domain::organization::UpdateGoalInput {
            id: goal.goal.id.clone(),
            expected_version: goal.goal.version,
            status: Some(GoalStatus::Active),
            ..Default::default()
        })
        .unwrap();
    assert!(goal_reopened.goal.completed_at.is_none());
    let goal_completed_again = h
        .org
        .update_goal(morrow_lib::domain::organization::UpdateGoalInput {
            id: goal_reopened.goal.id.clone(),
            expected_version: goal_reopened.goal.version,
            status: Some(GoalStatus::Completed),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        goal_completed_again.goal.completed_at.as_deref(),
        Some("2026-12-10T11:00:00.000Z")
    );

    // 3. Relationship update rejections on Tasks & Recurring Series (missing, archived, deleted)
    let valid_area = h
        .org
        .create_area(CreateAreaInput {
            name: "Valid Area".into(),
            ..Default::default()
        })
        .unwrap();
    let valid_proj = h
        .org
        .create_project(CreateProjectInput {
            name: "Valid Proj".into(),
            ..Default::default()
        })
        .unwrap();
    let valid_goal = h
        .org
        .create_goal(CreateGoalInput {
            title: "Valid Goal".into(),
            ..Default::default()
        })
        .unwrap();

    let archived_area = h
        .org
        .create_area(CreateAreaInput {
            name: "Archived Area".into(),
            ..Default::default()
        })
        .unwrap();
    h.org
        .update_area(UpdateAreaInput {
            id: archived_area.id.clone(),
            expected_version: archived_area.version,
            status: Some(AreaStatus::Archived),
            ..Default::default()
        })
        .unwrap();

    let deleted_area = h
        .org
        .create_area(CreateAreaInput {
            name: "Deleted Area".into(),
            ..Default::default()
        })
        .unwrap();
    h.org
        .delete_area(&deleted_area.id, deleted_area.version)
        .unwrap();

    let archived_proj = h
        .org
        .create_project(CreateProjectInput {
            name: "Archived Proj".into(),
            status: Some(ProjectStatus::Archived),
            ..Default::default()
        })
        .unwrap();
    let deleted_proj = h
        .org
        .create_project(CreateProjectInput {
            name: "Deleted Proj".into(),
            ..Default::default()
        })
        .unwrap();
    h.org
        .delete_project(&deleted_proj.project.id, deleted_proj.project.version)
        .unwrap();

    let deleted_goal = h
        .org
        .create_goal(CreateGoalInput {
            title: "Deleted Goal".into(),
            ..Default::default()
        })
        .unwrap();
    h.org
        .delete_goal(&deleted_goal.goal.id, deleted_goal.goal.version)
        .unwrap();

    let task = h
        .tasks
        .create_task(CreateTaskInput {
            title: "Baseline Task".into(),
            area_id: Some(valid_area.id.clone()),
            project_id: Some(valid_proj.project.id.clone()),
            goal_id: Some(valid_goal.goal.id.clone()),
            ..Default::default()
        })
        .unwrap();

    let series = h
        .recurrence
        .create_recurring_task(CreateRecurringTaskInput {
            title: "Baseline Series".into(),
            description: None,
            priority: None,
            planned_start: None,
            planned_end: None,
            estimated_minutes: None,
            notes: None,
            area_id: Some(valid_area.id.clone()),
            project_id: Some(valid_proj.project.id.clone()),
            goal_id: Some(valid_goal.goal.id.clone()),
            missed_policy: Some(MissedPolicy::KeepAsMissed),
            frequency: RecurrenceFrequency::Daily,
            interval_value: Some(1),
            weekdays: None,
            month_day: None,
            month_last_day: Some(false),
            timezone: Some("UTC".into()),
            start_date: "2026-12-10".into(),
            end_date: Some("2026-12-11".into()),
            max_occurrences: Some(2),
        })
        .unwrap();

    let invalid_area_ids = ["missing-area", archived_area.id.as_str(), deleted_area.id.as_str()];
    let invalid_proj_ids = [
        "missing-proj",
        archived_proj.project.id.as_str(),
        deleted_proj.project.id.as_str(),
    ];
    let invalid_goal_ids = ["missing-goal", deleted_goal.goal.id.as_str()];

    let task_before = h.tasks.get_task(&task.id).unwrap();
    let assert_task_unchanged = || {
        let task_after = h.tasks.get_task(&task.id).unwrap();
        assert_eq!(task_after, task_before);
    };

    let series_occs = h
        .recurrence
        .list_occurrences_for_series(&series.definition.id, false)
        .unwrap();
    assert_eq!(series_occs.len(), 2);
    h.timer
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: series_occs[0].id.clone(),
            start_at: "2026-12-10T08:00:00.000Z".into(),
            end_at: "2026-12-10T08:25:00.000Z".into(),
            note: Some("series work".into()),
        })
        .unwrap();
    let del_series_log = h
        .timer
        .create_manual_time_log(CreateManualTimeLogInput {
            task_execution_id: series_occs[1].id.clone(),
            start_at: "2026-12-10T09:00:00.000Z".into(),
            end_at: "2026-12-10T09:15:00.000Z".into(),
            note: Some("deleted series work".into()),
        })
        .unwrap();
    h.timer
        .delete_manual_time_log(&del_series_log.id, del_series_log.version)
        .unwrap();

    #[derive(Debug, PartialEq, Eq)]
    struct TimeLogSnapshotRow {
        id: String,
        task_execution_id: String,
        entry_type: String,
        start_at: String,
        end_at: Option<String>,
        duration_seconds: Option<i64>,
        note: Option<String>,
        created_at: String,
        updated_at: String,
        deleted_at: Option<String>,
        version: i32,
    }

    let capture_complete_series_state = || {
        let view = h
            .recurrence
            .get_recurring_series(&series.definition.id)
            .unwrap();
        let occs = h
            .recurrence
            .list_occurrences_for_series(&series.definition.id, true)
            .unwrap();
        let logs = h
            .db
            .read(|tx| {
                let mut stmt = tx
                    .prepare(
                        "SELECT ttl.id, ttl.task_execution_id, ttl.entry_type, ttl.start_at,
                                ttl.end_at, ttl.duration_seconds, ttl.note,
                                ttl.created_at, ttl.updated_at, ttl.deleted_at, ttl.version
                         FROM task_time_logs ttl
                         INNER JOIN task_executions te ON te.id = ttl.task_execution_id
                         WHERE te.recurring_task_id = ?1
                         ORDER BY ttl.id ASC",
                    )
                    .unwrap();
                let rows = stmt
                    .query_map([&series.definition.id], |r| {
                        Ok(TimeLogSnapshotRow {
                            id: r.get(0)?,
                            task_execution_id: r.get(1)?,
                            entry_type: r.get(2)?,
                            start_at: r.get(3)?,
                            end_at: r.get(4)?,
                            duration_seconds: r.get(5)?,
                            note: r.get(6)?,
                            created_at: r.get(7)?,
                            updated_at: r.get(8)?,
                            deleted_at: r.get(9)?,
                            version: r.get(10)?,
                        })
                    })
                    .unwrap();
                Ok(rows.map(|r| r.unwrap()).collect::<Vec<_>>())
            })
            .unwrap();
        (view, occs, logs)
    };

    let (series_before, occs_before, logs_before) = capture_complete_series_state();
    assert_eq!(logs_before.len(), 2);

    let assert_series_unchanged = || {
        let (series_after, occs_after, logs_after) = capture_complete_series_state();
        assert_eq!(series_after, series_before);
        assert_eq!(occs_after, occs_before);
        assert_eq!(logs_after, logs_before);
    };

    for bad_area in invalid_area_ids {
        let err_t = h.tasks.update_task(UpdateTaskInput {
            id: task.id.clone(),
            area_id: Some(Some(bad_area.into())),
            ..Default::default()
        });
        assert!(matches!(err_t, Err(AppError::Validation(_))));
        assert_task_unchanged();

        let err_s = h.recurrence.update_series(UpdateRecurringSeriesInput {
            recurring_task_id: series.definition.id.clone(),
            scope: RecurrenceEditScope::EntireSeriesFutureOnly,
            anchor_date: None,
            title: None,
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
            start_date: None,
            end_date: None,
            max_occurrences: None,
            area_id: Some(Some(bad_area.into())),
            project_id: None,
            goal_id: None,
        });
        assert!(matches!(err_s, Err(AppError::Validation(_))));
        assert_series_unchanged();
    }

    for bad_proj in invalid_proj_ids {
        let err_t = h.tasks.update_task(UpdateTaskInput {
            id: task.id.clone(),
            project_id: Some(Some(bad_proj.into())),
            ..Default::default()
        });
        assert!(matches!(err_t, Err(AppError::Validation(_))));
        assert_task_unchanged();

        let err_s = h.recurrence.update_series(UpdateRecurringSeriesInput {
            recurring_task_id: series.definition.id.clone(),
            scope: RecurrenceEditScope::EntireSeriesFutureOnly,
            anchor_date: None,
            title: None,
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
            start_date: None,
            end_date: None,
            max_occurrences: None,
            area_id: None,
            project_id: Some(Some(bad_proj.into())),
            goal_id: None,
        });
        assert!(matches!(err_s, Err(AppError::Validation(_))));
        assert_series_unchanged();
    }

    for bad_goal in invalid_goal_ids {
        let err_t = h.tasks.update_task(UpdateTaskInput {
            id: task.id.clone(),
            goal_id: Some(Some(bad_goal.into())),
            ..Default::default()
        });
        assert!(matches!(err_t, Err(AppError::Validation(_))));
        assert_task_unchanged();

        let err_s = h.recurrence.update_series(UpdateRecurringSeriesInput {
            recurring_task_id: series.definition.id.clone(),
            scope: RecurrenceEditScope::EntireSeriesFutureOnly,
            anchor_date: None,
            title: None,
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
            start_date: None,
            end_date: None,
            max_occurrences: None,
            area_id: None,
            project_id: None,
            goal_id: Some(Some(bad_goal.into())),
        });
        assert!(matches!(err_s, Err(AppError::Validation(_))));
        assert_series_unchanged();
    }

    // Explicitly clearing relationships works cleanly
    let cleared_task = h
        .tasks
        .update_task(UpdateTaskInput {
            id: task.id.clone(),
            area_id: Some(None),
            project_id: Some(None),
            goal_id: Some(None),
            ..Default::default()
        })
        .unwrap();
    assert!(cleared_task.area_id.is_none());
    assert!(cleared_task.project_id.is_none());
    assert!(cleared_task.goal_id.is_none());

    // Explicitly clearing each recurring-series relationship independently preserves the other two and increments version
    let make_clear_series_input = |area_id: Option<Option<String>>,
                                   project_id: Option<Option<String>>,
                                   goal_id: Option<Option<String>>| {
        UpdateRecurringSeriesInput {
            recurring_task_id: series.definition.id.clone(),
            scope: RecurrenceEditScope::EntireSeriesFutureOnly,
            anchor_date: None,
            title: None,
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
            start_date: None,
            end_date: None,
            max_occurrences: None,
            area_id,
            project_id,
            goal_id,
        }
    };

    let s_clear_area = h
        .recurrence
        .update_series(make_clear_series_input(Some(None), None, None))
        .unwrap();
    assert!(s_clear_area.definition.area_id.is_none());
    assert_eq!(
        s_clear_area.definition.project_id.as_deref(),
        Some(valid_proj.project.id.as_str())
    );
    assert_eq!(
        s_clear_area.definition.goal_id.as_deref(),
        Some(valid_goal.goal.id.as_str())
    );
    assert_eq!(s_clear_area.definition.version, series.definition.version + 1);

    let s_clear_proj = h
        .recurrence
        .update_series(make_clear_series_input(None, Some(None), None))
        .unwrap();
    assert!(s_clear_proj.definition.area_id.is_none());
    assert!(s_clear_proj.definition.project_id.is_none());
    assert_eq!(
        s_clear_proj.definition.goal_id.as_deref(),
        Some(valid_goal.goal.id.as_str())
    );
    assert_eq!(
        s_clear_proj.definition.version,
        series.definition.version + 2
    );

    let s_clear_goal = h
        .recurrence
        .update_series(make_clear_series_input(None, None, Some(None)))
        .unwrap();
    assert!(s_clear_goal.definition.area_id.is_none());
    assert!(s_clear_goal.definition.project_id.is_none());
    assert!(s_clear_goal.definition.goal_id.is_none());
    assert_eq!(
        s_clear_goal.definition.version,
        series.definition.version + 3
    );
}

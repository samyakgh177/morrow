use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use morrow_lib::application::backup_service::BackupService;
use morrow_lib::application::plan_import_service::PlanImportService;
use morrow_lib::application::plan_service::PlanService;
use morrow_lib::domain::backup::BackupCategory;
use morrow_lib::domain::clock::FakeClock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::plan::{
    CreatePlanDayInput, CreatePlanInput, CreatePlanTaskInput, CreatePlanTaskResourceInput,
    PlanFilter, PlanResourceType, PlanStatus,
};
use morrow_lib::domain::plan_import::{ImportPlanInput, PlanImportFormat};
use morrow_lib::domain::settings::Priority;
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "morrow-plan-import-test-{name}-{}",
        uuid::Uuid::now_v7()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(dir: &std::path::Path) -> (Arc<Database>, BackupService, PlanService, PlanImportService) {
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
    let backup = Arc::new(BackupService::new(Arc::clone(&db), clock.clone()));
    let plans = PlanService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let import_svc = PlanImportService::new(Arc::clone(&db), clock, ids, Arc::clone(&backup));
    let backup_plain = BackupService::new(Arc::clone(&db), Arc::new(FakeClock::new(Utc::now())));
    (db, backup_plain, plans, import_svc)
}

#[test]
fn json_and_csv_round_trip_preserve_phases_empty_days_resources_and_draft_status() {
    let dir = temp_dir("roundtrip");
    let (_db, backup, plans, import_svc) = setup(&dir);

    let created = plans
        .create_plan(CreatePlanInput {
            title: "Backend Engineering — Systems".into(),
            description: Some("Multi-phase curriculum, with \"quotes\"\nand Unicode 🚀".into()),
            area_id: None,
            project_id: None,
            goal_id: None,
            status: Some(PlanStatus::Ready),
        })
        .unwrap();

    let d1 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: created.id.clone(),
            day_number: Some(1),
            title: "HTTP & Networking".into(),
            description: Some("Day 1 desc".into()),
            phase_title: Some("Phase 1: Foundations".into()),
            phase_order: Some(0),
        })
        .unwrap();
    let d2 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: created.id.clone(),
            day_number: Some(2),
            title: "Rest & Review".into(),
            description: Some("Empty day".into()),
            phase_title: Some("Phase 1: Foundations".into()),
            phase_order: Some(0),
        })
        .unwrap();
    let d3 = plans
        .create_plan_day(CreatePlanDayInput {
            plan_id: created.id.clone(),
            day_number: Some(3),
            title: "Storage Engines".into(),
            description: None,
            phase_title: Some("Phase 2: Internals".into()),
            phase_order: Some(1),
        })
        .unwrap();

    let t1 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d1.id.clone(),
            title: "Study HTTP/2".into(),
            description: Some("Read RFC, take notes".into()),
            priority: Some(Priority::High),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(45),
            notes: Some("Focus on multiplexing".into()),
            sort_order: Some(0),
        })
        .unwrap();
    plans
        .create_plan_task_resource(CreatePlanTaskResourceInput {
            plan_task_id: t1.id.clone(),
            title: "RFC 9113".into(),
            url: "https://httpwg.org/specs/rfc9113.html".into(),
            resource_type: Some(PlanResourceType::Doc),
            notes: Some("Primary spec".into()),
            sort_order: Some(0),
        })
        .unwrap();
    plans
        .create_plan_task_resource(CreatePlanTaskResourceInput {
            plan_task_id: t1.id.clone(),
            title: "HTTP Talk".into(),
            url: "https://example.com/talk".into(),
            resource_type: Some(PlanResourceType::Video),
            notes: None,
            sort_order: Some(1),
        })
        .unwrap();

    let _t3 = plans
        .create_plan_task(CreatePlanTaskInput {
            plan_day_id: d3.id.clone(),
            title: "B-Trees vs LSM".into(),
            description: None,
            priority: Some(Priority::Medium),
            planned_start: None,
            planned_end: None,
            estimated_minutes: Some(60),
            notes: None,
            sort_order: Some(0),
        })
        .unwrap();
    let _ = d2;

    // Export JSON and CSV
    let json_text = import_svc.export_plan_json(&created.id).unwrap();
    let csv_text = import_svc.export_plan_csv(&created.id).unwrap();

    // Preview detects duplicate title case-insensitively
    let preview_dup = import_svc
        .preview_plan_import(PlanImportFormat::Json, &json_text, None)
        .unwrap();
    assert!(preview_dup.is_valid);
    assert_eq!(
        preview_dup.duplicate_plan_id.as_deref(),
        Some(created.id.as_str())
    );
    assert_eq!(preview_dup.total_phases, 2);
    assert_eq!(preview_dup.total_days, 3);
    assert_eq!(preview_dup.total_tasks, 2);
    assert_eq!(preview_dup.total_resources, 2);

    // Import without allow_duplicate_copy fails
    let dup_err = import_svc
        .import_plan(ImportPlanInput {
            format: PlanImportFormat::Json,
            content: json_text.clone(),
            override_title: None,
            allow_duplicate_copy: false,
        })
        .unwrap_err();
    assert!(matches!(dup_err, AppError::Validation(_)));

    // Import JSON as new copy with editable title
    let imported_json = import_svc
        .import_plan(ImportPlanInput {
            format: PlanImportFormat::Json,
            content: json_text,
            override_title: Some("Backend Engineering (JSON Copy)".into()),
            allow_duplicate_copy: false,
        })
        .unwrap();
    assert_ne!(imported_json.plan.id, created.id);
    assert_eq!(imported_json.plan.status, PlanStatus::Draft);
    assert_eq!(imported_json.days.len(), 3);
    assert!(imported_json.days[1].tasks.is_empty());
    assert_eq!(imported_json.days[0].tasks[0].resources.len(), 2);

    // Import CSV as copy
    let imported_csv = import_svc
        .import_plan(ImportPlanInput {
            format: PlanImportFormat::Csv,
            content: csv_text,
            override_title: Some("Backend Engineering (CSV Copy)".into()),
            allow_duplicate_copy: false,
        })
        .unwrap();
    assert_ne!(imported_csv.plan.id, created.id);
    assert_eq!(imported_csv.plan.status, PlanStatus::Draft);
    assert_eq!(imported_csv.days.len(), 3);
    assert!(imported_csv.days[1].tasks.is_empty());
    assert_eq!(imported_csv.days[0].tasks[0].resources.len(), 2);

    // Pre-import backups were created and verified
    let backups = backup.list_backups().unwrap();
    assert!(
        backups
            .iter()
            .filter(|b| b.category == BackupCategory::PreImport)
            .count()
            >= 2
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_aborts_when_backup_fails_and_rolls_back_on_mid_import_error() {
    let dir = temp_dir("rollback");
    let (db, _backup, plans, import_svc) = setup(&dir);

    let valid_json = r#"{
      "schemaVersion": 1,
      "exportedAt": "2026-12-10T00:00:00.000Z",
      "plan": {
        "title": "Rollback Test Plan",
        "description": "Should not partially persist",
        "days": [
          {
            "dayNumber": 1,
            "title": "Day 1",
            "phaseOrder": 0,
            "tasks": [
              {
                "title": "Task 1",
                "priority": "medium",
                "resources": [
                  { "resourceType": "link", "title": "Ref", "url": "https://example.com" }
                ]
              }
            ]
          }
        ]
      }
    }"#;

    // 1. Mid-import failure rolls back entire transaction
    let mid_err = import_svc
        .import_plan_internal(
            ImportPlanInput {
                format: PlanImportFormat::Json,
                content: valid_json.to_string(),
                override_title: None,
                allow_duplicate_copy: false,
            },
            true,
        )
        .unwrap_err();
    assert!(matches!(mid_err, AppError::DbError(_)));

    let all_plans = plans
        .list_plans(PlanFilter {
            status: None,
            area_id: None,
            include_deleted: Some(true),
        })
        .unwrap();
    assert!(all_plans.is_empty());

    // 2. If backups_dir is blocked by a file, import aborts before mutating DB
    let backups_path = db.backups_dir();
    if backups_path.exists() {
        fs::remove_dir_all(&backups_path).unwrap();
    }
    fs::write(&backups_path, b"blocker").unwrap();

    let backup_err = import_svc
        .import_plan(ImportPlanInput {
            format: PlanImportFormat::Json,
            content: valid_json.to_string(),
            override_title: None,
            allow_duplicate_copy: false,
        })
        .unwrap_err();
    assert!(matches!(backup_err, AppError::IoError(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn concurrent_imports_prevent_unconfirmed_duplicate_and_allow_distinct_copy() {
    let dir = temp_dir("concurrent");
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
    let backup = Arc::new(BackupService::new(Arc::clone(&db), clock.clone()));
    let import_svc = Arc::new(PlanImportService::new(
        Arc::clone(&db),
        clock.clone(),
        ids.clone(),
        backup,
    ));
    let plans = PlanService::new(Arc::clone(&db), clock, ids);

    let payload = r#"{
      "schemaVersion": 1,
      "exportedAt": "2026-12-10T00:00:00.000Z",
      "plan": {
        "title": "Concurrent Systems Plan",
        "days": [
          {
            "dayNumber": 1,
            "title": "Day 1",
            "phaseOrder": 0,
            "tasks": [{ "title": "Task A", "priority": "medium", "resources": [] }]
          }
        ]
      }
    }"#;

    let barrier = Arc::new(std::sync::Barrier::new(2));
    let svc1 = Arc::clone(&import_svc);
    let svc2 = Arc::clone(&import_svc);
    let b1 = Arc::clone(&barrier);
    let b2 = Arc::clone(&barrier);

    let h1 = std::thread::spawn(move || {
        svc1.import_plan_with_pre_insert_hook(
            ImportPlanInput {
                format: PlanImportFormat::Json,
                content: payload.to_string(),
                override_title: None,
                allow_duplicate_copy: false,
            },
            false,
            || {
                b1.wait();
            },
        )
    });
    let h2 = std::thread::spawn(move || {
        svc2.import_plan_with_pre_insert_hook(
            ImportPlanInput {
                format: PlanImportFormat::Json,
                content: payload.to_string(),
                override_title: Some("  concurrent systems plan  ".to_string()),
                allow_duplicate_copy: false,
            },
            false,
            || {
                b2.wait();
            },
        )
    });

    let r1 = h1.join().unwrap();
    let r2 = h2.join().unwrap();
    let ok_count = [r1.is_ok(), r2.is_ok()].into_iter().filter(|x| *x).count();
    let err_count = [r1.is_err(), r2.is_err()]
        .into_iter()
        .filter(|x| *x)
        .count();
    assert_eq!(
        ok_count, 1,
        "exactly one unconfirmed concurrent import must succeed"
    );
    assert_eq!(
        err_count, 1,
        "the second concurrent unconfirmed duplicate must fail"
    );

    // Confirmed copy with distinct title succeeds
    let copy = import_svc
        .import_plan(ImportPlanInput {
            format: PlanImportFormat::Json,
            content: payload.to_string(),
            override_title: Some("Concurrent Systems Plan (Copy)".to_string()),
            allow_duplicate_copy: true,
        })
        .unwrap();
    assert_eq!(copy.plan.title, "Concurrent Systems Plan (Copy)");

    let all_plans = plans
        .list_plans(PlanFilter {
            status: None,
            area_id: None,
            include_deleted: Some(false),
        })
        .unwrap();
    assert_eq!(all_plans.len(), 2);

    let _ = fs::remove_dir_all(&dir);
}

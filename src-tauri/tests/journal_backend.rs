use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use morrow_lib::application::journal_service::JournalService;
use morrow_lib::application::note_service::NoteService;
use morrow_lib::domain::clock::FakeClock;
use morrow_lib::domain::error::AppError;
use morrow_lib::domain::journal::{CreateReviewNoteInput, UpsertDailyReviewInput};
use morrow_lib::domain::note::CreateNoteInput;
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::id::UuidV7Generator;
use rusqlite::Connection;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "morrow-journal-test-{name}-{}",
        uuid::Uuid::now_v7()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn migration_0012_upgrades_m8_database_and_supports_daily_review_links() {
    let dir = temp_dir("m8-upgrade");
    let db_path = dir.join("morrow.sqlite");
    {
        let mut conn = Connection::open(&db_path).unwrap();
        let m8_migrations = [
            rusqlite_migration::M::up(include_str!("../migrations/0001_core_settings.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0002_organization.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0003_plans.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0004_tasks_and_recurrence.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0005_habits_calendar_inbox.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0006_reviews_audit_sync.sql")),
            rusqlite_migration::M::up(include_str!("../migrations/0007_immutable_task_events.sql")),
            rusqlite_migration::M::up(include_str!(
                "../migrations/0008_inbox_fields_and_immutable_activity_events.sql"
            )),
            rusqlite_migration::M::up(include_str!(
                "../migrations/0009_task_events_manual_time_audit.sql"
            )),
            rusqlite_migration::M::up(include_str!(
                "../migrations/0010_recurrence_catchup_cursor.sql"
            )),
            rusqlite_migration::M::up(include_str!(
                "../migrations/0011_plan_execution_snapshots.sql"
            )),
        ];
        rusqlite_migration::Migrations::from_slice(&m8_migrations)
            .to_latest(&mut conn)
            .unwrap();
    }

    let db = Arc::new(
        Database::open_with_timezone_detector(&db_path, || Some("UTC".to_string())).unwrap(),
    );
    let has_col: i64 = db
        .read(|tx| {
            Ok(tx
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('notes') WHERE name = 'daily_review_id'",
                    [],
                    |r| r.get(0),
                )
                .unwrap())
        })
        .unwrap();
    assert_eq!(has_col, 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn journal_crud_concurrency_note_linking_and_soft_delete_preserve_notes() {
    let dir = temp_dir("journal");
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
    let journal = JournalService::new(Arc::clone(&db), clock.clone(), ids.clone());
    let notes = NoteService::new(Arc::clone(&db), clock, ids);

    // 1. Create daily review
    let created = journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-10".into(),
            went_well: Some("Completed Phase 2".into()),
            to_improve: Some("Take more breaks".into()),
            notes: Some("Solid progress today.".into()),
            expected_version: None,
        })
        .unwrap();
    assert_eq!(created.version, 1);

    // Retrieve by date
    let fetched = journal.get_daily_review("2026-12-10").unwrap().unwrap();
    assert_eq!(fetched.id, created.id);

    // 2. Update with valid version -> version 2
    let updated = journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-10".into(),
            went_well: Some("Completed Phase 2 & Phase 3".into()),
            to_improve: Some("Take more breaks".into()),
            notes: Some("Solid progress today.".into()),
            expected_version: Some(1),
        })
        .unwrap();
    assert_eq!(updated.version, 2);

    // Stale version fails with optimistic concurrency error
    let stale_err = journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-10".into(),
            went_well: Some("Stale overwrite".into()),
            to_improve: None,
            notes: None,
            expected_version: Some(1),
        })
        .unwrap_err();
    assert!(matches!(stale_err, AppError::Validation(_)));

    // 3. Create linked note + link existing note
    let linked_created = journal
        .create_review_note(CreateReviewNoteInput {
            review_id: updated.id.clone(),
            title: "Session Reflection".into(),
            body: Some("# Key Takeaways\n\n- Keep layers clean".into()),
        })
        .unwrap();
    assert_eq!(
        linked_created.daily_review_id.as_deref(),
        Some(updated.id.as_str())
    );

    let existing_note = notes
        .create_note(CreateNoteInput {
            title: "Existing Note".into(),
            body: Some("Pre-existing content".into()),
            ..Default::default()
        })
        .unwrap();
    let linked_existing = journal
        .link_note_to_review(&existing_note.id, &updated.id, existing_note.version)
        .unwrap();
    assert_eq!(
        linked_existing.daily_review_id.as_deref(),
        Some(updated.id.as_str())
    );

    // Cannot cross-link a note already linked to another review
    let other_review = journal
        .upsert_daily_review(UpsertDailyReviewInput {
            review_date: "2026-12-09".into(),
            went_well: Some("Yesterday".into()),
            to_improve: None,
            notes: None,
            expected_version: None,
        })
        .unwrap();
    let cross_link_err = journal
        .link_note_to_review(
            &linked_existing.id,
            &other_review.id,
            linked_existing.version,
        )
        .unwrap_err();
    assert!(matches!(cross_link_err, AppError::Validation(_)));

    // Unlinking preserves note content
    let unlinked = journal
        .unlink_note_from_review(&linked_existing.id, linked_existing.version)
        .unwrap();
    assert_eq!(unlinked.daily_review_id, None);
    let still_exists = notes.get_note(&existing_note.id).unwrap();
    assert_eq!(still_exists.body, "Pre-existing content");

    // 4. Deleting review preserves linked_created note and clears daily_review_id
    journal
        .delete_daily_review(&updated.id, updated.version)
        .unwrap();
    assert!(journal.get_daily_review("2026-12-10").unwrap().is_none());
    let preserved = notes.get_note(&linked_created.id).unwrap();
    assert_eq!(preserved.daily_review_id, None);
    assert_eq!(preserved.body, "# Key Takeaways\n\n- Keep layers clean");

    // 5. Activity events recorded for daily_review
    let activity_count: i64 = db
        .read(|tx| {
            Ok(tx
                .query_row(
                    "SELECT COUNT(*) FROM activity_events WHERE entity_type = 'daily_review' AND entity_id = ?1",
                    [&updated.id],
                    |r| r.get(0),
                )
                .unwrap())
        })
        .unwrap();
    assert_eq!(activity_count, 3); // created, updated, deleted

    let _ = fs::remove_dir_all(&dir);
}

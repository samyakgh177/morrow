use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, TimeZone, Utc};
use rusqlite::params;
use uuid::Uuid;

use morrow_lib::application::inbox_service::InboxService;
use morrow_lib::application::note_service::NoteService;
use morrow_lib::application::rollover_service::RolloverService;
use morrow_lib::application::task_service::TaskService;
use morrow_lib::domain::clock::Clock;
use morrow_lib::domain::error::{AppError, ErrorCode};
use morrow_lib::domain::id::IdGenerator;
use morrow_lib::domain::inbox::{
    ConvertInboxToNoteInput, ConvertInboxToTaskInput, ConvertedEntityType, CreateInboxItemInput,
    InboxFilter, InboxItemType, InboxStatus, UpdateInboxItemInput,
};
use morrow_lib::domain::note::{CreateNoteInput, NoteFilter, NoteStatus, UpdateNoteInput};
use morrow_lib::domain::settings::{Priority, RolloverPolicy};
use morrow_lib::domain::task::{TaskEventType, TaskFilter, TaskSource, TaskStatus};
use morrow_lib::infrastructure::db::Database;
use morrow_lib::infrastructure::error_map::map_sqlite_error;
use morrow_lib::infrastructure::id::UuidV7Generator;
use morrow_lib::infrastructure::sqlite_repos::{inbox_repo, note_repo};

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
        self.path.join("morrow_inbox_notes_test.sqlite")
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
struct SteppingClock {
    now: Mutex<DateTime<Utc>>,
}

impl SteppingClock {
    fn new(initial: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(initial),
        }
    }

    fn advance(&self, delta: Duration) {
        *self.now.lock().expect("clock lock") += delta;
    }
}

impl Clock for SteppingClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
}

struct TestEnv {
    _dir: TempDirGuard,
    db: Arc<Database>,
    clock: Arc<SteppingClock>,
    inbox: InboxService,
    notes: NoteService,
    tasks: TaskService,
    rollover: RolloverService,
}

fn setup_env(prefix: &str) -> TestEnv {
    let dir = TempDirGuard::new(prefix);
    let db = Arc::new(
        Database::open_with_timezone_detector(dir.db_path(), || Some("UTC".into()))
            .expect("open db"),
    );
    let clock = Arc::new(SteppingClock::new(
        Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap(),
    ));
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidV7Generator);
    TestEnv {
        _dir: dir,
        db: Arc::clone(&db),
        clock: clock.clone(),
        inbox: InboxService::new(Arc::clone(&db), clock.clone(), ids.clone()),
        notes: NoteService::new(Arc::clone(&db), clock.clone(), ids.clone()),
        tasks: TaskService::new(Arc::clone(&db), clock.clone(), ids.clone()),
        rollover: RolloverService::new(db, clock, ids),
    }
}

#[test]
fn inbox_crud_validation_optional_fields_archive_soft_delete_and_activity() {
    let env = setup_env("g2c_inbox_crud");

    // Validation rejections
    assert_eq!(
        env.inbox
            .capture_inbox_item(CreateInboxItemInput {
                title: "   ".into(),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert_eq!(
        env.inbox
            .capture_inbox_item(CreateInboxItemInput {
                title: "Bad date".into(),
                scheduled_date: Some("2026-02-30".into()),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );

    // Capture with optional scheduled_date & priority
    let captured = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Reminder),
            title: "  Renew passport  ".into(),
            body: Some("Check expiry and appointment slots".into()),
            scheduled_date: Some("2026-05-15".into()),
            priority: Some(Priority::High),
        })
        .expect("capture");

    assert_eq!(captured.item_type, InboxItemType::Reminder);
    assert_eq!(captured.title, "Renew passport");
    assert_eq!(captured.body.as_deref(), Some("Check expiry and appointment slots"));
    assert_eq!(captured.status, InboxStatus::Inbox);
    assert_eq!(captured.scheduled_date.as_deref(), Some("2026-05-15"));
    assert_eq!(captured.priority, Some(Priority::High));
    assert_eq!(captured.version, 1);

    // Clear scheduled_date and priority via patch semantics, change type & title
    env.clock.advance(Duration::minutes(1));
    let updated = env
        .inbox
        .update_inbox_item(UpdateInboxItemInput {
            id: captured.id.clone(),
            item_type: Some(InboxItemType::Task),
            title: Some("Renew passport ASAP".into()),
            scheduled_date: Some(None),
            priority: Some(None),
            ..Default::default()
        })
        .expect("update");
    assert_eq!(updated.item_type, InboxItemType::Task);
    assert_eq!(updated.title, "Renew passport ASAP");
    assert_eq!(updated.scheduled_date, None);
    assert_eq!(updated.priority, None);
    assert_eq!(updated.version, 2);

    // No-op update emits no activity event and does not bump version
    let noop = env
        .inbox
        .update_inbox_item(UpdateInboxItemInput {
            id: captured.id.clone(),
            title: Some("  Renew passport ASAP  ".into()),
            ..Default::default()
        })
        .expect("noop");
    assert_eq!(noop.version, 2);

    // Archive -> reject editing while archived -> unarchive -> soft delete -> restore
    env.clock.advance(Duration::minutes(1));
    let archived = env.inbox.archive_inbox_item(&captured.id).unwrap();
    assert_eq!(archived.status, InboxStatus::Archived);
    assert_eq!(archived.version, 3);
    assert_eq!(
        env.inbox
            .archive_inbox_item(&captured.id)
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );
    assert_eq!(
        env.inbox
            .update_inbox_item(UpdateInboxItemInput {
                id: captured.id.clone(),
                title: Some("Edited while archived".into()),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );

    env.clock.advance(Duration::minutes(1));
    let unarchived = env.inbox.unarchive_inbox_item(&captured.id).unwrap();
    assert_eq!(unarchived.status, InboxStatus::Inbox);
    assert_eq!(unarchived.version, 4);

    env.clock.advance(Duration::minutes(1));
    env.inbox.delete_inbox_item(&captured.id).unwrap();
    assert_eq!(
        env.inbox.get_inbox_item(&captured.id).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert!(env.inbox.list_inbox_items(InboxFilter::default()).unwrap().is_empty());
    assert_eq!(
        env.inbox
            .list_inbox_items(InboxFilter {
                include_deleted: Some(true),
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
    // Double delete returns NotFound
    assert_eq!(
        env.inbox.delete_inbox_item(&captured.id).unwrap_err().code(),
        ErrorCode::NotFound
    );

    // Activity history stays readable while soft-deleted, then restore brings it back
    assert_eq!(env.inbox.list_inbox_activity(&captured.id).unwrap().len(), 5);

    env.clock.advance(Duration::minutes(1));
    let restored = env.inbox.restore_inbox_item(&captured.id).unwrap();
    assert_eq!(restored.deleted_at, None);
    assert_eq!(restored.version, 6);
    assert_eq!(
        env.inbox
            .restore_inbox_item(&captured.id)
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );

    let events: Vec<String> = env
        .inbox
        .list_inbox_activity(&captured.id)
        .unwrap()
        .into_iter()
        .map(|e| e.event_type)
        .collect();
    assert_eq!(
        events,
        vec![
            "captured",
            "updated",
            "archived",
            "unarchived",
            "deleted",
            "restored"
        ]
    );
}

#[test]
fn convert_inbox_to_task_preserves_capture_prevents_duplicates_and_avoids_duplicate_activity() {
    let env = setup_env("g2c_convert_task");

    let item = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Task),
            title: "Submit quarterly taxes".into(),
            body: Some("Gather receipts and file online".into()),
            scheduled_date: Some("2026-05-14".into()),
            priority: Some(Priority::Urgent),
        })
        .unwrap();

    let converted = env
        .inbox
        .convert_inbox_to_task(ConvertInboxToTaskInput {
            inbox_item_id: item.id.clone(),
            rollover_policy: Some(RolloverPolicy::Ask),
            ..Default::default()
        })
        .expect("convert to task");

    // Resulting manual task preserves capture fields
    assert_eq!(converted.task.source, TaskSource::Manual);
    assert_eq!(converted.task.status, TaskStatus::Todo);
    assert_eq!(converted.task.title, "Submit quarterly taxes");
    assert_eq!(
        converted.task.description.as_deref(),
        Some("Gather receipts and file online")
    );
    assert_eq!(converted.task.scheduled_date.as_deref(), Some("2026-05-14"));
    assert_eq!(converted.task.original_date.as_deref(), Some("2026-05-14"));
    assert_eq!(converted.task.priority, Priority::Urgent);
    assert_eq!(converted.task.rollover_policy, RolloverPolicy::Ask);

    // Original capture metadata preserved alongside conversion linkage
    assert_eq!(converted.inbox_item.status, InboxStatus::Processed);
    assert_eq!(
        converted.inbox_item.converted_entity_type,
        Some(ConvertedEntityType::Task)
    );
    assert_eq!(
        converted.inbox_item.converted_entity_id.as_deref(),
        Some(converted.task.id.as_str())
    );
    assert_eq!(converted.inbox_item.title, "Submit quarterly taxes");
    assert_eq!(
        converted.inbox_item.body.as_deref(),
        Some("Gather receipts and file online")
    );
    assert_eq!(
        converted.inbox_item.scheduled_date.as_deref(),
        Some("2026-05-14")
    );
    assert_eq!(converted.inbox_item.priority, Some(Priority::Urgent));

    // Task audit history recorded in task_events; no duplicate task row in activity_events
    let task_events = env.tasks.list_task_events(&converted.task.id).unwrap();
    assert_eq!(task_events.len(), 1);
    assert_eq!(task_events[0].event_type, TaskEventType::Created);

    let activity_count_for_task: i64 = env
        .db
        .read(|tx| {
            tx.query_row(
                "SELECT COUNT(*) FROM activity_events WHERE entity_id = ?1",
                params![converted.task.id],
                |r| r.get(0),
            )
            .map_err(map_sqlite_error)
        })
        .unwrap();
    assert_eq!(activity_count_for_task, 0);

    // Inbox item has captured + converted activity events
    let inbox_events: Vec<String> = env
        .inbox
        .list_inbox_activity(&item.id)
        .unwrap()
        .into_iter()
        .map(|e| e.event_type)
        .collect();
    assert_eq!(inbox_events, vec!["captured", "converted"]);

    // Duplicate & cross-type conversions are rejected cleanly
    assert_eq!(
        env.inbox
            .convert_inbox_to_task(ConvertInboxToTaskInput {
                inbox_item_id: item.id.clone(),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );
    assert_eq!(
        env.inbox
            .convert_inbox_to_note(ConvertInboxToNoteInput {
                inbox_item_id: item.id.clone(),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );
    assert_eq!(
        env.inbox
            .update_inbox_item(UpdateInboxItemInput {
                id: item.id.clone(),
                title: Some("Mutate processed capture".into()),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );
}

#[test]
fn convert_inbox_to_note_preserves_markdown_and_rolls_back_atomically_on_failure() {
    let env = setup_env("g2c_convert_note_rollback");

    let markdown = "# Rust Ownership\n\n```rust\nlet x = 1;\n```\n\n<span>keep literal</span>";
    let item = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Idea),
            title: "Rust study notes".into(),
            body: Some(markdown.into()),
            ..Default::default()
        })
        .unwrap();

    // Failed conversion due to invalid override keeps inbox item untouched as Inbox
    assert_eq!(
        env.inbox
            .convert_inbox_to_note(ConvertInboxToNoteInput {
                inbox_item_id: item.id.clone(),
                title: Some("   ".into()),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::Validation
    );
    assert!(env.notes.list_notes(NoteFilter::default()).unwrap().is_empty());
    assert_eq!(
        env.inbox.get_inbox_item(&item.id).unwrap().status,
        InboxStatus::Inbox
    );

    // Direct transaction failure between note insert and inbox update rolls back both atomically
    let second = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Note),
            title: "Rollback test".into(),
            body: Some("Body".into()),
            ..Default::default()
        })
        .unwrap();

    let rollback_note_id = Uuid::now_v7().to_string();
    let tx_err = env
        .db
        .transaction(|tx| {
            let note = morrow_lib::domain::note::Note::new(
                rollback_note_id.clone(),
                CreateNoteInput {
                    title: second.title.clone(),
                    body: second.body.clone(),
                    inbox_item_id: Some(second.id.clone()),
                    ..Default::default()
                },
                env.clock.now_utc_iso(),
            )?;
            note_repo::insert(tx, &note)?;
            // Simulate stale version error on inbox_repo::update
            let mut stale = second.clone();
            stale.version = 999;
            inbox_repo::update(tx, &stale)?;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(tx_err.code(), ErrorCode::Validation);
    assert_eq!(
        env.notes.get_note(&rollback_note_id).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert_eq!(
        env.inbox.get_inbox_item(&second.id).unwrap().status,
        InboxStatus::Inbox
    );

    // Successful conversion preserves Markdown verbatim and prevents double conversion
    let converted = env
        .inbox
        .convert_inbox_to_note(ConvertInboxToNoteInput {
            inbox_item_id: item.id.clone(),
            is_pinned: Some(true),
            ..Default::default()
        })
        .expect("convert to note");

    assert_eq!(converted.note.title, "Rust study notes");
    assert_eq!(converted.note.body, markdown);
    assert!(converted.note.is_pinned);
    assert_eq!(converted.note.inbox_item_id.as_deref(), Some(item.id.as_str()));
    assert_eq!(converted.inbox_item.status, InboxStatus::Processed);
    assert_eq!(
        converted.inbox_item.converted_entity_type,
        Some(ConvertedEntityType::Note)
    );
    assert_eq!(
        converted.inbox_item.converted_entity_id.as_deref(),
        Some(converted.note.id.as_str())
    );

    assert_eq!(
        env.notes.list_note_activity(&converted.note.id).unwrap()[0].event_type,
        "created"
    );
    assert_eq!(
        env.inbox
            .convert_inbox_to_task(ConvertInboxToTaskInput {
                inbox_item_id: item.id.clone(),
                ..Default::default()
            })
            .unwrap_err()
            .code(),
        ErrorCode::InvalidTransition
    );
}

#[test]
fn notes_crud_pinning_archiving_search_soft_delete_and_missing_ids_work() {
    let env = setup_env("g2c_notes");

    let n1 = env
        .notes
        .create_note(CreateNoteInput {
            title: "Architecture 100% Notes".into(),
            body: Some("## Layering\n- Domain\n- Application".into()),
            ..Default::default()
        })
        .unwrap();
    env.clock.advance(Duration::minutes(1));
    let n2 = env
        .notes
        .create_note(CreateNoteInput {
            title: "Pinned Reference".into(),
            body: Some("Checklist_item".into()),
            is_pinned: Some(true),
            ..Default::default()
        })
        .unwrap();

    // Pinned notes sort first
    let active_list = env
        .notes
        .list_notes(NoteFilter {
            status: Some(NoteStatus::Active),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(active_list.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), vec![n2.id.as_str(), n1.id.as_str()]);

    // Substring search treats '%' and '_' literally (no LIKE wildcard match-all bug)
    let literal_percent = env
        .notes
        .list_notes(NoteFilter {
            search: Some("100%".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(literal_percent.len(), 1);
    assert_eq!(literal_percent[0].id, n1.id);

    // Pin/unpin n1 + idempotent pin repeat
    env.clock.advance(Duration::minutes(1));
    let pinned = env.notes.set_note_pinned(&n1.id, true).unwrap();
    assert!(pinned.is_pinned);
    assert_eq!(pinned.version, 2);
    let pin_repeat = env.notes.set_note_pinned(&n1.id, true).unwrap();
    assert_eq!(pin_repeat.version, 2);

    // Archive / unarchive + soft delete / restore
    env.clock.advance(Duration::minutes(1));
    let archived = env.notes.archive_note(&n1.id).unwrap();
    assert_eq!(archived.status, NoteStatus::Archived);
    assert_eq!(
        env.notes.archive_note(&n1.id).unwrap_err().code(),
        ErrorCode::InvalidTransition
    );

    env.clock.advance(Duration::minutes(1));
    let unarchived = env.notes.unarchive_note(&n1.id).unwrap();
    assert_eq!(unarchived.status, NoteStatus::Active);

    env.clock.advance(Duration::minutes(1));
    let edited = env
        .notes
        .update_note(UpdateNoteInput {
            id: n1.id.clone(),
            body: Some("## Layering\nUpdated markdown".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(edited.body, "## Layering\nUpdated markdown");

    env.clock.advance(Duration::minutes(1));
    env.notes.delete_note(&n1.id).unwrap();
    assert_eq!(env.notes.get_note(&n1.id).unwrap_err().code(), ErrorCode::NotFound);

    env.clock.advance(Duration::minutes(1));
    let restored = env.notes.restore_note(&n1.id).unwrap();
    assert_eq!(restored.deleted_at, None);

    let events: Vec<String> = env
        .notes
        .list_note_activity(&n1.id)
        .unwrap()
        .into_iter()
        .map(|e| e.event_type)
        .collect();
    assert_eq!(
        events,
        vec![
            "created",
            "pinned",
            "archived",
            "unarchived",
            "updated",
            "deleted",
            "restored"
        ]
    );

    // Missing IDs return NotFound consistently
    let missing_id = Uuid::now_v7().to_string();
    assert_eq!(env.notes.get_note(&missing_id).unwrap_err().code(), ErrorCode::NotFound);
    assert_eq!(
        env.inbox.get_inbox_item(&missing_id).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert_eq!(
        env.notes.list_note_activity(&missing_id).unwrap_err().code(),
        ErrorCode::NotFound
    );
    assert_eq!(
        env.inbox.list_inbox_activity(&missing_id).unwrap_err().code(),
        ErrorCode::NotFound
    );
}

#[test]
fn inbox_and_notes_stay_isolated_from_recurring_habits_and_rollover() {
    let env = setup_env("g2c_isolation");
    let now = env.clock.now_utc_iso();

    // Seed overdue recurring task and habit log
    let rec_exec_id = Uuid::now_v7().to_string();
    let habit_id = Uuid::now_v7().to_string();
    env.db
        .transaction(|tx| {
            let rec_task_id = Uuid::now_v7().to_string();
            tx.execute(
                "INSERT INTO recurring_tasks (id, title, created_at, updated_at)
                 VALUES (?1, 'Stretch', ?2, ?2)",
                params![rec_task_id, now],
            )
            .map_err(map_sqlite_error)?;
            tx.execute(
                "INSERT INTO task_executions (
                    id, source, title, status, priority, scheduled_date, original_date,
                    rollover_policy, sort_order, recurring_task_id, created_at, updated_at, version
                 ) VALUES (
                    ?1, 'recurring', 'Stretch', 'todo', 'medium', '2026-05-08', '2026-05-08',
                    'never', 0, ?2, ?3, ?3, 1
                 )",
                params![rec_exec_id, rec_task_id, now],
            )
            .map_err(map_sqlite_error)?;
            tx.execute(
                "INSERT INTO habits (id, name, tracking_type, frequency, start_date, created_at, updated_at)
                 VALUES (?1, 'Walk', 'boolean', 'daily', '2026-05-01', ?2, ?2)",
                params![habit_id, now],
            )
            .map_err(map_sqlite_error)?;
            Ok(())
        })
        .unwrap();

    // Overdue inbox item + note do NOT roll over when RolloverService runs;
    // converted overdue manual task DOES act as an ordinary manual task while recurring/habits stay untouched.
    let overdue_inbox = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Task),
            title: "Overdue inbox stays put".into(),
            scheduled_date: Some("2026-05-08".into()),
            ..Default::default()
        })
        .unwrap();
    let convertible_overdue = env
        .inbox
        .capture_inbox_item(CreateInboxItemInput {
            item_type: Some(InboxItemType::Task),
            title: "Convert then rollover".into(),
            scheduled_date: Some("2026-05-08".into()),
            ..Default::default()
        })
        .unwrap();
    let note = env
        .notes
        .create_note(CreateNoteInput {
            title: "Standalone note".into(),
            body: Some("Markdown".into()),
            ..Default::default()
        })
        .unwrap();

    let converted_task = env
        .inbox
        .convert_inbox_to_task(ConvertInboxToTaskInput {
            inbox_item_id: convertible_overdue.id.clone(),
            ..Default::default()
        })
        .unwrap()
        .task;

    let rollover_summary = env.rollover.run_rollover().unwrap();
    assert_eq!(rollover_summary.carried_over.len(), 1);
    assert_eq!(rollover_summary.carried_over[0].id, converted_task.id);
    assert_eq!(
        rollover_summary.carried_over[0].scheduled_date.as_deref(),
        Some("2026-05-10")
    );

    // Unconverted overdue inbox item, note, and recurring task remain untouched.
    assert_eq!(
        env.inbox
            .get_inbox_item(&overdue_inbox.id)
            .unwrap()
            .scheduled_date
            .as_deref(),
        Some("2026-05-08")
    );
    assert_eq!(env.notes.get_note(&note.id).unwrap().version, 1);
    assert_eq!(
        env.tasks
            .get_task(&rec_exec_id)
            .unwrap()
            .scheduled_date
            .as_deref(),
        Some("2026-05-08")
    );
    assert_eq!(
        env.tasks
            .list_tasks(TaskFilter {
                source: Some(TaskSource::Manual),
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
    // Ensure Result error type works on invalid FK in notes (nonexistent project_id)
    let bad_fk = env.notes.create_note(CreateNoteInput {
        title: "Invalid project link".into(),
        project_id: Some("missing-project".into()),
        ..Default::default()
    });
    assert!(matches!(bad_fk, Err(AppError::DbError(_))));
}

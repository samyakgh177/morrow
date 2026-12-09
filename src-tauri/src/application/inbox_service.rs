use std::sync::Arc;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::inbox::{
    ConvertInboxToNoteInput, ConvertInboxToTaskInput, ConvertedEntityType, CreateInboxItemInput,
    InboxFilter, InboxItem, InboxToNoteResult, InboxToTaskResult, UpdateInboxItemInput,
};
use crate::domain::note::{CreateNoteInput, Note};
use crate::domain::task::{
    CreateTaskInput, TaskEvent, TaskEventType, TaskExecution, validate_optional_date,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{
    activity_event_repo, inbox_repo, note_repo, settings_repo, task_event_repo, task_repo,
};

/// Application service for Quick Capture / Inbox management and transactional conversion
/// into manual tasks or Markdown notes.
pub struct InboxService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl InboxService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn capture_inbox_item(&self, input: CreateInboxItemInput) -> AppResult<InboxItem> {
        let now_iso = self.clock.now_utc_iso();
        let item_id = self.ids.next_id().to_string();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let item = InboxItem::new(item_id, input, now_iso.clone())?;
            let saved = inbox_repo::insert(tx, &item)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "captured".into(),
                    old_value: None,
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn get_inbox_item(&self, id: &str) -> AppResult<InboxItem> {
        self.db.read(|tx| inbox_repo::get(tx, id, false))
    }

    pub fn list_inbox_items(&self, filter: InboxFilter) -> AppResult<Vec<InboxItem>> {
        self.db.read(|tx| inbox_repo::list(tx, &filter))
    }

    pub fn list_inbox_activity(&self, inbox_item_id: &str) -> AppResult<Vec<ActivityEvent>> {
        self.db.read(|tx| {
            let _ = inbox_repo::get(tx, inbox_item_id, true)?;
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::InboxItem.as_str(),
                inbox_item_id,
            )
        })
    }

    pub fn update_inbox_item(&self, input: UpdateInboxItemInput) -> AppResult<InboxItem> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, &input.id, true)?;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;

            let changed = existing.item_type != updated.item_type
                || existing.title != updated.title
                || existing.body != updated.body
                || existing.scheduled_date != updated.scheduled_date
                || existing.priority != updated.priority;

            if !changed {
                return Ok(existing);
            }

            let saved = inbox_repo::update(tx, &updated)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "updated".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn archive_inbox_item(&self, id: &str) -> AppResult<InboxItem> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, id, true)?;
            let archived = existing.clone().apply_archive(now_iso.clone())?;
            let saved = inbox_repo::update(tx, &archived)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "archived".into(),
                    old_value: Some(existing.status.as_str().to_string()),
                    new_value: Some(saved.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn unarchive_inbox_item(&self, id: &str) -> AppResult<InboxItem> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, id, true)?;
            let restored = existing.clone().apply_unarchive(now_iso.clone())?;
            let saved = inbox_repo::update(tx, &restored)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "unarchived".into(),
                    old_value: Some(existing.status.as_str().to_string()),
                    new_value: Some(saved.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn delete_inbox_item(&self, id: &str) -> AppResult<()> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, id, true)?;
            existing.ensure_not_deleted()?;
            inbox_repo::soft_delete(tx, id, existing.version, &now_iso)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: existing.id,
                    event_type: "deleted".into(),
                    old_value: Some(existing.status.as_str().to_string()),
                    new_value: None,
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(())
        })
    }

    pub fn restore_inbox_item(&self, id: &str) -> AppResult<InboxItem> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Inbox item is not deleted.".into()));
            }
            let saved = inbox_repo::restore(tx, id, existing.version, &now_iso)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "restored".into(),
                    old_value: None,
                    new_value: Some(saved.status.as_str().to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    /// Atomically converts an unprocessed Inbox item into an ordinary manual task while
    /// preserving the original capture record, setting `processed` state, and logging
    /// `task_events` (`created`) and `activity_events` (`inbox_item:converted`).
    pub fn convert_inbox_to_task(
        &self,
        input: ConvertInboxToTaskInput,
    ) -> AppResult<InboxToTaskResult> {
        let now_iso = self.clock.now_utc_iso();
        let task_id = self.ids.next_id().to_string();
        let task_event_id = self.ids.next_id().to_string();
        let inbox_event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, &input.inbox_item_id, true)?;
            existing.ensure_convertible()?;

            let resolved_scheduled_date = match input.scheduled_date {
                Some(override_date) => validate_optional_date(override_date.as_deref())?,
                None => validate_optional_date(existing.scheduled_date.as_deref())?,
            };
            let sort_order = task_repo::next_sort_order(tx, resolved_scheduled_date.as_deref())?;

            let create_task_input = CreateTaskInput {
                title: input.title.unwrap_or_else(|| existing.title.clone()),
                description: match input.description {
                    Some(desc) => desc,
                    None => existing.body.clone(),
                },
                priority: Some(
                    input
                        .priority
                        .or(existing.priority)
                        .unwrap_or(settings.default_priority),
                ),
                scheduled_date: resolved_scheduled_date,
                planned_start: None,
                planned_end: None,
                estimated_minutes: None,
                notes: None,
                rollover_policy: Some(
                    input
                        .rollover_policy
                        .unwrap_or(settings.default_rollover_policy),
                ),
                sort_order: Some(sort_order),
                ..Default::default()
            };

            let task = TaskExecution::new_manual(
                task_id,
                create_task_input,
                settings.default_priority,
                settings.default_rollover_policy,
                now_iso.clone(),
            )?;
            let saved_task = task_repo::insert_manual(tx, &task)?;

            task_event_repo::insert(
                tx,
                &TaskEvent {
                    id: task_event_id,
                    task_execution_id: saved_task.id.clone(),
                    event_type: TaskEventType::Created,
                    old_value: Some(format!("inbox_item:{}", existing.id)),
                    new_value: serde_json::to_string(&saved_task).ok(),
                    occurred_at: now_iso.clone(),
                    device_id: settings.device_id.clone(),
                },
            )?;

            let processed = existing.clone().apply_conversion(
                ConvertedEntityType::Task,
                saved_task.id.clone(),
                now_iso.clone(),
            )?;
            let saved_inbox = inbox_repo::update(tx, &processed)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: inbox_event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved_inbox.id.clone(),
                    event_type: "converted".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&saved_inbox).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(InboxToTaskResult {
                inbox_item: saved_inbox,
                task: saved_task,
            })
        })
    }

    /// Atomically converts an unprocessed Inbox item into a Markdown note linked back to the
    /// original capture via `notes.inbox_item_id`, preserving original capture metadata.
    pub fn convert_inbox_to_note(
        &self,
        input: ConvertInboxToNoteInput,
    ) -> AppResult<InboxToNoteResult> {
        let now_iso = self.clock.now_utc_iso();
        let note_id = self.ids.next_id().to_string();
        let note_event_id = self.ids.next_id().to_string();
        let inbox_event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = inbox_repo::get(tx, &input.inbox_item_id, true)?;
            existing.ensure_convertible()?;

            let note = Note::new(
                note_id,
                CreateNoteInput {
                    title: input.title.unwrap_or_else(|| existing.title.clone()),
                    body: Some(
                        input
                            .body
                            .unwrap_or_else(|| existing.body.clone().unwrap_or_default()),
                    ),
                    is_pinned: input.is_pinned,
                    area_id: None,
                    project_id: None,
                    goal_id: None,
                    inbox_item_id: Some(existing.id.clone()),
                    daily_review_id: None,
                },
                now_iso.clone(),
            )?;
            let saved_note = note_repo::insert(tx, &note)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: note_event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
                    entity_id: saved_note.id.clone(),
                    event_type: "created".into(),
                    old_value: Some(format!("inbox_item:{}", existing.id)),
                    new_value: serde_json::to_string(&saved_note).ok(),
                    occurred_at: now_iso.clone(),
                    device_id: settings.device_id.clone(),
                },
            )?;

            let processed = existing.clone().apply_conversion(
                ConvertedEntityType::Note,
                saved_note.id.clone(),
                now_iso.clone(),
            )?;
            let saved_inbox = inbox_repo::update(tx, &processed)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: inbox_event_id,
                    entity_type: ActivityEntityType::InboxItem.as_str().to_string(),
                    entity_id: saved_inbox.id.clone(),
                    event_type: "converted".into(),
                    old_value: serde_json::to_string(&existing).ok(),
                    new_value: serde_json::to_string(&saved_inbox).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;

            Ok(InboxToNoteResult {
                inbox_item: saved_inbox,
                note: saved_note,
            })
        })
    }
}

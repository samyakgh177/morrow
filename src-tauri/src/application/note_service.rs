use std::sync::Arc;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::note::{CreateNoteInput, Note, NoteFilter, UpdateNoteInput};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, note_repo, settings_repo};

/// Application service for Markdown notes lifecycle and immutable activity recording.
pub struct NoteService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl NoteService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn create_note(&self, input: CreateNoteInput) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let note_id = self.ids.next_id().to_string();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let note = Note::new(note_id, input, now_iso.clone())?;
            let saved = note_repo::insert(tx, &note)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "created".into(),
                    old_value: None,
                    new_value: serde_json::to_string(&saved).ok(),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn get_note(&self, id: &str) -> AppResult<Note> {
        self.db.read(|tx| note_repo::get(tx, id, false))
    }

    pub fn list_notes(&self, filter: NoteFilter) -> AppResult<Vec<Note>> {
        self.db.read(|tx| note_repo::list(tx, &filter))
    }

    pub fn list_note_activity(&self, note_id: &str) -> AppResult<Vec<ActivityEvent>> {
        self.db.read(|tx| {
            let _ = note_repo::get(tx, note_id, true)?;
            activity_event_repo::list_for_entity(
                tx,
                ActivityEntityType::Note.as_str(),
                note_id,
            )
        })
    }

    pub fn update_note(&self, input: UpdateNoteInput) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, &input.id, true)?;
            let updated = existing.clone().apply_update(input, now_iso.clone())?;

            let changed = existing.title != updated.title
                || existing.body != updated.body
                || existing.is_pinned != updated.is_pinned
                || existing.area_id != updated.area_id
                || existing.project_id != updated.project_id
                || existing.goal_id != updated.goal_id;

            if !changed {
                return Ok(existing);
            }

            let saved = note_repo::update(tx, &updated)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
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

    pub fn set_note_pinned(&self, id: &str, is_pinned: bool) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, id, true)?;
            let updated = existing.clone().apply_pinned(is_pinned, now_iso.clone())?;

            if existing.is_pinned == updated.is_pinned {
                return Ok(existing);
            }

            let saved = note_repo::update(tx, &updated)?;
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: if is_pinned { "pinned" } else { "unpinned" }.into(),
                    old_value: Some(existing.is_pinned.to_string()),
                    new_value: Some(saved.is_pinned.to_string()),
                    occurred_at: now_iso,
                    device_id: settings.device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn archive_note(&self, id: &str) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, id, true)?;
            let archived = existing.clone().apply_archive(now_iso.clone())?;
            let saved = note_repo::update(tx, &archived)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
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

    pub fn unarchive_note(&self, id: &str) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, id, true)?;
            let restored = existing.clone().apply_unarchive(now_iso.clone())?;
            let saved = note_repo::update(tx, &restored)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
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

    pub fn delete_note(&self, id: &str) -> AppResult<()> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, id, true)?;
            existing.ensure_not_deleted()?;
            note_repo::soft_delete(tx, id, existing.version, &now_iso)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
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

    pub fn restore_note(&self, id: &str) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        let event_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let existing = note_repo::get(tx, id, true)?;
            if existing.deleted_at.is_none() {
                return Err(AppError::Validation("Note is not deleted.".into()));
            }
            let saved = note_repo::restore(tx, id, existing.version, &now_iso)?;

            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: event_id,
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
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
}

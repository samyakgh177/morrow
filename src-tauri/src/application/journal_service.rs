use std::sync::Arc;

use crate::domain::activity::{ActivityEntityType, ActivityEvent};
use crate::domain::clock::Clock;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::journal::{
    CreateReviewNoteInput, DailyReview, UpsertDailyReviewInput, validate_review_date,
};
use crate::domain::note::{CreateNoteInput, Note, NoteFilter};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{activity_event_repo, daily_review_repo, note_repo};

pub struct JournalService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl JournalService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    pub fn get_daily_review(&self, review_date: &str) -> AppResult<Option<DailyReview>> {
        let valid_date = validate_review_date(review_date)?;
        self.db
            .read(|tx| daily_review_repo::get_by_date(tx, &valid_date))
    }

    pub fn list_daily_reviews(&self, limit: i32, offset: i32) -> AppResult<Vec<DailyReview>> {
        self.db
            .read(|tx| daily_review_repo::list_recent(tx, limit, offset))
    }

    pub fn upsert_daily_review(&self, input: UpsertDailyReviewInput) -> AppResult<DailyReview> {
        let valid_date = validate_review_date(&input.review_date)?;
        let now_iso = self.clock.now_utc_iso();
        let review_id = self.ids.next_id().to_string();

        self.db.transaction(|tx| {
            let existing = daily_review_repo::get_by_date(tx, &valid_date)?;
            match existing {
                None => {
                    if input.expected_version.is_some() {
                        return Err(AppError::Validation(
                            "Daily review does not exist yet or was deleted.".into(),
                        ));
                    }
                    let review = DailyReview::new(review_id, input, now_iso.clone())?;
                    let saved = daily_review_repo::insert(tx, &review)?;
                    record_review_activity(
                        tx,
                        self.ids.next_id().to_string(),
                        &saved.id,
                        "created",
                        None,
                        Some(&saved.review_date),
                        &now_iso,
                    )?;
                    Ok(saved)
                }
                Some(current) => {
                    if input.expected_version != Some(current.version) {
                        return Err(AppError::Validation(
                            "Daily review was modified concurrently. Reload and try again.".into(),
                        ));
                    }
                    let (updated, changed) = current.apply_update(input, now_iso.clone())?;
                    let saved = daily_review_repo::update(tx, &updated)?;
                    if changed {
                        record_review_activity(
                            tx,
                            self.ids.next_id().to_string(),
                            &saved.id,
                            "updated",
                            None,
                            Some(&saved.review_date),
                            &now_iso,
                        )?;
                    }
                    Ok(saved)
                }
            }
        })
    }

    pub fn delete_daily_review(&self, id: &str, expected_version: i32) -> AppResult<()> {
        let now_iso = self.clock.now_utc_iso();
        self.db.transaction(|tx| {
            let existing = daily_review_repo::get_by_id(tx, id, false)?;
            daily_review_repo::soft_delete(tx, &existing.id, expected_version, &now_iso)?;
            // Preserve linked notes' content while clearing the review link.
            note_repo::clear_daily_review_links(tx, &existing.id)?;
            record_review_activity(
                tx,
                self.ids.next_id().to_string(),
                &existing.id,
                "deleted",
                Some(&existing.review_date),
                None,
                &now_iso,
            )?;
            Ok(())
        })
    }

    pub fn list_review_notes(&self, review_id: &str) -> AppResult<Vec<Note>> {
        self.db.read(|tx| {
            let _ = daily_review_repo::get_by_id(tx, review_id, false)?;
            note_repo::list(
                tx,
                &NoteFilter {
                    daily_review_id: Some(review_id.to_string()),
                    include_deleted: Some(false),
                    ..Default::default()
                },
            )
        })
    }

    pub fn create_review_note(&self, input: CreateReviewNoteInput) -> AppResult<Note> {
        let note_id = self.ids.next_id().to_string();
        let now_iso = self.clock.now_utc_iso();

        self.db.transaction(|tx| {
            let review = daily_review_repo::get_by_id(tx, &input.review_id, false)?;
            let note = Note::new(
                note_id,
                CreateNoteInput {
                    title: input.title,
                    body: input.body,
                    daily_review_id: Some(review.id.clone()),
                    ..Default::default()
                },
                now_iso.clone(),
            )?;
            let saved = note_repo::insert(tx, &note)?;
            let device_id = read_device_id(tx);
            activity_event_repo::insert(
                tx,
                &ActivityEvent {
                    id: self.ids.next_id().to_string(),
                    entity_type: ActivityEntityType::Note.as_str().to_string(),
                    entity_id: saved.id.clone(),
                    event_type: "created".to_string(),
                    old_value: None,
                    new_value: Some(
                        serde_json::json!({
                            "title": saved.title,
                            "dailyReviewId": review.id
                        })
                        .to_string(),
                    ),
                    occurred_at: now_iso,
                    device_id,
                },
            )?;
            Ok(saved)
        })
    }

    pub fn link_note_to_review(
        &self,
        note_id: &str,
        review_id: &str,
        note_version: i32,
    ) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        self.db.transaction(|tx| {
            let review = daily_review_repo::get_by_id(tx, review_id, false)?;
            let note = note_repo::get(tx, note_id, false)?;
            if let Some(ref current_review_id) = note.daily_review_id
                && current_review_id != &review.id
            {
                return Err(AppError::Validation(
                    "Note is already linked to another daily review. Unlink it first.".into(),
                ));
            }
            note_repo::set_daily_review_link(tx, &note.id, Some(&review.id), note_version, &now_iso)
        })
    }

    pub fn unlink_note_from_review(&self, note_id: &str, note_version: i32) -> AppResult<Note> {
        let now_iso = self.clock.now_utc_iso();
        self.db.transaction(|tx| {
            let note = note_repo::get(tx, note_id, false)?;
            note_repo::set_daily_review_link(tx, &note.id, None, note_version, &now_iso)
        })
    }
}

fn read_device_id(tx: &rusqlite::Transaction<'_>) -> String {
    tx.query_row("SELECT device_id FROM app_settings WHERE id = 1", [], |r| {
        r.get(0)
    })
    .unwrap_or_else(|_| "local".to_string())
}

fn record_review_activity(
    tx: &rusqlite::Transaction<'_>,
    event_id: String,
    review_id: &str,
    event_type: &str,
    old_date: Option<&str>,
    new_date: Option<&str>,
    occurred_at: &str,
) -> AppResult<()> {
    let device_id = read_device_id(tx);
    activity_event_repo::insert(
        tx,
        &ActivityEvent {
            id: event_id,
            entity_type: ActivityEntityType::DailyReview.as_str().to_string(),
            entity_id: review_id.to_string(),
            event_type: event_type.to_string(),
            old_value: old_date.map(|d| serde_json::json!({ "reviewDate": d }).to_string()),
            new_value: new_date.map(|d| serde_json::json!({ "reviewDate": d }).to_string()),
            occurred_at: occurred_at.to_string(),
            device_id,
        },
    )
}

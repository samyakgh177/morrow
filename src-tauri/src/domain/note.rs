use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::task::{deserialize_patch_field, validate_title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NoteStatus {
    Active,
    Archived,
}

impl NoteStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "active" => Ok(Self::Active),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid note status: {value}"
            ))),
        }
    }
}

/// Markdown note entity mapped to `notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub status: NoteStatus,
    pub is_pinned: bool,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub inbox_item_id: Option<String>,
    pub daily_review_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Input for creating a Markdown note.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateNoteInput {
    pub title: String,
    pub body: Option<String>,
    pub is_pinned: Option<bool>,
    pub area_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub inbox_item_id: Option<String>,
    pub daily_review_id: Option<String>,
}

/// Input for updating an existing Markdown note.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNoteInput {
    pub id: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub is_pinned: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub area_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub project_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub goal_id: Option<Option<String>>,
}

/// Query filter for listing Markdown notes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NoteFilter {
    pub status: Option<NoteStatus>,
    pub is_pinned: Option<bool>,
    pub search: Option<String>,
    pub daily_review_id: Option<String>,
    pub include_deleted: Option<bool>,
}

fn normalize_optional_id(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

impl Note {
    /// Constructs a validated new active Markdown note.
    pub fn new(id: String, input: CreateNoteInput, now_utc_iso: String) -> AppResult<Self> {
        let title = validate_title(&input.title)?;
        let body = input.body.unwrap_or_default();

        Ok(Self {
            id,
            title,
            body,
            status: NoteStatus::Active,
            is_pinned: input.is_pinned.unwrap_or(false),
            area_id: normalize_optional_id(input.area_id),
            project_id: normalize_optional_id(input.project_id),
            goal_id: normalize_optional_id(input.goal_id),
            inbox_item_id: normalize_optional_id(input.inbox_item_id),
            daily_review_id: normalize_optional_id(input.daily_review_id),
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn ensure_not_deleted(&self) -> AppResult<()> {
        if self.deleted_at.is_some() {
            return Err(AppError::NotFound("Note has been deleted.".into()));
        }
        Ok(())
    }

    /// Applies validated field updates while preserving Markdown source text verbatim.
    pub fn apply_update(mut self, input: UpdateNoteInput, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;

        if let Some(title) = input.title {
            self.title = validate_title(&title)?;
        }
        if let Some(body) = input.body {
            self.body = body;
        }
        if let Some(is_pinned) = input.is_pinned {
            self.is_pinned = is_pinned;
        }
        if let Some(area_id) = input.area_id {
            self.area_id = normalize_optional_id(area_id);
        }
        if let Some(project_id) = input.project_id {
            self.project_id = normalize_optional_id(project_id);
        }
        if let Some(goal_id) = input.goal_id {
            self.goal_id = normalize_optional_id(goal_id);
        }

        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn apply_pinned(mut self, is_pinned: bool, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;
        self.is_pinned = is_pinned;
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn apply_archive(mut self, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;
        if self.status == NoteStatus::Archived {
            return Err(AppError::InvalidTransition(
                "Note is already archived.".into(),
            ));
        }
        self.status = NoteStatus::Archived;
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn apply_unarchive(mut self, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;
        if self.status == NoteStatus::Active {
            return Err(AppError::InvalidTransition(
                "Note is already active.".into(),
            ));
        }
        self.status = NoteStatus::Active;
        self.updated_at = now_utc_iso;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_markdown_source_and_validates_title_and_archive_transitions() {
        let err = Note::new(
            "n1".into(),
            CreateNoteInput {
                title: "   ".into(),
                ..Default::default()
            },
            "2026-05-10T09:00:00.000Z".into(),
        )
        .unwrap_err();
        assert_eq!(err.code(), crate::domain::error::ErrorCode::Validation);

        let markdown = "# Heading\n\n  - item 1\n  - **item 2**\n\n<script>raw</script>\n";
        let note = Note::new(
            "n1".into(),
            CreateNoteInput {
                title: "  My Note  ".into(),
                body: Some(markdown.into()),
                is_pinned: Some(true),
                ..Default::default()
            },
            "2026-05-10T09:00:00.000Z".into(),
        )
        .unwrap();

        assert_eq!(note.title, "My Note");
        assert_eq!(note.body, markdown);
        assert!(note.is_pinned);
        assert_eq!(note.status, NoteStatus::Active);

        let archived = note
            .clone()
            .apply_archive("2026-05-10T09:01:00.000Z".into())
            .unwrap();
        assert_eq!(archived.status, NoteStatus::Archived);

        let double_archive = archived
            .clone()
            .apply_archive("2026-05-10T09:02:00.000Z".into())
            .unwrap_err();
        assert_eq!(
            double_archive.code(),
            crate::domain::error::ErrorCode::InvalidTransition
        );

        let unarchived = archived
            .apply_unarchive("2026-05-10T09:03:00.000Z".into())
            .unwrap();
        assert_eq!(unarchived.status, NoteStatus::Active);
    }
}

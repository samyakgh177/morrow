use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};
use crate::domain::note::Note;
use crate::domain::settings::{Priority, RolloverPolicy};
use crate::domain::task::{
    TaskExecution, deserialize_patch_field, validate_optional_date, validate_title,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum InboxItemType {
    Task,
    Idea,
    Note,
    Reminder,
}

impl InboxItemType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Idea => "idea",
            Self::Note => "note",
            Self::Reminder => "reminder",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "task" => Ok(Self::Task),
            "idea" => Ok(Self::Idea),
            "note" => Ok(Self::Note),
            "reminder" => Ok(Self::Reminder),
            _ => Err(AppError::Validation(format!(
                "Invalid inbox item type: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum InboxStatus {
    Inbox,
    Processed,
    Archived,
}

impl InboxStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Processed => "processed",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "inbox" => Ok(Self::Inbox),
            "processed" => Ok(Self::Processed),
            "archived" => Ok(Self::Archived),
            _ => Err(AppError::Validation(format!(
                "Invalid inbox status: {value}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ConvertedEntityType {
    Task,
    Project,
    Goal,
    Note,
    CalendarEvent,
}

impl ConvertedEntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Project => "project",
            Self::Goal => "goal",
            Self::Note => "note",
            Self::CalendarEvent => "calendar_event",
        }
    }

    pub fn from_db(value: &str) -> AppResult<Self> {
        match value {
            "task" => Ok(Self::Task),
            "project" => Ok(Self::Project),
            "goal" => Ok(Self::Goal),
            "note" => Ok(Self::Note),
            "calendar_event" => Ok(Self::CalendarEvent),
            _ => Err(AppError::Validation(format!(
                "Invalid converted entity type: {value}"
            ))),
        }
    }
}

/// Quick capture / Inbox record mapped to `inbox_items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxItem {
    pub id: String,
    pub item_type: InboxItemType,
    pub title: String,
    pub body: Option<String>,
    pub status: InboxStatus,
    pub scheduled_date: Option<String>,
    pub priority: Option<Priority>,
    pub converted_entity_type: Option<ConvertedEntityType>,
    pub converted_entity_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

/// Input for capturing a new Inbox item.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateInboxItemInput {
    pub item_type: Option<InboxItemType>,
    pub title: String,
    pub body: Option<String>,
    pub scheduled_date: Option<String>,
    pub priority: Option<Priority>,
}

/// Input for updating an unprocessed Inbox item.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInboxItemInput {
    pub id: String,
    pub item_type: Option<InboxItemType>,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub body: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub scheduled_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<Priority>)]
    pub priority: Option<Option<Priority>>,
}

/// Query filter for listing Inbox items.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxFilter {
    pub status: Option<InboxStatus>,
    pub item_type: Option<InboxItemType>,
    pub include_deleted: Option<bool>,
}

/// Input for converting an unprocessed Inbox item into an ordinary manual task.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConvertInboxToTaskInput {
    pub inbox_item_id: String,
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    #[specta(type = Option<String>)]
    pub scheduled_date: Option<Option<String>>,
    pub priority: Option<Priority>,
    pub rollover_policy: Option<RolloverPolicy>,
}

/// Result returned after atomically converting an Inbox item into a manual task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxToTaskResult {
    pub inbox_item: InboxItem,
    pub task: TaskExecution,
}

/// Input for converting an unprocessed Inbox item into a Markdown note.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConvertInboxToNoteInput {
    pub inbox_item_id: String,
    pub title: Option<String>,
    pub body: Option<String>,
    pub is_pinned: Option<bool>,
}

/// Result returned after atomically converting an Inbox item into a Markdown note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxToNoteResult {
    pub inbox_item: InboxItem,
    pub note: Note,
}

fn normalize_capture_body(raw: Option<String>) -> Option<String> {
    raw.filter(|s| !s.trim().is_empty())
}

impl InboxItem {
    /// Builds a validated new unprocessed `InboxItem`.
    pub fn new(id: String, input: CreateInboxItemInput, now_utc_iso: String) -> AppResult<Self> {
        let title = validate_title(&input.title)?;
        let scheduled_date = validate_optional_date(input.scheduled_date.as_deref())?;

        Ok(Self {
            id,
            item_type: input.item_type.unwrap_or(InboxItemType::Task),
            title,
            body: normalize_capture_body(input.body),
            status: InboxStatus::Inbox,
            scheduled_date,
            priority: input.priority,
            converted_entity_type: None,
            converted_entity_id: None,
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn ensure_not_deleted(&self) -> AppResult<()> {
        if self.deleted_at.is_some() {
            return Err(AppError::NotFound("Inbox item has been deleted.".into()));
        }
        Ok(())
    }

    pub fn ensure_editable_inbox(&self) -> AppResult<()> {
        self.ensure_not_deleted()?;
        if self.status != InboxStatus::Inbox {
            return Err(AppError::InvalidTransition(
                "Only active unprocessed inbox items can be modified.".into(),
            ));
        }
        Ok(())
    }

    pub fn ensure_convertible(&self) -> AppResult<()> {
        self.ensure_not_deleted()?;
        if self.status != InboxStatus::Inbox
            || self.converted_entity_type.is_some()
            || self.converted_entity_id.is_some()
        {
            return Err(AppError::InvalidTransition(
                "Only unprocessed inbox items can be converted.".into(),
            ));
        }
        Ok(())
    }

    /// Applies validated updates to an unprocessed Inbox item.
    pub fn apply_update(
        mut self,
        input: UpdateInboxItemInput,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        self.ensure_editable_inbox()?;

        if let Some(item_type) = input.item_type {
            self.item_type = item_type;
        }
        if let Some(title) = input.title {
            self.title = validate_title(&title)?;
        }
        if let Some(body) = input.body {
            self.body = normalize_capture_body(body);
        }
        if let Some(scheduled_date) = input.scheduled_date {
            self.scheduled_date = validate_optional_date(scheduled_date.as_deref())?;
        }
        if let Some(priority) = input.priority {
            self.priority = priority;
        }

        self.updated_at = now_utc_iso;
        Ok(self)
    }

    /// Transitions an unprocessed Inbox item to `processed` while preserving capture metadata.
    pub fn apply_conversion(
        mut self,
        target_type: ConvertedEntityType,
        target_id: String,
        now_utc_iso: String,
    ) -> AppResult<Self> {
        self.ensure_convertible()?;
        self.status = InboxStatus::Processed;
        self.converted_entity_type = Some(target_type);
        self.converted_entity_id = Some(target_id);
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn apply_archive(mut self, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;
        if self.status != InboxStatus::Inbox {
            return Err(AppError::InvalidTransition(
                "Only unprocessed inbox items can be archived.".into(),
            ));
        }
        self.status = InboxStatus::Archived;
        self.updated_at = now_utc_iso;
        Ok(self)
    }

    pub fn apply_unarchive(mut self, now_utc_iso: String) -> AppResult<Self> {
        self.ensure_not_deleted()?;
        if self.status != InboxStatus::Archived {
            return Err(AppError::InvalidTransition(
                "Only archived inbox items can be restored to inbox.".into(),
            ));
        }
        self.status = InboxStatus::Inbox;
        self.updated_at = now_utc_iso;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::error::ErrorCode;

    #[test]
    fn validates_inbox_creation_conversion_and_prevents_double_conversion() {
        let bad = InboxItem::new(
            "i1".into(),
            CreateInboxItemInput {
                title: "  ".into(),
                ..Default::default()
            },
            "2026-05-10T09:00:00.000Z".into(),
        )
        .unwrap_err();
        assert_eq!(bad.code(), ErrorCode::Validation);

        let bad_date = InboxItem::new(
            "i1".into(),
            CreateInboxItemInput {
                title: "Capture".into(),
                scheduled_date: Some("2026-02-30".into()),
                ..Default::default()
            },
            "2026-05-10T09:00:00.000Z".into(),
        )
        .unwrap_err();
        assert_eq!(bad_date.code(), ErrorCode::Validation);

        let item = InboxItem::new(
            "i1".into(),
            CreateInboxItemInput {
                item_type: Some(InboxItemType::Idea),
                title: "  Draft blog post  ".into(),
                body: Some("- outline\n- intro".into()),
                scheduled_date: Some("2026-05-12".into()),
                priority: Some(Priority::High),
            },
            "2026-05-10T09:00:00.000Z".into(),
        )
        .unwrap();

        let processed = item
            .apply_conversion(
                ConvertedEntityType::Note,
                "note-1".into(),
                "2026-05-10T09:05:00.000Z".into(),
            )
            .unwrap();
        assert_eq!(processed.status, InboxStatus::Processed);
        assert_eq!(processed.title, "Draft blog post");
        assert_eq!(processed.body.as_deref(), Some("- outline\n- intro"));
        assert_eq!(processed.scheduled_date.as_deref(), Some("2026-05-12"));
        assert_eq!(processed.priority, Some(Priority::High));

        let double_conv = processed
            .apply_conversion(
                ConvertedEntityType::Task,
                "task-1".into(),
                "2026-05-10T09:06:00.000Z".into(),
            )
            .unwrap_err();
        assert_eq!(double_conv.code(), ErrorCode::InvalidTransition);
    }
}

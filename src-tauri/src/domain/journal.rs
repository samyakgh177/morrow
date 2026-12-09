use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DailyReview {
    pub id: String,
    pub review_date: String,
    pub went_well: Option<String>,
    pub to_improve: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpsertDailyReviewInput {
    pub review_date: String,
    pub went_well: Option<String>,
    pub to_improve: Option<String>,
    pub notes: Option<String>,
    pub expected_version: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateReviewNoteInput {
    pub review_id: String,
    pub title: String,
    pub body: Option<String>,
}

pub fn validate_review_date(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.len() != 10 {
        return Err(AppError::Validation(
            "Review date must use YYYY-MM-DD format.".into(),
        ));
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map_err(|_| AppError::Validation("Review date must be a valid YYYY-MM-DD date.".into()))?;
    Ok(trimmed.to_string())
}

pub fn normalize_reflection_text(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

impl DailyReview {
    pub fn new(id: String, input: UpsertDailyReviewInput, now_utc_iso: String) -> AppResult<Self> {
        let review_date = validate_review_date(&input.review_date)?;
        Ok(Self {
            id,
            review_date,
            went_well: normalize_reflection_text(input.went_well),
            to_improve: normalize_reflection_text(input.to_improve),
            notes: normalize_reflection_text(input.notes),
            created_at: now_utc_iso.clone(),
            updated_at: now_utc_iso,
            deleted_at: None,
            version: 1,
        })
    }

    pub fn apply_update(
        mut self,
        input: UpsertDailyReviewInput,
        now_utc_iso: String,
    ) -> AppResult<(Self, bool)> {
        let went_well = normalize_reflection_text(input.went_well);
        let to_improve = normalize_reflection_text(input.to_improve);
        let notes = normalize_reflection_text(input.notes);

        let changed =
            self.went_well != went_well || self.to_improve != to_improve || self.notes != notes;

        self.went_well = went_well;
        self.to_improve = to_improve;
        self.notes = notes;
        self.updated_at = now_utc_iso;
        Ok((self, changed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_review_dates_and_normalizes_reflection_fields() {
        assert!(validate_review_date("2026-12-10").is_ok());
        assert!(validate_review_date("2026-13-01").is_err());
        assert!(validate_review_date("12/10/2026").is_err());

        let review = DailyReview::new(
            "r1".into(),
            UpsertDailyReviewInput {
                review_date: "2026-12-10".into(),
                went_well: Some("  Shipped M9  ".into()),
                to_improve: Some("   ".into()),
                notes: None,
                expected_version: None,
            },
            "2026-12-10T10:00:00.000Z".into(),
        )
        .unwrap();

        assert_eq!(review.went_well.as_deref(), Some("Shipped M9"));
        assert_eq!(review.to_improve, None);
        assert_eq!(review.version, 1);
    }
}

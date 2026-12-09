use std::collections::HashSet;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum HistoryDomain {
    Tasks,
    Recurrence,
    Habits,
    Plans,
    Calendar,
    TimeLogs,
    Journal,
    Organization,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFilter {
    pub date_from: String,
    pub date_to: String,
    pub domain: Option<HistoryDomain>,
    pub entity_type: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i32>,
    pub offset: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub domain: HistoryDomain,
    pub entity_type: String,
    pub entity_id: Option<String>,
    pub event_type: String,
    pub title: String,
    pub summary: Option<String>,
    pub status: Option<String>,
    pub duration_seconds: Option<i32>,
    pub logical_date: String,
    pub occurred_at: String,
    pub is_entity_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPageResult {
    pub items: Vec<HistoryEntry>,
    pub total_count: i32,
    pub has_more: bool,
}

pub fn validate_history_date_range(
    date_from: &str,
    date_to: &str,
) -> AppResult<(NaiveDate, NaiveDate)> {
    let from = NaiveDate::parse_from_str(date_from.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation("dateFrom must use YYYY-MM-DD format.".into()))?;
    let to = NaiveDate::parse_from_str(date_to.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::Validation("dateTo must use YYYY-MM-DD format.".into()))?;
    if from > to {
        return Err(AppError::Validation(
            "dateFrom cannot be after dateTo.".into(),
        ));
    }
    Ok((from, to))
}

/// Deduplicates history entries by stable `id`, applies optional filters, sorts
/// deterministically (newest first, tie-broken by `id` descending), and paginates.
pub fn finalize_history_page(
    entries: Vec<HistoryEntry>,
    filter: &HistoryFilter,
    date_from: &str,
    date_to: &str,
) -> HistoryPageResult {
    let mut seen_ids = HashSet::new();
    let mut filtered = Vec::new();

    let status_filter = filter
        .status
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let entity_type_filter = filter
        .entity_type
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    for entry in entries {
        if entry.logical_date.as_str() < date_from || entry.logical_date.as_str() > date_to {
            continue;
        }
        if let Some(d) = filter.domain
            && entry.domain != d
        {
            continue;
        }
        if let Some(ref et) = entity_type_filter
            && entry.entity_type.to_lowercase() != *et
        {
            continue;
        }
        if let Some(ref st) = status_filter {
            let matches_status = entry
                .status
                .as_deref()
                .map(|s| s.to_lowercase() == *st)
                .unwrap_or(false);
            if !matches_status && entry.event_type.to_lowercase() != *st {
                continue;
            }
        }
        if !seen_ids.insert(entry.id.clone()) {
            continue;
        }
        filtered.push(entry);
    }

    filtered.sort_by(|a, b| {
        b.occurred_at
            .cmp(&a.occurred_at)
            .then_with(|| b.logical_date.cmp(&a.logical_date))
            .then_with(|| b.id.cmp(&a.id))
    });

    let total_count = filtered.len() as i32;
    let limit = filter.limit.unwrap_or(50).clamp(1, 200) as usize;
    let offset = filter.offset.unwrap_or(0).max(0) as usize;
    let items: Vec<HistoryEntry> = filtered.into_iter().skip(offset).take(limit).collect();
    let has_more = (offset + items.len()) < total_count as usize;

    HistoryPageResult {
        items,
        total_count,
        has_more,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(id: &str, occurred_at: &str, domain: HistoryDomain) -> HistoryEntry {
        HistoryEntry {
            id: id.to_string(),
            domain,
            entity_type: "task".into(),
            entity_id: Some("t1".into()),
            event_type: "status_changed".into(),
            title: "Sample".into(),
            summary: None,
            status: Some("done".into()),
            duration_seconds: None,
            logical_date: "2026-12-10".into(),
            occurred_at: occurred_at.to_string(),
            is_entity_available: true,
        }
    }

    #[test]
    fn deduplicates_sorts_stably_and_paginates() {
        let entries = vec![
            sample_entry("e1", "2026-12-10T10:00:00.000Z", HistoryDomain::Tasks),
            sample_entry("e1", "2026-12-10T10:00:00.000Z", HistoryDomain::Tasks),
            sample_entry("e2", "2026-12-10T10:00:00.000Z", HistoryDomain::Tasks),
            sample_entry("e3", "2026-12-10T12:00:00.000Z", HistoryDomain::Habits),
        ];

        let page = finalize_history_page(
            entries,
            &HistoryFilter {
                date_from: "2026-12-01".into(),
                date_to: "2026-12-10".into(),
                limit: Some(2),
                offset: Some(0),
                ..Default::default()
            },
            "2026-12-01",
            "2026-12-10",
        );

        assert_eq!(page.total_count, 3);
        assert!(page.has_more);
        assert_eq!(page.items[0].id, "e3");
        assert_eq!(page.items[1].id, "e2");
    }
}

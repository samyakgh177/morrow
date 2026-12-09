use std::sync::Arc;

use crate::domain::error::AppResult;
use crate::domain::history::{
    HistoryFilter, HistoryPageResult, finalize_history_page, validate_history_date_range,
};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{history_repo, settings_repo};

pub struct HistoryService {
    db: Arc<Database>,
}

impl HistoryService {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    pub fn list_history_entries(&self, filter: HistoryFilter) -> AppResult<HistoryPageResult> {
        let (from_date, to_date) = validate_history_date_range(&filter.date_from, &filter.date_to)?;
        let from_str = from_date.format("%Y-%m-%d").to_string();
        let to_str = to_date.format("%Y-%m-%d").to_string();

        let entries = self.db.read(|tx| {
            let settings = settings_repo::get(tx)?;
            let clock_config = settings.clock_config()?;
            history_repo::query_bounded_history(
                tx,
                from_date,
                to_date,
                &clock_config,
                filter.domain,
            )
        })?;

        Ok(finalize_history_page(entries, &filter, &from_str, &to_str))
    }
}

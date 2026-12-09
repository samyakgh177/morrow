use std::collections::HashSet;
use std::sync::Arc;

use chrono::NaiveDate;
use rusqlite::Transaction;

use crate::domain::clock::{Clock, format_utc_ms};
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::rollover::{
    CarryDismissedPayload, CarryOverSnapshot, RolloverAction, RolloverSummary,
    apply_carry_forward, classify_automatic_rollover, is_dismissed_for_overdue_date,
    validate_prompt_resolution_candidate,
};
use crate::domain::task::{TaskEvent, TaskEventType, TaskExecution};
use crate::infrastructure::db::Database;
use crate::infrastructure::sqlite_repos::{settings_repo, task_event_repo, task_repo};

/// Application service for explicit logical-day manual task rollover and `ask` resolution.
pub struct RolloverService {
    db: Arc<Database>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdGenerator>,
}

impl RolloverService {
    pub fn new(db: Arc<Database>, clock: Arc<dyn Clock>, ids: Arc<dyn IdGenerator>) -> Self {
        Self { db, clock, ids }
    }

    /// Evaluates eligible overdue manual tasks against the current logical day and settings.
    ///
    /// Automatic rollover is idempotent: calling this repeatedly on the same logical day
    /// will not move already-rolled tasks or create duplicate audit events.
    pub fn run_rollover(&self) -> AppResult<RolloverSummary> {
        let now_utc = self.clock.now_utc();
        let now_iso = format_utc_ms(now_utc);

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let logical_today_str = logical_today.format("%Y-%m-%d").to_string();

            if !settings.auto_rollover_enabled {
                return Ok(RolloverSummary {
                    logical_today: logical_today_str,
                    auto_rollover_enabled: false,
                    carried_over: Vec::new(),
                    pending_asks: Vec::new(),
                });
            }

            let candidates = task_repo::list_overdue_manual_candidates(tx, &logical_today_str)?;
            let mut next_order: Option<i32> = None;
            let mut carried_over = Vec::new();
            let mut pending_asks = Vec::new();

            for task in candidates {
                let events = task_event_repo::list_for_task(tx, &task.id)?;
                let dismissed = task
                    .scheduled_date
                    .as_deref()
                    .is_some_and(|date| is_dismissed_for_overdue_date(&events, date));

                match classify_automatic_rollover(&task, logical_today, &settings, dismissed) {
                    RolloverAction::CarryForward => {
                        let order = match next_order {
                            Some(current) => current,
                            None => task_repo::next_sort_order(tx, Some(&logical_today_str))?,
                        };
                        let event_id = self.ids.next_id().to_string();
                        let saved = execute_carry_forward(
                            tx,
                            task,
                            logical_today,
                            order,
                            &now_iso,
                            event_id,
                            &settings.device_id,
                        )?;
                        next_order = Some(order + 1);
                        carried_over.push(saved);
                    }
                    RolloverAction::PendingAsk => {
                        pending_asks.push(task);
                    }
                    RolloverAction::Ignore => {}
                }
            }

            Ok(RolloverSummary {
                logical_today: logical_today_str,
                auto_rollover_enabled: true,
                carried_over,
                pending_asks,
            })
        })
    }

    /// Lists overdue manual tasks currently awaiting an `ask` rollover decision.
    pub fn list_pending_rollover_tasks(&self) -> AppResult<Vec<TaskExecution>> {
        let now_utc = self.clock.now_utc();

        self.db.read(|tx| {
            let settings = settings_repo::get(tx)?;
            if !settings.auto_rollover_enabled {
                return Ok(Vec::new());
            }

            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let logical_today_str = logical_today.format("%Y-%m-%d").to_string();
            let candidates = task_repo::list_overdue_manual_candidates(tx, &logical_today_str)?;

            let mut pending = Vec::new();
            for task in candidates {
                let events = task_event_repo::list_for_task(tx, &task.id)?;
                let dismissed = task
                    .scheduled_date
                    .as_deref()
                    .is_some_and(|date| is_dismissed_for_overdue_date(&events, date));

                if classify_automatic_rollover(&task, logical_today, &settings, dismissed)
                    == RolloverAction::PendingAsk
                {
                    pending.push(task);
                }
            }
            Ok(pending)
        })
    }

    /// Confirms carrying forward one or more pending overdue `ask` tasks to logical Today.
    pub fn confirm_task_rollover(&self, task_ids: Vec<String>) -> AppResult<Vec<TaskExecution>> {
        validate_unique_task_ids(&task_ids)?;

        let now_utc = self.clock.now_utc();
        let now_iso = format_utc_ms(now_utc);

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let logical_today_str = logical_today.format("%Y-%m-%d").to_string();

            let mut validated_tasks = Vec::with_capacity(task_ids.len());
            for id in &task_ids {
                let task = task_repo::get(tx, id, true)?;
                let overdue_date =
                    validate_prompt_resolution_candidate(&task, logical_today, &settings)?;
                let events = task_event_repo::list_for_task(tx, &task.id)?;
                if is_dismissed_for_overdue_date(&events, &overdue_date) {
                    return Err(AppError::Validation(
                        "Task rollover was dismissed for this overdue date.".into(),
                    ));
                }
                validated_tasks.push(task);
            }

            let base_order = task_repo::next_sort_order(tx, Some(&logical_today_str))?;
            let mut carried = Vec::with_capacity(validated_tasks.len());
            for (next_order, task) in (base_order..).zip(validated_tasks) {
                let event_id = self.ids.next_id().to_string();
                let saved = execute_carry_forward(
                    tx,
                    task,
                    logical_today,
                    next_order,
                    &now_iso,
                    event_id,
                    &settings.device_id,
                )?;
                carried.push(saved);
            }

            Ok(carried)
        })
    }

    /// Dismisses carrying forward one or more pending overdue `ask` tasks for their current
    /// overdue scheduled dates without moving them.
    pub fn dismiss_task_rollover(&self, task_ids: Vec<String>) -> AppResult<Vec<TaskExecution>> {
        validate_unique_task_ids(&task_ids)?;

        let now_utc = self.clock.now_utc();
        let now_iso = format_utc_ms(now_utc);

        self.db.transaction(|tx| {
            let settings = settings_repo::get(tx)?;
            let logical_today = settings.clock_config()?.logical_day(now_utc);
            let logical_today_str = logical_today.format("%Y-%m-%d").to_string();

            let mut to_process = Vec::with_capacity(task_ids.len());
            for id in &task_ids {
                let task = task_repo::get(tx, id, true)?;
                let overdue_date =
                    validate_prompt_resolution_candidate(&task, logical_today, &settings)?;
                let events = task_event_repo::list_for_task(tx, &task.id)?;
                let already_dismissed = is_dismissed_for_overdue_date(&events, &overdue_date);
                to_process.push((task, overdue_date, already_dismissed));
            }

            let mut newly_dismissed = Vec::new();
            for (task, overdue_date, already_dismissed) in to_process {
                if !already_dismissed {
                    let old_json = serde_json::to_string(&CarryOverSnapshot::from_task(&task)).ok();
                    let new_json = serde_json::to_string(&CarryDismissedPayload {
                        overdue_date,
                        dismissed_on_logical_date: logical_today_str.clone(),
                    })
                    .ok();

                    task_event_repo::insert(
                        tx,
                        &TaskEvent {
                            id: self.ids.next_id().to_string(),
                            task_execution_id: task.id.clone(),
                            event_type: TaskEventType::CarryDismissed,
                            old_value: old_json,
                            new_value: new_json,
                            occurred_at: now_iso.clone(),
                            device_id: settings.device_id.clone(),
                        },
                    )?;
                    newly_dismissed.push(task);
                }
            }

            Ok(newly_dismissed)
        })
    }
}

fn validate_unique_task_ids(task_ids: &[String]) -> AppResult<()> {
    if task_ids.is_empty() {
        return Err(AppError::Validation(
            "Task ID list cannot be empty.".into(),
        ));
    }
    let mut seen = HashSet::with_capacity(task_ids.len());
    for id in task_ids {
        if !seen.insert(id) {
            return Err(AppError::Validation(
                "Task ID list contains duplicate IDs.".into(),
            ));
        }
    }
    Ok(())
}

fn execute_carry_forward(
    tx: &Transaction<'_>,
    existing: TaskExecution,
    logical_today: NaiveDate,
    sort_order: i32,
    now_iso: &str,
    event_id: String,
    device_id: &str,
) -> AppResult<TaskExecution> {
    let old_snapshot = CarryOverSnapshot::from_task(&existing);
    let updated = apply_carry_forward(existing, logical_today, sort_order, now_iso.to_string())?;
    let saved = task_repo::update_manual(tx, &updated)?;
    let new_snapshot = CarryOverSnapshot::from_task(&saved);

    task_event_repo::insert(
        tx,
        &TaskEvent {
            id: event_id,
            task_execution_id: saved.id.clone(),
            event_type: TaskEventType::CarriedOver,
            old_value: serde_json::to_string(&old_snapshot).ok(),
            new_value: serde_json::to_string(&new_snapshot).ok(),
            occurred_at: now_iso.to_string(),
            device_id: device_id.to_string(),
        },
    )?;

    Ok(saved)
}

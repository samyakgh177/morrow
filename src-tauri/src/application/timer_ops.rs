use chrono::{DateTime, Utc};
use rusqlite::Transaction;
use serde::Serialize;

use crate::domain::clock::format_utc_ms;
use crate::domain::error::{AppError, AppResult};
use crate::domain::id::IdGenerator;
use crate::domain::task::{TaskEvent, TaskEventType};
use crate::domain::time_log::{
    ActiveTimerView, TaskTimeLog, TimeLogEntryType, TimerStartOutcome, compute_timer_stop_bounds,
    normalize_optional_note,
};
use crate::infrastructure::sqlite_repos::{plan_repo, task_event_repo, task_repo, time_log_repo};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimerStartedPayload<'a> {
    time_log_id: &'a str,
    start_at: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimerStoppedPayload<'a> {
    time_log_id: &'a str,
    start_at: &'a str,
    end_at: &'a str,
    duration_seconds: i32,
}

fn ensure_valid_device_id(device_id: &str) -> AppResult<()> {
    if device_id.trim().is_empty() {
        return Err(AppError::Validation(
            "Device ID is required for task audit events.".into(),
        ));
    }
    Ok(())
}

/// Starts a timer on `task_execution_id` inside an already-open `Transaction`.
///
/// Requires `now_utc` captured inside the same transaction and a non-empty `device_id`.
pub fn start_timer_in_tx(
    tx: &Transaction<'_>,
    ids: &dyn IdGenerator,
    task_execution_id: &str,
    note: Option<String>,
    now_utc: DateTime<Utc>,
    device_id: &str,
) -> AppResult<TimerStartOutcome> {
    ensure_valid_device_id(device_id)?;
    let now_ms = DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);
    let now_iso = format_utc_ms(now_ms);

    if time_log_repo::get_active(tx)?.is_some() {
        return Err(AppError::TimerAlreadyRunning(
            "Another focus timer is already running.".into(),
        ));
    }

    let mut task = task_repo::get(tx, task_execution_id, false)?;
    plan_repo::ensure_plan_task_session_active(tx, &task)?;
    let transition = task.apply_timer_start_transition(&now_iso)?;

    if time_log_repo::has_overlap_for_timer_start(tx, &now_iso)? {
        return Err(AppError::TimeOverlap(
            "Cannot start timer because it overlaps an existing time log.".into(),
        ));
    }

    if let Some((old_status, new_status)) = transition {
        task = task_repo::update_status_for_timer_start(tx, &task.id, task.version, &now_iso)?;
        task_event_repo::insert(
            tx,
            &TaskEvent {
                id: ids.next_id().to_string(),
                task_execution_id: task.id.clone(),
                event_type: TaskEventType::StatusChanged,
                old_value: Some(serde_json::json!(old_status.as_str()).to_string()),
                new_value: Some(serde_json::json!(new_status.as_str()).to_string()),
                occurred_at: now_iso.clone(),
                device_id: device_id.to_string(),
            },
        )?;
    }

    let time_log = TaskTimeLog {
        id: ids.next_id().to_string(),
        task_execution_id: task.id.clone(),
        entry_type: TimeLogEntryType::Timer,
        start_at: now_iso.clone(),
        end_at: None,
        duration_seconds: None,
        note: normalize_optional_note(note),
        created_at: now_iso.clone(),
        updated_at: now_iso.clone(),
        deleted_at: None,
        version: 1,
    };

    let saved_log = time_log_repo::insert(tx, &time_log)?;

    let payload = serde_json::to_string(&TimerStartedPayload {
        time_log_id: &saved_log.id,
        start_at: &saved_log.start_at,
    })
    .map_err(|_| AppError::Validation("Failed to serialize timer_started audit payload.".into()))?;

    task_event_repo::insert(
        tx,
        &TaskEvent {
            id: ids.next_id().to_string(),
            task_execution_id: task.id.clone(),
            event_type: TaskEventType::TimerStarted,
            old_value: None,
            new_value: Some(payload),
            occurred_at: now_iso.clone(),
            device_id: device_id.to_string(),
        },
    )?;

    let accumulated_closed_seconds = time_log_repo::sum_closed_seconds_for_task(tx, &task.id)?;

    Ok(TimerStartOutcome {
        active_timer: ActiveTimerView {
            time_log: saved_log,
            task_title: task.title,
            task_source: task.source,
            task_status: task.status,
            server_now_utc: now_iso,
            accumulated_closed_seconds,
        },
        task_status_changed: transition.is_some(),
    })
}

/// Stops the currently running global active timer inside an already-open `Transaction`.
pub fn stop_active_timer_in_tx(
    tx: &Transaction<'_>,
    ids: &dyn IdGenerator,
    note: Option<String>,
    now_utc: DateTime<Utc>,
    device_id: &str,
) -> AppResult<TaskTimeLog> {
    ensure_valid_device_id(device_id)?;
    let active = time_log_repo::get_active(tx)?
        .ok_or_else(|| AppError::NotFound("No active focus timer is running.".into()))?;
    stop_specific_timer_in_tx(tx, ids, &active, note, now_utc, device_id)
}

/// Stops an active timer belonging to `task_execution_id` if one is running.
pub fn stop_timer_for_task_in_tx(
    tx: &Transaction<'_>,
    ids: &dyn IdGenerator,
    task_execution_id: &str,
    now_utc: DateTime<Utc>,
    device_id: &str,
) -> AppResult<Option<TaskTimeLog>> {
    ensure_valid_device_id(device_id)?;
    let Some(active) = time_log_repo::get_active_for_task(tx, task_execution_id)? else {
        return Ok(None);
    };
    let stopped = stop_specific_timer_in_tx(tx, ids, &active, None, now_utc, device_id)?;
    Ok(Some(stopped))
}

fn stop_specific_timer_in_tx(
    tx: &Transaction<'_>,
    ids: &dyn IdGenerator,
    active: &TaskTimeLog,
    note: Option<String>,
    now_utc: DateTime<Utc>,
    device_id: &str,
) -> AppResult<TaskTimeLog> {
    let now_ms = DateTime::from_timestamp_millis(now_utc.timestamp_millis()).unwrap_or(now_utc);
    let now_iso = format_utc_ms(now_ms);
    let (end_at_iso, duration_seconds) = compute_timer_stop_bounds(&active.start_at, now_ms)?;

    if duration_seconds > 0
        && time_log_repo::has_overlap_for_closed_interval(
            tx,
            &active.start_at,
            &end_at_iso,
            Some(&active.id),
        )?
    {
        return Err(AppError::TimeOverlap(
            "Stopped timer interval overlaps an existing time log.".into(),
        ));
    }

    let final_note = match note {
        Some(raw) => normalize_optional_note(Some(raw)).or_else(|| active.note.clone()),
        None => active.note.clone(),
    };

    let stopped = time_log_repo::stop_timer(
        tx,
        &active.id,
        active.version,
        &end_at_iso,
        duration_seconds,
        final_note,
        &now_iso,
    )?;

    let payload = serde_json::to_string(&TimerStoppedPayload {
        time_log_id: &stopped.id,
        start_at: &stopped.start_at,
        end_at: &end_at_iso,
        duration_seconds,
    })
    .map_err(|_| AppError::Validation("Failed to serialize timer_stopped audit payload.".into()))?;

    task_event_repo::insert(
        tx,
        &TaskEvent {
            id: ids.next_id().to_string(),
            task_execution_id: stopped.task_execution_id.clone(),
            event_type: TaskEventType::TimerStopped,
            old_value: None,
            new_value: Some(payload),
            occurred_at: now_iso,
            device_id: device_id.to_string(),
        },
    )?;

    Ok(stopped)
}

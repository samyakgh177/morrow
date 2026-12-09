use chrono::{DateTime, Duration, NaiveDate, Utc};
use rusqlite::{Connection, params};

use crate::domain::clock::ClockConfig;
use crate::domain::error::AppResult;
use crate::domain::history::{HistoryDomain, HistoryEntry};
use crate::infrastructure::error_map::map_sqlite_error;

fn logical_date_for_utc(occurred_at: &str, clock_config: &ClockConfig) -> String {
    DateTime::parse_from_rfc3339(occurred_at)
        .map(|dt| {
            clock_config
                .logical_day(dt.with_timezone(&Utc))
                .format("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_else(|_| occurred_at.chars().take(10).collect())
}

/// Queries bounded operational history records across all supported Morrow tables.
pub fn query_bounded_history(
    conn: &Connection,
    from_date: NaiveDate,
    to_date: NaiveDate,
    clock_config: &ClockConfig,
    domain_filter: Option<HistoryDomain>,
) -> AppResult<Vec<HistoryEntry>> {
    let from_str = from_date.format("%Y-%m-%d").to_string();
    let to_str = to_date.format("%Y-%m-%d").to_string();
    // Conservative UTC bounds covering any timezone offset & logical day start.
    let utc_from = format!(
        "{}T00:00:00.000Z",
        (from_date - Duration::days(1)).format("%Y-%m-%d")
    );
    let utc_to = format!(
        "{}T23:59:59.999Z",
        (to_date + Duration::days(2)).format("%Y-%m-%d")
    );

    let mut out = Vec::new();

    if matches!(
        domain_filter,
        None | Some(HistoryDomain::Tasks) | Some(HistoryDomain::Recurrence)
    ) {
        collect_task_events(conn, &utc_from, &utc_to, clock_config, &mut out)?;
    }

    if matches!(domain_filter, None | Some(HistoryDomain::TimeLogs)) {
        collect_time_logs(conn, &utc_from, &utc_to, clock_config, &mut out)?;
    }

    if matches!(domain_filter, None | Some(HistoryDomain::Habits)) {
        collect_habit_logs(conn, &from_str, &to_str, &mut out)?;
    }

    if matches!(domain_filter, None | Some(HistoryDomain::Plans)) {
        collect_plan_sessions_and_enrollments(
            conn,
            &from_str,
            &to_str,
            &utc_from,
            &utc_to,
            clock_config,
            &mut out,
        )?;
    }

    if matches!(domain_filter, None | Some(HistoryDomain::Calendar)) {
        collect_calendar_events(
            conn,
            &from_str,
            &to_str,
            &utc_from,
            &utc_to,
            clock_config,
            &mut out,
        )?;
    }

    if matches!(domain_filter, None | Some(HistoryDomain::Journal)) {
        collect_daily_reviews(conn, &from_str, &to_str, &mut out)?;
    }

    if matches!(
        domain_filter,
        None | Some(HistoryDomain::Plans)
            | Some(HistoryDomain::Calendar)
            | Some(HistoryDomain::Habits)
            | Some(HistoryDomain::Recurrence)
            | Some(HistoryDomain::Journal)
            | Some(HistoryDomain::Organization)
    ) {
        collect_activity_events(conn, &utc_from, &utc_to, clock_config, &mut out)?;
    }

    Ok(out)
}

fn collect_task_events(
    conn: &Connection,
    utc_from: &str,
    utc_to: &str,
    clock_config: &ClockConfig,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    // Exclude timer/manual-time task_events because task_time_logs carries authoritative duration/notes.
    let mut stmt = conn
        .prepare(
            "SELECT
                ev.id,
                ev.task_execution_id,
                ev.event_type,
                ev.old_value,
                ev.new_value,
                ev.occurred_at,
                te.source,
                te.title,
                te.status,
                te.deleted_at
             FROM task_events ev
             JOIN task_executions te ON te.id = ev.task_execution_id
             WHERE ev.occurred_at >= ?1
               AND ev.occurred_at <= ?2
               AND ev.event_type NOT IN (
                   'timer_started',
                   'timer_stopped',
                   'manual_time_logged',
                   'manual_time_updated',
                   'manual_time_deleted'
               )
             ORDER BY ev.occurred_at DESC, ev.id DESC",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (
            ev_id,
            task_id,
            event_type,
            old_val,
            new_val,
            occurred_at,
            source,
            title,
            task_status,
            deleted_at,
        ) = item.map_err(map_sqlite_error)?;

        let domain = if source == "recurring" {
            HistoryDomain::Recurrence
        } else {
            HistoryDomain::Tasks
        };
        let entity_type = if source == "recurring" {
            "recurring_task".to_string()
        } else {
            "task".to_string()
        };

        let status = match event_type.as_str() {
            "status_changed" => new_val.clone().or(Some(task_status.clone())),
            "missed" => Some("missed".to_string()),
            "skipped" => Some("skipped".to_string()),
            _ => Some(task_status),
        };

        let summary = match (old_val.as_deref(), new_val.as_deref()) {
            (Some(o), Some(n)) => Some(format!("{event_type}: {o} → {n}")),
            (None, Some(n)) => Some(format!("{event_type}: {n}")),
            _ => Some(event_type.replace('_', " ")),
        };

        out.push(HistoryEntry {
            id: format!("task_event:{ev_id}"),
            domain,
            entity_type,
            entity_id: Some(task_id),
            event_type,
            title,
            summary,
            status,
            duration_seconds: None,
            logical_date: logical_date_for_utc(&occurred_at, clock_config),
            occurred_at,
            is_entity_available: deleted_at.is_none(),
        });
    }
    Ok(())
}

fn collect_time_logs(
    conn: &Connection,
    utc_from: &str,
    utc_to: &str,
    clock_config: &ClockConfig,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT
                ttl.id,
                ttl.task_execution_id,
                ttl.entry_type,
                ttl.start_at,
                ttl.end_at,
                ttl.duration_seconds,
                ttl.note,
                te.title,
                te.deleted_at
             FROM task_time_logs ttl
             JOIN task_executions te ON te.id = ttl.task_execution_id
             WHERE ttl.deleted_at IS NULL
               AND ttl.start_at >= ?1
               AND ttl.start_at <= ?2
             ORDER BY ttl.start_at DESC, ttl.id DESC",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i32>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<String>>(8)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (
            log_id,
            task_id,
            entry_type,
            start_at,
            end_at,
            duration_seconds,
            note,
            title,
            te_deleted,
        ) = item.map_err(map_sqlite_error)?;
        let occurred_at = end_at.clone().unwrap_or(start_at);
        let status = if end_at.is_some() {
            "logged"
        } else {
            "running"
        };
        out.push(HistoryEntry {
            id: format!("time_log:{log_id}"),
            domain: HistoryDomain::TimeLogs,
            entity_type: "time_log".to_string(),
            entity_id: Some(task_id),
            event_type: format!("{entry_type}_time"),
            title,
            summary: note,
            status: Some(status.to_string()),
            duration_seconds,
            logical_date: logical_date_for_utc(&occurred_at, clock_config),
            occurred_at,
            is_entity_available: te_deleted.is_none(),
        });
    }
    Ok(())
}

fn collect_habit_logs(
    conn: &Connection,
    from_str: &str,
    to_str: &str,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT
                hl.id,
                hl.habit_id,
                hl.log_date,
                hl.status,
                hl.numeric_value,
                hl.duration_seconds,
                hl.note,
                hl.created_at,
                h.name,
                h.deleted_at
             FROM habit_logs hl
             JOIN habits h ON h.id = hl.habit_id
             WHERE hl.deleted_at IS NULL
               AND hl.log_date >= ?1
               AND hl.log_date <= ?2
             ORDER BY hl.log_date DESC, hl.created_at DESC, hl.id DESC",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![from_str, to_str], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<f64>>(4)?,
                r.get::<_, Option<i32>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (
            log_id,
            habit_id,
            log_date,
            status,
            num_val,
            dur_secs,
            note,
            created_at,
            name,
            h_deleted,
        ) = item.map_err(map_sqlite_error)?;
        let summary = match (note, num_val) {
            (Some(n), _) if !n.trim().is_empty() => Some(n),
            (_, Some(v)) => Some(format!("Logged value: {v}")),
            _ => Some(format!("Habit {status}")),
        };
        out.push(HistoryEntry {
            id: format!("habit_log:{log_id}"),
            domain: HistoryDomain::Habits,
            entity_type: "habit".to_string(),
            entity_id: Some(habit_id),
            event_type: status.clone(),
            title: name,
            summary,
            status: Some(status),
            duration_seconds: dur_secs,
            logical_date: log_date,
            occurred_at: created_at,
            is_entity_available: h_deleted.is_none(),
        });
    }
    Ok(())
}

fn collect_plan_sessions_and_enrollments(
    conn: &Connection,
    from_str: &str,
    to_str: &str,
    utc_from: &str,
    utc_to: &str,
    clock_config: &ClockConfig,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    // 1. Plan-day sessions (preserving historical snapshots!)
    let mut sess_stmt = conn
        .prepare(
            "SELECT
                pds.id,
                pds.plan_id,
                pds.day_number,
                pds.status,
                pds.opened_date,
                pds.closed_at,
                pds.created_at,
                pds.session_kind,
                COALESCE(pds.snapshot_plan_title, p.title),
                COALESCE(pds.snapshot_day_title, pd.title),
                pds.snapshot_phase_title,
                p.deleted_at
             FROM plan_day_sessions pds
             JOIN plans p ON p.id = pds.plan_id
             JOIN plan_days pd ON pd.id = pds.plan_day_id
             WHERE pds.deleted_at IS NULL
               AND (
                   (pds.opened_date >= ?1 AND pds.opened_date <= ?2)
                   OR (pds.closed_at IS NOT NULL AND pds.closed_at >= ?3 AND pds.closed_at <= ?4)
               )
             ORDER BY COALESCE(pds.closed_at, pds.created_at) DESC, pds.id DESC",
        )
        .map_err(map_sqlite_error)?;

    let sess_rows = sess_stmt
        .query_map(params![from_str, to_str, utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i32>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, Option<String>>(11)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in sess_rows {
        let (
            sess_id,
            plan_id,
            day_number,
            status,
            opened_date,
            closed_at,
            created_at,
            session_kind,
            plan_title,
            day_title,
            phase_title,
            plan_deleted,
        ) = item.map_err(map_sqlite_error)?;

        let occurred_at = closed_at.clone().unwrap_or(created_at);
        let logical_date = if closed_at.is_some() {
            logical_date_for_utc(&occurred_at, clock_config)
        } else {
            opened_date
        };
        let phase_prefix = phase_title.map(|pt| format!("{pt} · ")).unwrap_or_default();

        out.push(HistoryEntry {
            id: format!("plan_session:{sess_id}"),
            domain: HistoryDomain::Plans,
            entity_type: "plan_day_session".to_string(),
            entity_id: Some(plan_id),
            event_type: if status == "closed" {
                "session_closed".to_string()
            } else {
                "session_started".to_string()
            },
            title: format!("{plan_title} — Day {day_number}: {day_title}"),
            summary: Some(format!("{phase_prefix}{session_kind} session ({status})")),
            status: Some(status),
            duration_seconds: None,
            logical_date,
            occurred_at,
            is_entity_available: plan_deleted.is_none(),
        });
    }

    // 2. Plan enrollment creation (transitions such as paused/resumed/completed/abandoned
    //    come authoritatively from `activity_events` with exact transition timestamps).
    let mut enr_stmt = conn
        .prepare(
            "SELECT
                pe.id,
                pe.plan_id,
                pe.started_at,
                p.title,
                p.deleted_at
             FROM plan_enrollments pe
             JOIN plans p ON p.id = pe.plan_id
             WHERE pe.deleted_at IS NULL
               AND pe.started_at >= ?1
               AND pe.started_at <= ?2",
        )
        .map_err(map_sqlite_error)?;

    let enr_rows = enr_stmt
        .query_map(params![utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in enr_rows {
        let (enr_id, plan_id, started_at, plan_title, p_deleted) =
            item.map_err(map_sqlite_error)?;
        out.push(HistoryEntry {
            id: format!("plan_enrollment:{enr_id}"),
            domain: HistoryDomain::Plans,
            entity_type: "plan_enrollment".to_string(),
            entity_id: Some(plan_id),
            event_type: "enrolled".to_string(),
            title: plan_title,
            summary: Some("Plan enrollment started".to_string()),
            status: Some("enrolled".to_string()),
            duration_seconds: None,
            logical_date: logical_date_for_utc(&started_at, clock_config),
            occurred_at: started_at,
            is_entity_available: p_deleted.is_none(),
        });
    }

    Ok(())
}

fn collect_calendar_events(
    conn: &Connection,
    from_str: &str,
    to_str: &str,
    utc_from: &str,
    utc_to: &str,
    clock_config: &ClockConfig,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT
                id, title, description, all_day, start_at, start_date, end_date,
                location, created_at, deleted_at
             FROM calendar_events
             WHERE deleted_at IS NULL
               AND (
                   (all_day = 1 AND start_date <= ?2 AND end_date >= ?1)
                   OR (all_day = 0 AND start_at >= ?3 AND start_at <= ?4)
               )",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![from_str, to_str, utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i32>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (
            id,
            title,
            desc,
            all_day,
            start_at,
            start_date,
            _end_date,
            location,
            created_at,
            deleted_at,
        ) = item.map_err(map_sqlite_error)?;
        let (logical_date, occurred_at) = if all_day == 1 {
            let d = start_date.unwrap_or_else(|| from_str.to_string());
            let occ = format!("{d}T00:00:00.000Z");
            (d, occ)
        } else {
            let occ = start_at.unwrap_or(created_at);
            (logical_date_for_utc(&occ, clock_config), occ)
        };

        out.push(HistoryEntry {
            id: format!("calendar_event:{id}"),
            domain: HistoryDomain::Calendar,
            entity_type: "calendar_event".to_string(),
            entity_id: Some(id),
            event_type: if all_day == 1 {
                "all_day_event".to_string()
            } else {
                "timed_event".to_string()
            },
            title,
            summary: location.or(desc),
            status: Some("scheduled".to_string()),
            duration_seconds: None,
            logical_date,
            occurred_at,
            is_entity_available: deleted_at.is_none(),
        });
    }
    Ok(())
}

fn collect_daily_reviews(
    conn: &Connection,
    from_str: &str,
    to_str: &str,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT id, review_date, went_well, updated_at, deleted_at
             FROM daily_reviews
             WHERE deleted_at IS NULL
               AND review_date >= ?1
               AND review_date <= ?2
             ORDER BY review_date DESC",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![from_str, to_str], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (id, review_date, went_well, updated_at, deleted_at) =
            item.map_err(map_sqlite_error)?;
        out.push(HistoryEntry {
            id: format!("daily_review:{id}"),
            domain: HistoryDomain::Journal,
            entity_type: "daily_review".to_string(),
            entity_id: Some(id),
            event_type: "reflection_saved".to_string(),
            title: format!("Daily Reflection ({review_date})"),
            summary: went_well,
            status: Some("saved".to_string()),
            duration_seconds: None,
            logical_date: review_date,
            occurred_at: updated_at,
            is_entity_available: deleted_at.is_none(),
        });
    }
    Ok(())
}

fn domain_for_activity_entity(entity_type: &str) -> Option<HistoryDomain> {
    match entity_type {
        "plan" | "plan_enrollment" | "plan_day_session" => Some(HistoryDomain::Plans),
        "calendar_event" => Some(HistoryDomain::Calendar),
        "habit" => Some(HistoryDomain::Habits),
        "recurring_task" => Some(HistoryDomain::Recurrence),
        "daily_review" => Some(HistoryDomain::Journal),
        "inbox_item" | "note" | "area" | "goal" | "milestone" | "project" => {
            Some(HistoryDomain::Organization)
        }
        _ => None,
    }
}

fn resolve_entity_availability(conn: &Connection, entity_type: &str, entity_id: &str) -> bool {
    let sql = match entity_type {
        "plan" => "SELECT COUNT(*) FROM plans WHERE id = ?1 AND deleted_at IS NULL",
        "plan_enrollment" => {
            "SELECT COUNT(*) FROM plan_enrollments pe
             JOIN plans p ON p.id = pe.plan_id
             WHERE pe.id = ?1 AND pe.deleted_at IS NULL AND p.deleted_at IS NULL"
        }
        "plan_day_session" => {
            "SELECT COUNT(*) FROM plan_day_sessions pds
             JOIN plans p ON p.id = pds.plan_id
             WHERE pds.id = ?1 AND pds.deleted_at IS NULL AND p.deleted_at IS NULL"
        }
        "calendar_event" => {
            "SELECT COUNT(*) FROM calendar_events WHERE id = ?1 AND deleted_at IS NULL"
        }
        "habit" => "SELECT COUNT(*) FROM habits WHERE id = ?1 AND deleted_at IS NULL",
        "recurring_task" => {
            "SELECT COUNT(*) FROM recurring_tasks WHERE id = ?1 AND deleted_at IS NULL"
        }
        "daily_review" => "SELECT COUNT(*) FROM daily_reviews WHERE id = ?1 AND deleted_at IS NULL",
        "inbox_item" => "SELECT COUNT(*) FROM inbox_items WHERE id = ?1 AND deleted_at IS NULL",
        "note" => "SELECT COUNT(*) FROM notes WHERE id = ?1 AND deleted_at IS NULL",
        "area" => "SELECT COUNT(*) FROM areas WHERE id = ?1 AND deleted_at IS NULL",
        "goal" => "SELECT COUNT(*) FROM goals WHERE id = ?1 AND deleted_at IS NULL",
        "milestone" => "SELECT COUNT(*) FROM milestones WHERE id = ?1 AND deleted_at IS NULL",
        "project" => "SELECT COUNT(*) FROM projects WHERE id = ?1 AND deleted_at IS NULL",
        _ => return false,
    };

    conn.query_row(sql, params![entity_id], |r| r.get::<_, i64>(0))
        .map(|count| count > 0)
        .unwrap_or(false)
}

fn has_active_row(conn: &Connection, table: &str, id: &str) -> bool {
    let sql = format!("SELECT COUNT(*) FROM {table} WHERE id = ?1 AND deleted_at IS NULL");
    conn.query_row(&sql, params![id], |r| r.get::<_, i64>(0))
        .map(|count| count > 0)
        .unwrap_or(false)
}

fn should_skip_duplicate_activity(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    event_type: &str,
    is_available: bool,
) -> bool {
    match (entity_type, event_type) {
        // Synthetic enrollment/session rows are emitted whenever the row itself is not soft-deleted,
        // even if the parent plan was soft-deleted.
        ("plan_enrollment", "enrolled") => has_active_row(conn, "plan_enrollments", entity_id),
        ("plan_day_session", "started" | "revisited" | "repeated" | "closed") => {
            has_active_row(conn, "plan_day_sessions", entity_id)
        }
        ("calendar_event", "created") => is_available,
        ("daily_review", "created" | "updated") => is_available,
        _ => false,
    }
}

fn collect_activity_events(
    conn: &Connection,
    utc_from: &str,
    utc_to: &str,
    clock_config: &ClockConfig,
    out: &mut Vec<HistoryEntry>,
) -> AppResult<()> {
    let mut stmt = conn
        .prepare(
            "SELECT id, entity_type, entity_id, event_type, old_value, new_value, occurred_at
             FROM activity_events
             WHERE occurred_at >= ?1
               AND occurred_at <= ?2
             ORDER BY occurred_at DESC, id DESC",
        )
        .map_err(map_sqlite_error)?;

    let rows = stmt
        .query_map(params![utc_from, utc_to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .map_err(map_sqlite_error)?;

    for item in rows {
        let (ev_id, entity_type, entity_id, event_type, old_val, new_val, occurred_at) =
            item.map_err(map_sqlite_error)?;
        let Some(domain) = domain_for_activity_entity(&entity_type) else {
            continue;
        };
        let is_entity_available = resolve_entity_availability(conn, &entity_type, &entity_id);
        if should_skip_duplicate_activity(
            conn,
            &entity_type,
            &entity_id,
            &event_type,
            is_entity_available,
        ) {
            continue;
        }

        out.push(HistoryEntry {
            id: format!("activity:{ev_id}"),
            domain,
            entity_type: entity_type.clone(),
            entity_id: Some(entity_id),
            event_type: event_type.clone(),
            title: format!(
                "{} {}",
                entity_type.replace('_', " "),
                event_type.replace('_', " ")
            ),
            summary: new_val.or(old_val),
            status: Some(event_type),
            duration_seconds: None,
            logical_date: logical_date_for_utc(&occurred_at, clock_config),
            occurred_at,
            is_entity_available,
        });
    }
    Ok(())
}

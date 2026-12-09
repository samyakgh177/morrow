use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::domain::error::AppResult;
use crate::infrastructure::error_map::map_migration_error;

const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../../migrations/0001_core_settings.sql")),
    M::up(include_str!("../../migrations/0002_organization.sql")),
    M::up(include_str!("../../migrations/0003_plans.sql")),
    M::up(include_str!("../../migrations/0004_tasks_and_recurrence.sql")),
    M::up(include_str!("../../migrations/0005_habits_calendar_inbox.sql")),
    M::up(include_str!("../../migrations/0006_reviews_audit_sync.sql")),
    M::up(include_str!("../../migrations/0007_immutable_task_events.sql")),
    M::up(include_str!("../../migrations/0008_inbox_fields_and_immutable_activity_events.sql")),
    M::up(include_str!("../../migrations/0009_task_events_manual_time_audit.sql")),
    M::up(include_str!("../../migrations/0010_recurrence_catchup_cursor.sql")),
    M::up(include_str!("../../migrations/0011_plan_execution_snapshots.sql")),
];

pub fn migrations() -> Migrations<'static> {
    Migrations::from_slice(MIGRATIONS)
}

/// Applies all pending database migrations transactionally.
pub fn run_migrations(conn: &mut Connection) -> AppResult<()> {
    migrations().to_latest(conn).map_err(map_migration_error)
}

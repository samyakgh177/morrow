use std::sync::OnceLock;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::domain::error::AppResult;
use crate::infrastructure::error_map::{map_migration_error, map_sqlite_error};

const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../../migrations/0001_core_settings.sql")),
    M::up(include_str!("../../migrations/0002_organization.sql")),
    M::up(include_str!("../../migrations/0003_plans.sql")),
    M::up(include_str!(
        "../../migrations/0004_tasks_and_recurrence.sql"
    )),
    M::up(include_str!(
        "../../migrations/0005_habits_calendar_inbox.sql"
    )),
    M::up(include_str!("../../migrations/0006_reviews_audit_sync.sql")),
    M::up(include_str!(
        "../../migrations/0007_immutable_task_events.sql"
    )),
    M::up(include_str!(
        "../../migrations/0008_inbox_fields_and_immutable_activity_events.sql"
    )),
    M::up(include_str!(
        "../../migrations/0009_task_events_manual_time_audit.sql"
    )),
    M::up(include_str!(
        "../../migrations/0010_recurrence_catchup_cursor.sql"
    )),
    M::up(include_str!(
        "../../migrations/0011_plan_execution_snapshots.sql"
    )),
    M::up(include_str!("../../migrations/0012_journal_note_links.sql")),
];

pub const LATEST_SCHEMA_VERSION: i32 = MIGRATIONS.len() as i32;

pub fn migrations() -> Migrations<'static> {
    Migrations::from_slice(MIGRATIONS)
}

/// Returns the current SQLite `PRAGMA user_version`.
pub fn current_schema_version(conn: &Connection) -> AppResult<i32> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(map_sqlite_error)
}

/// Derives the complete, authoritative set of user tables expected at `schema_version`
/// directly from `MIGRATIONS[..schema_version]` (cached once per version).
pub fn expected_tables_for_schema_version(schema_version: i32) -> AppResult<Vec<String>> {
    static CACHE: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    let table_sets = CACHE.get_or_init(|| {
        let mut by_version = Vec::with_capacity(MIGRATIONS.len() + 1);
        by_version.push(Vec::new()); // version 0
        for ver in 1..=MIGRATIONS.len() {
            let mut mem = Connection::open_in_memory().expect("open in-memory sqlite");
            Migrations::from_slice(&MIGRATIONS[..ver])
                .to_latest(&mut mem)
                .expect("apply migrations in memory");
            let mut stmt = mem
                .prepare(
                    "SELECT name FROM sqlite_master
                     WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
                     ORDER BY name",
                )
                .expect("prepare table query");
            let names: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .expect("query tables")
                .map(|r| r.expect("table name"))
                .collect();
            by_version.push(names);
        }
        by_version
    });

    let idx = usize::try_from(schema_version).unwrap_or(0);
    Ok(table_sets.get(idx).cloned().unwrap_or_default())
}

/// Applies all pending database migrations transactionally.
pub fn run_migrations(conn: &mut Connection) -> AppResult<()> {
    migrations().to_latest(conn).map_err(map_migration_error)
}

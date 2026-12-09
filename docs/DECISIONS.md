# Architectural & Product Decisions — Morrow

This log separates **Confirmed Decisions** from **Remaining Open Items / Future Milestone Details**. Superseded technical decisions keep a concise record of their historical reasoning.

---

## 1. Confirmed Decisions

| ID | Category | Decision |
|---|---|---|
| **D-001** | Product Identity | The canonical product name is **Morrow** (all `DAYFLOW` references replaced). |
| **D-002** | Baseline | Morrow is a fresh application; there is no pre-existing plan editor or import wizard to preserve. |
| **D-003** | Repository Layout | Keep the current flat single-app Tauri 2 root layout (`src/` and `src-tauri/`). Do not restructure into a monorepo for the MVP. |
| **D-004** | Platform & Scope | macOS desktop first, local-first, offline-first, single-device MVP. No Next.js, PostgreSQL, cloud sync, user accounts, or AI features in the initial release. |
| **D-005** | Core Stack | Tauri 2 + React + TypeScript + Vite + pnpm + Rust backend + local SQLite. |
| **D-006** | Architecture | Layered modular monolith: React Presentation → Generated TS Bindings → Thin Tauri Commands → Application Services → Pure Domain Layer & Concrete SQLite Repositories. |
| **D-007** | Persistence & Concurrency *(Superseded by D-025)* | *Original Gate 0 plan:* SQLite WAL mode with a serialized writer and a separate `r2d2_sqlite` read-only connection pool. Replaced in Milestone 1 simplification (`D-025`) to eliminate premature connection-pool complexity for a single local desktop user. |
| **D-008** | Transaction Abstraction *(Superseded by D-026)* | *Original Gate 0 plan:* `UnitOfWork` / `ReadRepos` / `WriteRepos` trait abstraction plus `CommitPreparer` / `on_commit` hooks. Replaced in Milestone 1 simplification (`D-026`) because two-phase commit and per-table repository traits introduced unnecessary complexity for a single-SQLite desktop app. |
| **D-009** | IPC Bindings | Approved and verified pinned **`tauri-specta = "=2.0.0-rc.30"`** (`specta = "=2.0.0-rc.29"`, `specta-typescript = "=0.0.16"`) generating `src/lib/bindings.ts`. |
| **D-010** | Business Logic Ownership | All authoritative domain rules (rollover, recurrence, streaks, goal progress, timer elapsed time, plan progression) live in Rust, not in React. |
| **D-011** | Time & Determinism | Instants stored as UTC ISO-8601 (`ms`), calendar dates as local `YYYY-MM-DD`, times as local `HH:MM`. Default logical-day boundary is `04:00` local time (configurable). *(See `D-027` for stateless `Clock`.)* |
| **D-012** | All-Day Calendar Semantics | All-day `calendar_events` use **inclusive** local calendar dates (`[start_date, end_date]` where single-day events have `start_date == end_date`), never converted to UTC timestamps. Timed events use half-open UTC intervals `[start_at, end_at)`. |
| **D-013** | Versioning Strategy | Use explicit Rust repository increments (`version = version + 1` in `UPDATE` SQL), **not** SQLite `AFTER UPDATE` triggers. |
| **D-014** | Domain Separation | One-time tasks, recurring tasks, habits, calendar events, notes, goals, milestones, projects, areas, and learning plans remain distinct entities. |
| **D-015** | Rollover Isolation | Ordinary task rollover (`carry_forward`, `ask`, `never`) never affects recurring occurrences or habit logs. |
| **D-016** | Recurrence Rules & Missed States | Idempotent generation keys on `(recurring_task_id, original_date)` **across all rows including soft-deleted ones** so deleted occurrences are never silently regenerated. Unfinished recurring occurrences transition to `missed` at the `04:00` (configured day-start) logical-day boundary. Missed occurrences may later be completed (`done`) or marked `skipped`, with every transition preserved in `task_events`. **End series** transitions the series to `ended`, stops new generation, and preserves all existing occurrences (past and future). **Delete series** soft-deletes the series, preserves all past occurrences (`original_date < logical_today`), and atomically soft-deletes only future (`original_date >= logical_today`) `todo` occurrences with zero `task_time_logs` rows (including soft-deleted logs), preserving all worked or non-`todo` occurrences and audit history. |
| **D-017** | Timer & Overlap Protection | One active focus timer globally (enforced via partial unique index); state survives restarts. Manual time entries use `[start_at, end_at)` half-open intervals and are protected against overlaps via `BEGIN IMMEDIATE` serialized transaction checks. |
| **D-018** | Habits | Supports `boolean`, `numeric`, and `duration` tracking with `min_threshold`, `rest_days_json`, explicit `completed`/`skipped`/`rest` logs, and optional `project` links. Blanket `UNIQUE(habit_id, log_date)` is intentionally omitted to allow multiple `numeric`/`duration` entries per day (while enforcing single `boolean` completion and single `skipped`/`rest` marker per day). |
| **D-019** | Goals | Goal progress supports `milestones` (`done / eligible`, excluding cancelled and soft-deleted; 0% if empty), `project_based` (`completed / eligible` linked projects, excluding archived and soft-deleted while including `planned`, `active`, `on_hold`, and `completed`; 0% if empty), `numeric` (`current_value / target_value * 100`, capped at 100%), and `manual` (`0..=100`). Goal status is always explicitly user-controlled. |
| **D-020** | Notes | Include a lightweight `notes` entity in the MVP with a **dedicated Notes view**, **contextual access** from relevant modules (Inbox, Areas, Projects, Goals), and **Markdown** content. |
| **D-021** | Learning Plans & Phases | Plans advance only via explicit session closure/advancement. Plan phases are stored as `phase_title` and `phase_order` on `plan_days`. Unfinished learning-plan tasks remain in the active **Plan Session** panel and do **not** automatically appear in **Today**. Cross-plan mismatches in `plan_day_sessions` are prevented at the DB level via composite `(id, plan_id)` foreign keys. |
| **D-022** | Navigation & Screen Behaviour | **Upcoming** shows forward-looking scheduled tasks, recurring occurrences, and events beyond Today. **Today `grouped_by_plan`** groups active plan tasks by plan/session while keeping manual tasks, recurring tasks, habits, and events visually distinct. **History** is the full cross-entity operational audit log; **Journal** is the focused reflection view (`daily_reviews` + linked Markdown notes). |
| **D-023** | History, Deletion & Backups | Prefer soft deletion (`deleted_at`) and archival (`RESTRICT`/`SET NULL` FKs) over destructive cascading deletes. Backups use SQLite's online backup API (`rusqlite::backup::Backup`). |
| **D-024** | Pre-Implementation Gate | Completed and approved prior to Milestone 1. |
| **D-025** | Single WAL SQLite Connection *(Supersedes D-007)* | Rust owns SQLite via a single WAL-configured `Mutex<Connection>` in `infrastructure::db::Database` (removed `r2d2` / `r2d2_sqlite`). `Database::read` runs inside `PRAGMA query_only = ON` + `DEFERRED` transaction for consistent snapshots; `Database::transaction` uses `BEGIN IMMEDIATE`; mutex poisoning is surfaced explicitly as `AppError::DbError`. |
| **D-026** | Concrete Database & Repository Modules *(Supersedes D-008)* | Replaced `UnitOfWork`, `ReadRepos`, `WriteRepos`, `CommitPreparer`, `on_commit`, and one-implementation repository traits with concrete `Database::read` / `Database::transaction` operations in `application/` delegating parameterized SQL to `infrastructure/sqlite_repos/` modules. Domain code remains independent of SQLite and Tauri. |
| **D-027** | Stateless Clock & Incremental Error Codes | `Clock` is stateless (`now_utc()` only; `SystemClock` and `FakeClock`). `ClockConfig` (`timezone`, `day_start_time`) is read from SQLite inside the active transaction/snapshot and passed explicitly to pure domain functions (`ClockConfig::logical_day`). Unused speculative `ErrorCode` variants are deferred until their corresponding milestones. |
| **D-028** | Rollover Rules & Global Settings Semantics | Rollover applies only to active overdue `manual` tasks (`todo`/`in_progress`, `scheduled_date < logical_today`). When `auto_rollover_enabled` is `false`, `carry_forward` tasks do not move automatically, while `ask` tasks (and `carry_forward` tasks when `ask_before_carry_forward = true`) continue to surface as `pending_asks`, `never` tasks remain untouched, and explicit user confirmation (`confirm_task_rollover`) still carries eligible tasks forward. Tasks with `rollover_policy = 'ask'` always prompt; `ask_before_carry_forward = true` additionally converts `carry_forward` tasks into pending prompts. Carrying a task forward preserves `original_date`, clears `planned_start`/`planned_end`, appends `sort_order` to logical Today, and records `carried_over`. `carry_dismissed` is stored in `task_events` scoped to `(task_id, overdue_scheduled_date)` and suppresses re-prompts for that overdue date unless manually rescheduled. |

---

## 2. Remaining Open Items (Non-Blocking for Milestone 1)

The following downstream details remain scheduled for confirmation prior to their respective milestones:

### Q-001: CSV / JSON Plan Import Schema (Needed by Milestone 8 / Milestone 9)
- Exact CSV column header specification, multi-resource delimiter/encoding rules, and JSON import schema versioning for structured learning-plan import/export.

### Q-003: Automatic Backup Trigger Cadence (Needed by Milestone 9)
- Confirm default automatic backup interval (e.g., once per logical day on app launch or every N hours) alongside pre-migration, pre-import, and pre-restore triggers.

# Morrow — Milestone 3 (Focus Timer) Phase 3A Revised Proposal

> **Status:** Planning & Architecture Proposal (Revision 4 — Addressing Codex Review 4)  
> **Scope:** Planning only. No source files, migrations, or generated bindings are modified in this phase.

---

## 1. Existing Implementation Inventory

### 1.1 Database Schema (`0004_tasks_and_recurrence.sql`, `0007_immutable_task_events.sql`, `migrations.rs`)

- **Migration Runner (`src-tauri/src/infrastructure/migrations.rs`):**
  - Migrations are statically registered in `const MIGRATIONS: &[M<'static>]` using `M::up(include_str!(...))` (currently `0001` through `0008`). Creating a `.sql` file alone does **not** run it; Gate 3A must register `0009` in `MIGRATIONS`.
- **`task_executions`** (`0004_tasks_and_recurrence.sql`):
  - `source TEXT NOT NULL CHECK (source IN ('manual', 'plan', 'recurring'))`
  - `status TEXT NOT NULL CHECK (status IN ('todo', 'in_progress', 'done', 'cancelled', 'missed', 'skipped'))`
  - `CHECK (source = 'recurring' OR status NOT IN ('missed', 'skipped'))`
  - `deleted_at TEXT` (soft deletion), `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`
- **`task_time_logs`** (`0004_tasks_and_recurrence.sql`):
  - Columns: `id TEXT PRIMARY KEY`, `task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT`, `entry_type TEXT NOT NULL CHECK (entry_type IN ('timer', 'manual'))`, `start_at TEXT NOT NULL`, `end_at TEXT`, `duration_seconds INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0)`, `note TEXT`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`, `deleted_at TEXT`, `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`.
  - Constraints:
    - `CHECK (end_at IS NULL OR end_at >= start_at)`
    - `CHECK (entry_type = 'timer' OR (end_at IS NOT NULL AND end_at > start_at AND duration_seconds > 0))`
  - Indexes:
    - `ux_task_time_logs_single_active_timer ON task_time_logs((1)) WHERE end_at IS NULL AND deleted_at IS NULL` (enforces at most one global active timer at the SQLite layer).
    - `idx_task_time_logs_task ON task_time_logs(task_execution_id, start_at)`
    - `idx_task_time_logs_range ON task_time_logs(start_at, end_at)`
- **`task_events`** (`0004_tasks_and_recurrence.sql` & `0007_immutable_task_events.sql`):
  - Columns: `id`, `task_execution_id` (`REFERENCES task_executions(id) ON DELETE RESTRICT`), `event_type`, `old_value`, `new_value`, `occurred_at`, `device_id TEXT NOT NULL`.
  - Current `event_type` `CHECK` includes `'timer_started'`, `'timer_stopped'`, `'manual_time_logged'`, `'status_changed'`, `'deleted'`, etc., but does **not** yet include `'manual_time_updated'` or `'manual_time_deleted'`.
  - Index: `idx_task_events_task_time ON task_events(task_execution_id, occurred_at)`.
  - Query ordering (`task_event_repo::list_for_task`): `ORDER BY occurred_at ASC, rowid ASC`.
  - Immutability triggers (`0007`): `trg_task_events_no_update` and `trg_task_events_no_delete` (`RAISE(ABORT, ...)`).
- **Existing Integration Test (`src-tauri/tests/database_integrity.rs`):**
  - `time_logs_enforce_single_running_timer_and_transactional_overlap_protection` already verifies the partial unique index and `BEGIN IMMEDIATE` overlap protection at the SQLite level.

### 1.2 Domain, Infrastructure & IPC Baseline

- **Domain (`src-tauri/src/domain/`):**
  - `task.rs`: `TaskEventType` already defines `TimerStarted`, `TimerStopped`, `ManualTimeLogged`. Currently `TaskExecution::apply_status_transition` and `apply_update` call `ensure_mutable_manual()`, which rejects `Plan` and `Recurring` sources.
  - `clock.rs`: Stateless `Clock` trait (`now_utc()`, `now_utc_iso()`), `format_utc_ms(DateTime<Utc>) -> String` (`SecondsFormat::Millis`, `true` -> `YYYY-MM-DDTHH:MM:SS.sssZ`), and deterministic `FakeClock` for tests.
  - `error.rs`: `ErrorCode` currently defines `NotFound`, `Validation`, `InvalidTransition`, `BackupInvalid`, `DbError`, `MigrationFailed`, `IoError`. `TimeOverlap` and `TimerAlreadyRunning` are documented in `docs/TECHNICAL_SPEC.md` and will be added in Gate 3A.
- **Infrastructure (`src-tauri/src/infrastructure/`):**
  - `db.rs`: Single WAL-configured SQLite connection behind `Mutex<Connection>`. `Database::read` opens `DEFERRED` + `PRAGMA query_only = ON`; `Database::transaction` opens `BEGIN IMMEDIATE`. Nested database locking is disallowed.
  - `sqlite_repos/`: Concrete repository modules (`task_repo`, `task_event_repo`, `settings_repo`, etc.) using parameterized SQL and explicit `version = version + 1` optimistic locking. `settings_repo::get(conn)` provides the singleton `app_settings.device_id`.
- **Application (`src-tauri/src/application/`):**
  - `task_service.rs`: `set_task_status` and `delete_task` execute inside `self.db.transaction(...)` and call `settings_repo`, `task_repo`, and `task_event_repo`, returning domain/application results without any Tauri dependency.
- **Commands & Events (`src-tauri/src/commands/`):**
  - `tasks.rs` & `events.rs`: Tauri command handlers invoke application services inside `spawn_blocking`, wait for `Ok(...)`, and **only then** emit `DataChanged` (`DataDomain::Timer`, `DataDomain::Tasks`, etc.) via `AppHandle`.
  - `bindings.ts`: Generated via `tauri-specta` (`specta`). No timer commands or time-log UI exist yet.

---

## 2. Approved Product & Architecture Requirements

All 12 M3 product decisions are confirmed and treated as authoritative:

1. Only **one active timer** may exist globally (`ux_task_time_logs_single_active_timer`).
2. `start_timer` **rejects** with `TIMER_ALREADY_RUNNING` if another timer is already running.
3. `switch_timer(task_id)` explicitly stops the previous active timer and starts the new one **atomically** in one transaction.
4. UI confirmation before switching belongs to **Gate 3B**.
5. Every timer and manual time entry belongs to a `task_execution` (`task_execution_id NOT NULL`).
6. **No standalone timers** in M3.
7. If `now_utc < start_at` when stopping a timer, clamp `end_at = start_at` and `duration_seconds = 0`.
8. Manual entries must have both `start_at <= now_utc` and `end_at <= now_utc` (no future manual entries).
9. Timers and manual entries support active, non-terminal **`manual`**, **`recurring`**, and **`plan`** task executions (`deleted_at IS NULL`, `status IN ('todo', 'in_progress')`).
10. **Current session duration** and **accumulated task duration** are separate values (do not conflate active session elapsed time with persisted closed-log totals).
11. **Sleep time** counts as elapsed wall-clock time (`now_utc - start_at`).
12. **Display elapsed time** is clamped to `0` if current system UTC time is earlier than the persisted `start_at`.

---

## 3. Proposed Timer & Manual Time-Log Behavior

### 3.1 Active Timer Operations

- **`start_timer(task_execution_id, note?) -> TimerStartOutcome`:**
  - Rejects if any active timer already exists (`ErrorCode::TimerAlreadyRunning`).
  - Validates target `task_execution` exists, `deleted_at IS NULL`, `source IN ('manual', 'recurring', 'plan')`, and `status IN ('todo', 'in_progress')`. Terminal/ineligible statuses (`done`, `cancelled`, `missed`, `skipped`) return `ErrorCode::InvalidTransition` / `ErrorCode::Validation`.
  - Checks that `now_utc` does not fall inside any existing non-deleted **non-empty** closed time log (`end_at > start_at AND end_at > now_utc`) (`ErrorCode::TimeOverlap`).
  - Inserts a `task_time_logs` row with `entry_type = 'timer'`, `start_at = format_utc_ms(now_utc)`, `end_at = NULL`, `duration_seconds = NULL`.
  - If task `status == 'todo'`, transitions it to `'in_progress'` and records `status_changed` in `task_events` (with non-empty `device_id`).
  - Records `timer_started` in `task_events` (with non-empty `device_id`).
  - Returns `TimerStartOutcome { active_timer, task_status_changed }`.

- **`stop_active_timer(note?) -> TaskTimeLog`:**
  - Loads the single active timer (`end_at IS NULL AND deleted_at IS NULL`); returns `ErrorCode::NotFound` if none is running.
  - Computes `end_at = max(now_utc, start_at)` and `duration_seconds = (end_at - start_at).num_seconds().max(0)`.
  - If `end_at > start_at`, checks `[start_at, end_at)` overlap excluding self against non-empty logs. (If `duration_seconds == 0`, the interval is empty and skips overlap rejection.)
  - Updates `task_time_logs` (`end_at = format_utc_ms(end_at)`, `duration_seconds`, optional `note`, `updated_at`, `version = version + 1`).
  - Records `timer_stopped` in `task_events`.
  - Does **not** automatically mark the task `done`.

- **Pause & Resume:**
  - **No separate `paused` timer state** in M3 (`task_time_logs` models closed sessions with `end_at IS NOT NULL` or one active session with `end_at IS NULL`).
  - "Pausing" a focus session is `stop_active_timer`; "Resuming" work on the same task is `start_timer(task_execution_id)`, creating a new `task_time_logs` session while preserving each session in history and summing them in accumulated task duration.

- **`switch_timer(target_task_execution_id, note_for_stopped?) -> SwitchTimerOutcome`:**
  - Runs in **one `BEGIN IMMEDIATE` transaction**:
    1. If an active timer exists on `target_task_execution_id`, reject with `ErrorCode::Validation` ("Timer is already running on this task") so switching is never a silent no-op.
    2. If an active timer exists on another task, stop it using `stop_timer_for_task_in_tx` / `stop_active_timer_in_tx` (recording `timer_stopped`). If `now_utc < old.start_at`, the stopped log is recorded with `end_at = old.start_at`, `duration_seconds = 0`.
    3. Validate `target_task_execution_id`, check `[now_utc, +inf)` overlap against non-empty closed logs (`end_at > start_at AND end_at > now_utc`), insert new active timer, transition `todo -> in_progress` if applicable, and insert `timer_started` (+ `status_changed` if applicable).
  - Returns `SwitchTimerOutcome { stopped_log, active_timer, task_status_changed }`.

- **Active Timer Recovery (`get_active_timer() -> Option<ActiveTimerView>`):**
  - Read-only query (`Database::read`) returning the active `task_time_logs` row joined with task summary (`title`, `source`, `status`), `server_now_utc`, and `accumulated_closed_seconds` for that task.
  - Survives app restarts because `start_at` is persisted in SQLite.

### 3.2 Manual Time-Entry Operations

- **`create_manual_time_log(input) -> TaskTimeLog`:**
  - Validates `task_execution_id` exists, `deleted_at IS NULL`, `source IN ('manual', 'recurring', 'plan')`, and `status IN ('todo', 'in_progress')`.
  - Parses and normalizes external `start_at` and `end_at` into UTC millisecond instants and canonical `format_utc_ms` strings (Section 7.1).
  - Validates `end_at > start_at`, `start_at <= now_utc`, `end_at <= now_utc`, and `duration_seconds = (end_at - start_at).num_seconds() >= 1` (rejecting any sub-second interval `< 1,000 ms` with `ErrorCode::Validation` before overlap checks or SQLite writes).
  - Checks global half-open `[start_at, end_at)` overlap against all non-deleted non-empty logs (closed logs with `end_at > start_at` and any active timer `[active.start_at, +inf)`).
  - Inserts `entry_type = 'manual'` row and records `manual_time_logged` in `task_events` using the transaction's captured `now_utc`.
  - Does **not** alter task status (`todo` remains `todo` when logging past manual time).

- **`update_manual_time_log(id, expected_version, patch) -> TaskTimeLog`:**
  - Loads non-deleted log; rejects if `entry_type != 'manual'` (`ErrorCode::Validation`: timer sessions are not editable as manual entries) or version mismatch.
  - Parses and normalizes updated `start_at` / `end_at` to UTC millisecond instants, validates `start_at < end_at`, `start_at <= now_utc`, `end_at <= now_utc`, and `duration_seconds >= 1` (rejecting sub-second intervals before overlap checks or persistence).
  - Checks overlap against all **other** non-deleted non-empty logs (`id != target.id`).
  - Updates row (`version = version + 1`) and records `manual_time_updated` in `task_events` using the transaction's captured `now_utc`.

- **`delete_manual_time_log(id, expected_version) -> ()`:**
  - Loads non-deleted log; rejects if `entry_type != 'manual'` or version mismatch.
  - Soft-deletes (`deleted_at = now_utc`, `updated_at = now_utc`, `version = version + 1`) and records `manual_time_deleted` in `task_events`.

- **Querying Task Time (`list_task_time_logs`, `get_task_time_summary`):**
  - Returns non-deleted logs for a `task_execution_id` ordered by `start_at DESC`, plus `accumulated_closed_seconds` (sum of `duration_seconds` where `end_at IS NOT NULL AND deleted_at IS NULL`) and optional `active_timer` reference.

### 3.3 `DataChanged` Event Emission (Commands Only)

Following Morrow's strict layer boundaries (`src-tauri/src/commands/tasks.rs`):
- **Application services (`TimerService`, `TaskService`, `timer_ops`)** never import Tauri event APIs and never emit `DataChanged`. They execute transactions and return typed outcomes.
- **Tauri command handlers (`commands/timer.rs`, `commands/tasks.rs`)** wait for the `spawn_blocking` service call to return `Ok(...)` and emit `DataChanged` **only on success** (never on error/rollback):

| Command | Service Call | Emitted `DataDomain`s (on `Ok` only) |
| :--- | :--- | :--- |
| `start_timer` | `TimerService::start_timer` | `[DataDomain::Timer]` if `task_status_changed == false`; `[DataDomain::Timer, DataDomain::Tasks]` if `task_status_changed == true` |
| `stop_active_timer` | `TimerService::stop_active_timer` | `[DataDomain::Timer]` |
| `switch_timer` | `TimerService::switch_timer` | `[DataDomain::Timer]` if `task_status_changed == false`; `[DataDomain::Timer, DataDomain::Tasks]` if `task_status_changed == true` |
| `create_manual_time_log` | `TimerService::create_manual_time_log` | `[DataDomain::Timer]` |
| `update_manual_time_log` | `TimerService::update_manual_time_log` | `[DataDomain::Timer]` |
| `delete_manual_time_log` | `TimerService::delete_manual_time_log` | `[DataDomain::Timer]` |
| `get_active_timer`, `list_task_time_logs`, `get_task_time_summary` | Read-only queries | None |
| `set_task_status` (`tasks.rs`) | `TaskService::set_task_status` | `[DataDomain::Tasks]` (plus `DataDomain::Timer` when an active timer on that task was stopped) |
| `delete_task` (`tasks.rs`) | `TaskService::delete_task` | `[DataDomain::Tasks]` (plus `DataDomain::Timer` when an active timer on that task was stopped) |

---

## 4. Transaction Boundaries & In-Transaction Timestamp Capture

`Database::transaction` acquires the single `Mutex<Connection>` and begins `BEGIN IMMEDIATE`. Acquiring the mutex again inside a transaction closure is forbidden.

### 4.1 Capture Operation Time Inside the Transaction (Mandatory)

To prevent race conditions when concurrent requests wait on `Mutex<Connection>`, **no timer or task-lifecycle operation may capture its business timestamp before acquiring the database lock**:

1. Enter `self.db.transaction(|tx| ...)` first (acquiring `Mutex<Connection>` and `BEGIN IMMEDIATE`).
2. Inside the transaction closure, call `self.clock.now_utc()` **exactly once** for the entire operation.
3. Derive `now_iso = format_utc_ms(now_utc)` from that single captured instant.
4. Pass `now_utc` / `now_iso` into the in-transaction helpers (`timer_ops::*`, `task_repo::*`, `task_event_repo::insert`) so every write and audit event in that transaction uses the exact same instant (including both stopping the old timer and starting the new timer in `switch_timer`, and both task update and timer auto-stop in `set_task_status` / `delete_task`).

*(Note: `TaskService::set_task_status` and `TaskService::delete_task` will be updated in Gate 3A to capture `self.clock.now_utc()` inside `self.db.transaction(|tx| ...)` rather than before it.)*

### 4.2 Single-Transaction Operations Table

| Operation | Owning Service | Single-Transaction Steps (all using `now_utc` captured inside `tx`) |
| :--- | :--- | :--- |
| `start_timer` | `TimerService` | Capture `now_utc` -> load `device_id` (`settings_repo::get`) -> ensure no active timer -> validate target task -> check `[now_utc, +inf)` overlap -> insert timer log -> transition `todo -> in_progress` if needed (+ `status_changed`) -> insert `timer_started` |
| `stop_active_timer` | `TimerService` | Capture `now_utc` -> load `device_id` -> load active timer -> clamp `end_at`/`duration_seconds` -> if `duration > 0`, check `[start_at, end_at)` overlap (excluding self) -> update timer log -> insert `timer_stopped` |
| `switch_timer` | `TimerService` | Capture `now_utc` -> load `device_id` -> load optional active timer -> reject if same task -> stop old timer at `now_utc` (+ `timer_stopped`) -> validate target task -> check `[now_utc, +inf)` overlap -> insert new timer at `now_utc` -> transition `todo -> in_progress` if needed (+ `status_changed`) -> insert `timer_started` |
| `create_manual_time_log` | `TimerService` | Capture `now_utc` -> load `device_id` -> validate target task -> parse/normalize, validate `start_at < end_at <= now_utc` and `duration_seconds >= 1` -> check `[start_at, end_at)` overlap -> insert manual log -> insert `manual_time_logged` |
| `update_manual_time_log` | `TimerService` | Capture `now_utc` -> load `device_id` -> load manual log & check version -> parse/normalize, validate `start_at < end_at <= now_utc` and `duration_seconds >= 1` -> check `[start_at, end_at)` overlap (`id != self.id`) -> update log (`version + 1`) -> insert `manual_time_updated` |
| `delete_manual_time_log` | `TimerService` | Capture `now_utc` -> load `device_id` -> load manual log & check version -> soft-delete log (`version + 1`) -> insert `manual_time_deleted` |
| `set_task_status` (`done`/`cancelled`) | `TaskService` | Capture `now_utc` -> load `device_id` -> validate manual task & transition -> **if active timer belongs to `task_id`, call in-tx `stop_timer_for_task_in_tx` with `now_utc`** -> update task status -> insert `status_changed` (and `timer_stopped` if stopped) |
| `delete_task` | `TaskService` | Capture `now_utc` -> load `device_id` -> load manual task -> **if active timer belongs to `task_id`, call in-tx `stop_timer_for_task_in_tx` with `now_utc`** -> soft-delete task -> insert `deleted` (and `timer_stopped` if stopped) |

If **any** step returns `Err(...)`, `Database::transaction` rolls back the entire `BEGIN IMMEDIATE` transaction atomically.

---

## 5. Shared In-Transaction Helper Design

To avoid both nested locking and duplicated timer/audit logic between `TimerService` and `TaskService`, concrete, stateless in-transaction helper functions live in a dedicated Application module:

- **Location:** `src-tauri/src/application/timer_ops.rs` (Application layer; zero Tauri dependency, no `Database` handle, no `Mutex` acquisition).
- **Signature & Required `device_id`:**
  - `task_events.device_id` is `TEXT NOT NULL`. Helper functions **require** `device_id: &str` (never `Option<&str>`), validated non-empty and sourced from `settings_repo::get(tx)?.device_id` inside the owning transaction.
  - Helpers also accept `tx: &Transaction<'_>`, `now_utc: DateTime<Utc>`, `ids: &dyn IdGenerator`, and pure inputs, delegating SQL strictly to `infrastructure::sqlite_repos::{time_log_repo, task_repo, task_event_repo}` and pure rules to `domain::time_log` and `domain::task`.
- **Core In-Tx Functions:**
  1. `start_timer_in_tx(tx, ids, task_execution_id, note, now_utc, device_id: &str) -> AppResult<TimerStartOutcome>`
  2. `stop_active_timer_in_tx(tx, ids, note, now_utc, device_id: &str) -> AppResult<TaskTimeLog>`
  3. `stop_timer_for_task_in_tx(tx, ids, task_execution_id, now_utc, device_id: &str) -> AppResult<Option<TaskTimeLog>>`
     - Called by `TaskService::set_task_status` (when transitioning to `done` or `cancelled`) and `TaskService::delete_task` inside their existing `self.db.transaction(|tx| ...)` block.
     - Queries `time_log_repo::get_active_for_task_tx(tx, task_execution_id)`. If `None`, returns `Ok(None)`. If `Some(active)`, computes clamped `end_at` & `duration_seconds`, updates `task_time_logs`, inserts `TaskEventType::TimerStopped` with `device_id`, and returns `Ok(Some(stopped_log))`.

---

## 6. Task Execution Type & Lifecycle Integration

`TaskExecution::apply_status_transition` and `TaskService` currently enforce `TaskSource::Manual` for M2 task CRUD, rescheduling, reordering, and rollover. We **preserve** all M2 manual-only restrictions while cleanly supporting `manual`, `recurring`, and `plan` executions for timers and time logs:

| Task `source` | Can Start Timer / Log Manual Time? | Eligible Statuses | Status Change on `start_timer` | Auto-Stop Timer on Complete/Cancel/Delete |
| :--- | :--- | :--- | :--- | :--- |
| **`manual`** | Yes | `todo`, `in_progress` | `todo -> in_progress` | `TaskService::set_task_status` (`done`/`cancelled`) & `TaskService::delete_task` call `stop_timer_for_task_in_tx` |
| **`recurring`** | Yes | `todo`, `in_progress` | `todo -> in_progress` | `TaskService` does not mutate recurring tasks in M3; when M4 recurrence lifecycle service is added, its `complete`/`cancel`/`skip`/`miss`/`delete` transactions will call `stop_timer_for_task_in_tx` |
| **`plan`** | Yes | `todo`, `in_progress` | `todo -> in_progress` | When M8 learning-plan execution service is added, its `complete`/`cancel`/`delete` transactions will call `stop_timer_for_task_in_tx` |

### Domain & Repository Adjustments (Minimal & Non-Breaking)

1. **Domain (`domain/task.rs`):**
   - Keep `ensure_mutable_manual()` and `apply_status_transition()` unchanged for manual task CRUD/status commands.
   - Add `TaskExecution::ensure_timer_eligible(&self) -> AppResult<()>`: requires `self.deleted_at.is_none()`, allows `Manual | Recurring | Plan`, and requires `matches!(self.status, TaskStatus::Todo | TaskStatus::InProgress)`.
   - Add `TaskExecution::apply_timer_start_transition(&mut self, now_utc: &str) -> AppResult<Option<(TaskStatus, TaskStatus)>>`: calls `ensure_timer_eligible()`; if `Todo`, transitions to `InProgress`, updates `updated_at`, and returns `Ok(Some((Todo, InProgress)))`; if `InProgress`, returns `Ok(None)`.
2. **Repository (`infrastructure/sqlite_repos/task_repo.rs`):**
   - Keep `update_manual`, `soft_delete_manual`, etc. scoped to `source = 'manual'`.
   - Add `task_repo::update_status_for_timer_start(tx, task_id, expected_version, new_status, updated_at)` scoped to `id`, `deleted_at IS NULL`, `version`, and `status = 'todo'`.

---

## 7. Canonical Timestamps & Overlap Validation Strategy

### 7.1 Canonical UTC Timestamp Normalization

Lexical SQLite comparisons (`start_at < ?1`, `end_at > ?2`, `ORDER BY start_at`) are only safe if **every** stored and queried timestamp uses the exact same UTC string format. Equivalent instants such as `2026-12-09T10:00:00Z`, `2026-12-09T10:00:00.000Z`, and `2026-12-09T15:30:00+05:30` must never be compared raw as unnormalized input strings.

- **Single Canonical Format:** Reuse `crate::domain::clock::format_utc_ms(DateTime<Utc>) -> String` (`YYYY-MM-DDTHH:MM:SS.sssZ`). Do **not** introduce a second timestamp format or duplicate formatting helper.
- **Normalization & Sub-Second Rejection Helper (`domain/clock.rs` & `domain/time_log.rs`):**
  1. Parse external RFC-3339/ISO-8601 strings via `DateTime::parse_from_rfc3339` and convert `.with_timezone(&Utc)`.
  2. Truncate/normalize to millisecond precision (`format_utc_ms(instant)` / millisecond-aligned `DateTime<Utc>`) so domain duration math operates on the exact persisted millisecond instants.
  3. Validate `end_at > start_at`, `start_at <= now_utc`, `end_at <= now_utc`, and `duration_seconds = (end_at - start_at).num_seconds() >= 1` (`>= 1,000 ms`). Any sub-second manual interval (e.g., `999 ms`) is rejected with `ErrorCode::Validation` **before** overlap queries or SQLite writes (keeping the `duration_seconds > 0` schema constraint intact without relying on SQLite `CHECK` failure).
  4. Pass only the canonical `format_utc_ms` strings to `time_log_repo` for overlap queries, inserts, updates, and `ORDER BY` sorting.

### 7.2 Half-Open `[start_at, end_at)` Overlap & Zero-Duration Exclusion

Time intervals are **half-open** `[start_at, end_at)`. Adjacent intervals such as `[10:00, 11:00)` and `[11:00, 12:00)` do **not** overlap.

In addition, a timer stopped after a backward clock jump produces a historical **zero-duration** closed log (`end_at == start_at`, `duration_seconds == 0`), representing the empty interval `[t, t)`. An empty interval contains zero instants and **must not** block future timers or manual entries, even if the wall clock is still earlier than `t`.

#### Canonical Overlap SQL Predicates (Global Across Non-Deleted Logs)

For a candidate **closed** interval `[cand_start, cand_end)` (normalized canonical strings, `cand_start < cand_end`):

```sql
deleted_at IS NULL
AND (?exclude_id IS NULL OR id != ?exclude_id)
AND start_at < ?cand_end
AND (
    end_at IS NULL
    OR (end_at > start_at AND end_at > ?cand_start)
)
```

For starting an **active timer** at `cand_start` (`[cand_start, +inf)`):

```sql
deleted_at IS NULL
AND end_at IS NOT NULL
AND end_at > start_at
AND end_at > ?cand_start
```
(Together with `ux_task_time_logs_single_active_timer`, no other `end_at IS NULL` row can exist.)

Notice that `end_at > start_at` explicitly excludes any zero-duration closed log (`end_at == start_at`) from both predicates while preserving the row in `task_time_logs`.

### 7.3 Coverage Across All 8 Operations

1. **`start_timer`**: Checks `end_at IS NOT NULL AND end_at > start_at AND end_at > now_utc` (+ active-timer check / partial unique index).
2. **`stop_active_timer`**: Computes `end_at = max(now_utc, start_at)`. If `end_at > start_at`, checks `[start_at, end_at)` overlap with `exclude_id = Some(active.id)`. If `end_at == start_at` (`duration_seconds = 0`), stores the zero-duration log without blocking.
3. **`switch_timer`**: Stops old timer first (writing its `end_at`; if `now_utc < old.start_at`, `end_at = old.start_at` and `duration_seconds = 0`), then checks `start_timer` overlap for the new task at `now_utc`. Because zero-duration logs are excluded (`end_at > start_at`), switching after a backward clock jump succeeds cleanly!
4. **`create_manual_time_log`**: Checks `[start_at, end_at)` (`exclude_id = None`) against non-empty closed logs and any active timer.
5. **`update_manual_time_log`**: Checks `[start_at, end_at)` (`exclude_id = Some(log.id)`) so self-overlap does not occur.
6. **`delete_manual_time_log`**: Soft-deletes (`deleted_at = now_utc`), freeing the interval via `deleted_at IS NULL`.
7. **`TaskService::set_task_status` (`done`/`cancelled`)**: Calls `stop_timer_for_task_in_tx` using the same stop/clamp logic.
8. **`TaskService::delete_task`**: Calls `stop_timer_for_task_in_tx` before soft-deleting the task.

---

## 8. Manual Time-Entry Audit Migration (`0009`) & Runner Registration

SQLite does not support modifying an inline `CHECK` constraint via `ALTER TABLE`. Gate 3A requires:

1. **New SQL Migration (`src-tauri/migrations/0009_task_events_manual_time_audit.sql`):**
   - Do **not** modify migrations `0001`–`0008`.
   - Rebuild `task_events` inside the migration transaction while preserving **original `rowid`** and chronological tie-breaker ordering (`task_event_repo::list_for_task` uses `ORDER BY occurred_at ASC, rowid ASC`):
     1. `DROP TRIGGER IF EXISTS trg_task_events_no_update;`
     2. `DROP TRIGGER IF EXISTS trg_task_events_no_delete;`
     3. `CREATE TABLE task_events_new (...)` identical to `0004` + `'manual_time_updated'` and `'manual_time_deleted'` in `event_type CHECK (...)`, keeping `task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT` and `device_id TEXT NOT NULL`.
     4. Copy all historical rows preserving `rowid` and order:
        ```sql
        INSERT INTO task_events_new (rowid, id, task_execution_id, event_type, old_value, new_value, occurred_at, device_id)
        SELECT rowid, id, task_execution_id, event_type, old_value, new_value, occurred_at, device_id
        FROM task_events
        ORDER BY rowid ASC;
        ```
     5. `DROP TABLE task_events;`
     6. `ALTER TABLE task_events_new RENAME TO task_events;`
     7. Recreate `CREATE INDEX idx_task_events_task_time ON task_events(task_execution_id, occurred_at);`
     8. Recreate `trg_task_events_no_update` and `trg_task_events_no_delete` (`0007` immutability triggers).
2. **Migration Runner Registration (`src-tauri/src/infrastructure/migrations.rs`):**
   - Append `M::up(include_str!("../../migrations/0009_task_events_manual_time_audit.sql"))` to `const MIGRATIONS` after `0008`, preserving exact `0001`–`0009` ordering.
3. **Audit JSON Payloads (all with mandatory `device_id: &str`):**
   - `timer_started`: `new_value = {"time_log_id", "start_at"}`
   - `timer_stopped`: `new_value = {"time_log_id", "start_at", "end_at", "duration_seconds"}`
   - `manual_time_logged`: `new_value = {"time_log_id", "start_at", "end_at", "duration_seconds"}`
   - `manual_time_updated`: `old_value` & `new_value` snapshots of `{time_log_id, start_at, end_at, duration_seconds, note}`
   - `manual_time_deleted`: `old_value` snapshot of `{time_log_id, start_at, end_at, duration_seconds, note}`

---

## 9. Clock Behavior & Elapsed Time Rules

- **UTC Persistence:** All `start_at`, `end_at`, `created_at`, `updated_at`, and `deleted_at` values on `task_time_logs` are stored as canonical `format_utc_ms` strings.
- **Session vs Accumulated Totals:**
  - `accumulated_closed_seconds` = `SUM(duration_seconds)` for non-deleted closed rows (`end_at IS NOT NULL AND deleted_at IS NULL`) on a task.
  - `active_session_seconds` = `max(0, floor((now_utc - active.start_at)))`, computed dynamically for display and never persisted until stop.
  - UI displays them distinctly (live running session vs task total).
- **Backward Clock Jump / Negative Elapsed Clamp:**
  - Display: UI clamps displayed elapsed seconds to `0` if `now_utc < start_at`.
  - Stop: Rust clamps `end_at = start_at` and `duration_seconds = 0`. Zero-duration logs are preserved in history and excluded from overlap checks so starting/switching timers continues working.
- **Sleep & Forward Jump:**
  - Wall-clock UTC difference (`now_utc - start_at`) includes OS sleep duration automatically.
- **Restart Recovery:**
  - On app launch or window focus, frontend calls `get_active_timer`; elapsed display resumes from persisted `start_at` without relying on JS intervals for persistence.

---

## 10. Proposed Modules and Files

### Rust Backend (`src-tauri/` — Gate 3A)
- `migrations/0009_task_events_manual_time_audit.sql` — `task_events` rebuild with `manual_time_updated` / `manual_time_deleted`, `rowid` preservation, index, and `0007` triggers.
- `src/infrastructure/migrations.rs` — Register `0009` in `MIGRATIONS` after `0008`.
- `src/domain/error.rs` — Add `ErrorCode::TimeOverlap` and `ErrorCode::TimerAlreadyRunning`.
- `src/domain/clock.rs` — Add canonical RFC-3339 parser/normalizer using `format_utc_ms` (or expose from `domain::time_log` reusing `clock::format_utc_ms`).
- `src/domain/task.rs` — Add `TaskEventType::ManualTimeUpdated`, `ManualTimeDeleted`, `ensure_timer_eligible`, `apply_timer_start_transition`.
- `src/domain/time_log.rs` — `TimeLogEntryType`, `TaskTimeLog`, `ActiveTimerView`, `TaskTimeSummary`, pure interval/overlap/clamp validation.
- `src/infrastructure/sqlite_repos/time_log_repo.rs` — Parameterized SQLite queries for active timer, overlap checks (excluding zero-duration logs), manual CRUD, and task totals.
- `src/infrastructure/sqlite_repos/task_repo.rs` — Add `update_status_for_timer_start`.
- `src/application/timer_ops.rs` — Shared in-transaction operations (`start_timer_in_tx`, `stop_active_timer_in_tx`, `stop_timer_for_task_in_tx`) requiring `device_id: &str`.
- `src/application/timer_service.rs` — `TimerService` owning `Database::read` / `Database::transaction` (no Tauri dependencies, no `DataChanged` emission).
- `src/application/task_service.rs` — Integrate `stop_timer_for_task_in_tx` into `set_task_status` (`done`/`cancelled`) and `delete_task`, returning whether an active timer was stopped.
- `src/commands/timer.rs` & `src/commands/tasks.rs` — Thin Tauri commands emitting `DataChanged` after `Ok(...)` only.
- `src/lib.rs` — Register `TimerService` on `AppState` and register timer commands.
- `src/lib/bindings.ts` — Regenerated by `tauri-specta` in Gate 3A (no hand-edits).

### React Frontend (`src/` — Gate 3B)
- `src/features/timer/` — `TimerBar` (persistent global active timer indicator + live 1s display ticker + stop/jump-to-task), `SwitchTimerConfirmDialog`, `TaskTimeLogsDrawer` (manual entry form, edit/delete manual logs, closed session list, accumulated vs current session display).
- Integration points in `TodayPage.tsx` and `UpcomingPage.tsx` (Start/Stop/Switch button on non-terminal tasks, distinct display of session vs accumulated time).

---

## 11. Gate 3A & Gate 3B Scope and Acceptance Criteria

### Gate 3A — Focus Timer & Time Logs Backend
- **Scope:** Migration `0009` + registration in `migrations.rs`, `ErrorCode` additions, canonical UTC normalization, `domain/time_log.rs`, `task.rs` timer eligibility/transition, `time_log_repo.rs`, `timer_ops.rs`, `TimerService`, `TaskService` auto-stop integration, `commands/timer.rs`, `commands/tasks.rs` event updates, regenerated `src/lib/bindings.ts`, and Rust unit + SQLite integration + service tests.
- **Acceptance Criteria:**
  1. `0009` is registered in `migrations.rs`, upgrades cleanly from `0008`, applies cleanly on fresh DBs, preserves historical rows + `rowid` ordering + `idx_task_events_task_time` + FKs + `0007` immutability triggers, and accepts `manual_time_updated` / `manual_time_deleted`.
  2. Single global active timer enforced by service logic and `ux_task_time_logs_single_active_timer`.
  3. `start_timer`, `stop_active_timer`, `switch_timer`, and manual CRUD execute in single `BEGIN IMMEDIATE` transactions with zero nested locking.
  4. `TimerService` and `TaskService` remain free of Tauri dependencies; `DataChanged` is emitted only by command handlers after `Ok(...)`.
  5. `TaskService` completion/cancellation/deletion stops an active timer on that task in the same transaction.
  6. External timestamps normalize canonically to `format_utc_ms`, zero-duration logs do not block timer start/switch, and all `task_events` require valid `device_id`.
  7. `cargo test`, `cargo clippy --all-targets -- -D warnings`, `pnpm build`, and `pnpm test` all pass.

### Gate 3B — Focus Timer & Time Logs UI
- **Scope:** Persistent global active-timer bar, start/stop/switch controls on task rows, switch confirmation UI, manual time-entry form + edit/delete, and session vs accumulated time display.
- **Acceptance Criteria:**
  1. Active timer recovers on app launch/reload and ticks smoothly without storing state in JS intervals.
  2. Displayed elapsed time clamps to `00:00:00` if `now < start_at`.
  3. Switching tasks prompts confirmation before calling `switch_timer`.
  4. Manual entry validation and backend `TIME_OVERLAP` / `TIMER_ALREADY_RUNNING` errors surface clearly.
  5. `pnpm build` and Vitest component tests pass.

---

## 12. Risks & Test Plan

- **Key Risks:**
  1. *SQLite trigger or `rowid` order loss during `task_events` rebuild in `0009`*: Mitigated by explicit `INSERT INTO task_events_new (rowid, ...) SELECT rowid, ... FROM task_events ORDER BY rowid ASC` and recreating `idx_task_events_task_time` + both `0007` triggers.
  2. *Nested lock deadlocks between `TaskService` and `TimerService`*: Mitigated structurally by `timer_ops.rs` operating exclusively on `&Transaction<'_>`.
  3. *Timestamp representation drift or zero-duration blocking*: Mitigated by normalizing all external timestamps through `format_utc_ms` and excluding `end_at == start_at` rows from overlap checks.
- **Test Plan (Gate 3A):**
  - **Domain unit tests:**
    - Canonical normalization of equivalent instants (`Z`, `.000Z`, `+05:30`, `-04:00`).
    - Manual entry sub-second duration rejection: `999 ms` rejected (`ErrorCode::Validation`), `1,000 ms` accepted (`duration_seconds == 1`), `1,001 ms` accepted, equivalent-offset timestamps normalized before duration math, enforced on both create and update (leaving existing record unchanged on rejection).
    - Future manual-entry rejection, half-open overlap boundaries, negative timer stop clamp (`duration_seconds = 0` preserved separately from manual validation), `ensure_timer_eligible` across all 3 sources and all 6 statuses.
  - **Migration `0009` tests (`rusqlite_migration`):**
    - Upgrade from `0008` and fresh `0001..0009` init; multiple historical events with identical `occurred_at` preserve exact `rowid` / `list_for_task` order; new audit types accepted; `UPDATE`/`DELETE` on `task_events` aborted by triggers; FK `ON DELETE RESTRICT` intact.
    - **Failed-migration rollback test:** Create DB at `migrations().to_version(&mut conn, 8)`, populate historical `task_events` (including identical timestamps), verify `idx_task_events_task_time` and `0007` triggers, attempt a `0009` migration with a controlled failing statement after the rebuild using `rusqlite_migration::Migrations::from_slice`, verify full transaction rollback (`PRAGMA user_version == 8`), unchanged historical events and `rowid` order, intact index and immutability triggers, and `manual_time_updated` / `manual_time_deleted` still rejected.
  - **Service/transaction & concurrency tests (controlled `Clock` + synchronization primitives, no timing sleeps):**
    - **In-transaction timestamp capture & lock-order reversal test:** Use a controlled/sequenced `Clock` + `std::sync::Barrier` / `mpsc` channels. Hold the DB write lock while Request A is initiated (clock initially at `T0`); advance the clock and allow Request B to acquire the DB lock and execute first (capturing `T1` inside its transaction); then release Request A so it acquires the lock second (capturing `T2 > T1` inside its transaction). Verify persisted timer intervals and `task_events.occurred_at` reflect actual transaction execution order (`T1` then `T2`, never `T0`), and no newly started timer has `start_at < preceding committed stop_at`.
    - Start/stop/recovery across simulated restart with valid `device_id` on every audit event.
    - `start_timer` rejects when timer already running (`TIMER_ALREADY_RUNNING`).
    - `switch_timer` atomic stop + start (both using the same captured `now_utc`), and full rollback if target task is invalid or overlaps.
    - Backward clock jump: stopping active timer produces `duration_seconds = 0` (`end_at = start_at`), preserved in history, and immediately starting or switching to another timer succeeds while `now_utc` is still earlier than that zero-duration log.
    - `TaskService::set_task_status` (`done`/`cancelled`) and `delete_task` auto-stop active timer atomically using the same in-tx `now_utc` (and rollback both on error).
    - Recurring & plan tasks transition `todo -> in_progress` on `start_timer`, while remaining rejected by manual-only CRUD.
    - Manual entry create/update (self-excluded overlap)/delete, sub-second rejection on create & update, audit events (`manual_time_logged`, `manual_time_updated`, `manual_time_deleted`), equivalent-offset timestamp overlap detection, and soft-delete freeing the interval.

---

## 13. Unresolved Questions

- **None blocking Gate 3A.** All 12 product and architecture decisions are resolved.
- **Minor Gate 3B UX detail (non-blocking for Gate 3A):** Confirm during Gate 3B whether `switch_timer` confirmation should use a lightweight modal dialog or an inline banner prompt.

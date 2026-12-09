# Morrow — M4 Phase 4A: Recurring Tasks Backend Proposal

> **Status:** Planning Proposal Only (Revision 4 — Monotonic Future-Only Cursor & Consistent Work-History Protection)  
> **Scope:** Gate 4A (Recurring Tasks Backend) + brief Gate 4B UI outline

---

## 1. Existing Implementation Inventory

- **Database Schema (`0004_tasks_and_recurrence.sql` & `0007_immutable_task_events.sql`):**
  - `recurring_tasks`: `id`, `title`, `description`, `priority`, `planned_start`, `planned_end`, `estimated_minutes`, `notes`, `area_id`, `project_id`, `goal_id`, `status` (`active` | `paused` | `ended`), `missed_policy` (`keep_as_missed` | `skip` | `ask`), `created_at`, `updated_at`, `deleted_at`, `version`. Indexed on `status WHERE deleted_at IS NULL`.
  - `recurrence_rules`: `id`, `recurring_task_id` (`UNIQUE REFERENCES recurring_tasks(id) ON DELETE CASCADE`), `frequency` (`daily` | `weekly` | `monthly` | `yearly` | `interval`), `interval_value >= 1`, `weekdays_json`, `month_day (1..31)`, `month_last_day (0|1)`, `timezone`, `start_date`, `end_date (>= start_date)`, `max_occurrences (>= 1)`, `created_at`, `updated_at`, `version`, `CHECK (NOT (month_day IS NOT NULL AND month_last_day = 1))`.
  - `task_executions`:
    - `source = 'recurring'` requires `recurring_task_id IS NOT NULL AND original_date IS NOT NULL AND plan_task_id IS NULL AND plan_day_session_id IS NULL`.
    - `CHECK (source != 'recurring' OR rollover_policy = 'never')` prevents normal rollover at the schema layer.
    - `ux_task_executions_recurring_origin` (`UNIQUE ON (recurring_task_id, original_date) WHERE source = 'recurring' AND recurring_task_id IS NOT NULL`) enforces idempotency across **all** rows including soft-deleted rows (`deleted_at IS NOT NULL`).
  - `task_events`: immutable via `0007` triggers; already includes `'created'`, `'updated'`, `'status_changed'`, `'rescheduled'`, `'missed'`, `'skipped'`, `'deleted'`, `'restored'`, and timer audit types.
- **Domain & Settings:**
  - `domain/settings.rs`: `MissedPolicy` (`KeepAsMissed`, `Skip`, `Ask`) and `recurrence_horizon_days` (default `30` or `14` in settings; Gate 4A uses `max(settings.recurrence_horizon_days, 30)` or `settings.recurrence_horizon_days` with default `30` — see §2) already exist.
  - `domain/task.rs`: `TaskSource::Recurring`, `TaskStatus::{Todo, InProgress, Done, Cancelled, Missed, Skipped}`, `ensure_timer_eligible`, and `apply_timer_start_transition` already support recurring executions for focus timers.
  - `domain/clock.rs`: stateless `Clock`, `ClockConfig::logical_day`, `format_utc_ms`.
- **Application & Commands:**
  - `RolloverService` strictly filters `source = 'manual'`.
  - `application/timer_ops.rs`: `stop_timer_for_task_in_tx` is ready to be called by recurring occurrence lifecycle operations (`done`, `cancelled`, `missed`, `skipped`, soft-delete) inside a single `BEGIN IMMEDIATE` transaction.
  - `commands/events.rs`: `DataDomain::Recurrence` and `DataDomain::Tasks` already exist.
- **Missing (to implement in Gate 4A):**
  - `domain/recurrence.rs` (entities, rule validation, pure date-expansion engine, edit scopes, occurrence status transitions).
  - `infrastructure/sqlite_repos/recurrence_repo.rs` + recurring helpers in `task_repo.rs`.
  - `application/recurrence_service.rs` (`RecurrenceService`).
  - `commands/recurrence.rs` + `AppState` / `lib.rs` registration + regenerated `src/lib/bindings.ts`.

---

## 2. Requirements & Behavioral Decisions

1. **Frequencies & Schedules:**
   - `daily`: every day (`interval_value = 1`), or every `N` days (`interval_value >= 1`), or weekdays-only when `weekdays_json` is set (e.g., `["mon","tue","wed","thu","fri"]`).
   - `weekly`: every `N` weeks on `weekdays_json` (if empty/omitted, defaults to the weekday of `start_date`). Week boundary is Monday-based or anchored to `start_date`'s week (`(candidate_week_monday - start_week_monday) % interval_value == 0`).
   - `monthly`: every `N` months on either `month_last_day = 1` (actual last calendar day of that month) or `month_day` (`1..31`; if `month_day` exceeds days in that month, e.g. `31` in February/April, clamps to the last day of that month; if both `month_day` and `month_last_day` are unset, defaults to `start_date.day()`).
   - `yearly`: every `N` years on `(start_date.month(), start_date.day())` (clamping `Feb 29` to `Feb 28` in non-leap years).
   - `interval`: every `interval_value` calendar days from `start_date` (`(candidate - start_date).num_days() % interval_value == 0`).
2. **Generation Horizon:**
   - Default rolling horizon is **30 days** (`[logical_today, logical_today + 29 days]` inclusive, i.e., `30` calendar days starting from `logical_today`, or using `settings.recurrence_horizon_days` defaulting to `30` if configured).
3. **Occurrence Identity & Soft-Deletion:**
   - Each generated occurrence gets a fresh UUIDv7 `id` and `(recurring_task_id, original_date)` as its idempotency key.
   - `ux_task_executions_recurring_origin` prevents duplicates even when an occurrence has `deleted_at IS NOT NULL`; regenerating never recreates a soft-deleted occurrence (explicit restore recovers it).
4. **Rollover & Timer Isolation:**
   - Recurring occurrences always set `rollover_policy = 'never'` and are never touched by `RolloverService`.
   - Focus timers & manual time logs continue working on `todo`/`in_progress` recurring occurrences via existing `TimerService` + `timer_ops`.

---

## 3. Database Changes

- **Minimal Migration Required (`0010_recurrence_catchup_cursor.sql`):**
  - `ALTER TABLE recurrence_rules ADD COLUMN catchup_cursor_date TEXT;`
  - Registered in `src-tauri/src/infrastructure/migrations.rs` after `0009_task_events_manual_time_audit.sql`.
  - No other table changes are needed (`0004` and `0007` already provide `recurring_tasks`, `recurrence_rules`, `task_executions`, `ux_task_executions_recurring_origin`, and immutable `task_events`).

---

## 4. Recurrence Generation Algorithm (Pure, Bounded & Idempotent)

1. **Logical Date Window & Active-Series Filter:**
   - Only series with `recurring_tasks.status == 'active'` and `deleted_at IS NULL` generate occurrences (`paused` and `ended` series generate neither catch-up nor future occurrences).
   - Inside `Database::transaction`, capture `now_utc = self.clock.now_utc()` once and compute `logical_today = compute_logical_day(now_utc, rule_tz, settings.day_start_time)`.
   - Future horizon window: `[max(rule.start_date, logical_today), min_opt(rule.end_date, logical_today + (horizon_days - 1))]`.
   - Historical catch-up window: `[rule.start_date, min_opt(rule.end_date, logical_today - 1 day)]`.
2. **Deterministic `max_occurrences` Ordinals (Pure `NaiveDate` Math):**
   - Occurrence ordinals are **never** derived from database row counts. Every valid occurrence date `d >= rule.start_date` has an intrinsic 1-based ordinal `ordinal(rule, d) >= 1` determined solely by `rule` and `rule.start_date`:
     - **`interval` / `daily` (no weekday filter):** `d` is valid iff `days = (d - start_date).num_days() >= 0 && days % interval_value == 0`, with `ordinal = (days / interval_value) + 1`.
     - **`daily` (with `weekdays_json`) & `weekly`:** Anchor week cycles to `start_week_monday = week_monday(start_date)`. A date `d >= start_date` is valid iff `((week_monday(d) - start_week_monday).num_days() / 7) % interval_value == 0` (for `weekly`; every day for `daily`) and `d.weekday() ∈ weekdays`. Its ordinal is its 1-based position in the deterministic sequence of matching dates starting from `start_date`.
     - **`monthly` (`month_day` clamped or `month_last_day = 1`):** For cycle `k = 0, 1, 2, ...`, step `k * interval_value` calendar months from `start_date`'s `(year, month)`. Target day is `last_day_of_month` if `month_last_day == 1`, else `min(target_day, last_day_of_month)` (defaulting `target_day` to `start_date.day()` if unset). Skip any `d_k < start_date` (e.g., `start_date = 2026-01-15`, `month_day = 10` starts at `2026-02-10`); each `d_k >= start_date` receives sequential ordinal `1, 2, 3, ...`.
     - **`yearly`:** For cycle `k = 0, 1, 2, ...`, year `y_k = start_date.year() + k * interval_value`, day `min(start_date.day(), last_day_of(y_k, start_date.month()))` (`Feb 29 -> Feb 28` in non-leap years). Ordinal is `k + 1`.
   - An occurrence `d` is eligible iff `rule.max_occurrences.map_or(true, |max| ordinal <= max)`. Soft-deleted occurrences still consume their intrinsic ordinal, and ordinals are unaffected by catch-up batch boundaries or rolling windows.
3. **Persisted, Bounded Historical Catch-Up (`catchup_cursor_date`):**
   - `recurrence_rules.catchup_cursor_date` (`Option<NaiveDate>`, initialized to `NULL` on rule creation) persists the **inclusive highest `original_date` already processed by historical catch-up**.
   - Inside `evaluate_and_generate`'s `BEGIN IMMEDIATE` transaction, for each `active` rule (`paused` and `ended` rules do not advance or generate):
     1. Compute `scan_start = catchup_cursor_date.map(|c| max(rule.start_date, c + 1 day)).unwrap_or(rule.start_date)` and `catchup_end = min_opt(rule.end_date, logical_today - 1 day)`.
     2. If `scan_start > catchup_end`, catch-up is complete (`catchup_remaining = false`).
     3. Otherwise, jump directly to the first eligible rule date `>= scan_start` using pure `NaiveDate` math (never scanning `[rule.start_date, scan_start - 1]` and never loading all historical rows from DB) and collect at most **`MAX_CATCHUP_BATCH_SIZE` (`60`)** consecutive eligible dates up to `catchup_end` (stopping early if `ordinal > max_occurrences`).
     4. Insert each date idempotently (`INSERT OR IGNORE INTO task_executions`, inserting `TaskEventType::Created` only when `affected == 1`). Soft-deleted rows in `[scan_start, last_processed_date]` are untouched by `INSERT OR IGNORE` thanks to `ux_task_executions_recurring_origin`.
     5. **Atomic cursor update:** Update `recurrence_rules.catchup_cursor_date = last_processed_date` (or `catchup_end` once `end_date` / `max_occurrences` is exhausted) in the **same transaction**; if any write fails, the transaction rolls back so the cursor never advances past lost occurrences.
     6. **Rule Creation vs. Future-Only Edits (`catchup_cursor_date` monotonicity):**
        - *New rule creation:* Initializes `catchup_cursor_date = NULL` (no prior edit boundary exists, so initial catch-up may backfill from `rule.start_date` if `start_date < logical_today`).
        - *Future-only edits (`this_and_future` with `effective_anchor = anchor_date`, or `entire_series_future_only` with `effective_anchor = logical_today`):* **Never** reset `catchup_cursor_date` to `NULL` and **never** move it backwards (even if `start_date` is edited to an earlier date). Atomically set `catchup_cursor_date = max_opt(existing_cursor, effective_anchor - 1 day)` inside the edit transaction: if `existing_cursor` was earlier (or `NULL`), it advances to `effective_anchor - 1 day` so catch-up starts at `>= effective_anchor` and pre-anchor history is preserved; if `existing_cursor` is already later than `effective_anchor - 1 day`, it stays unchanged so already-processed dates are never regenerated.
4. **Idempotent Insertion (`recurrence_repo::insert_occurrence_if_absent`):**
   - `INSERT OR IGNORE INTO task_executions (...)` with `source = 'recurring'`, `status = 'todo'`, `scheduled_date = original_date`, `original_date = date`, `rollover_policy = 'never'`, and snapshotted rule/definition fields.
   - Inserts `TaskEventType::Created` into `task_events` with `device_id` **only** when `affected == 1`.

---

## 5. Missed-Occurrence Lifecycle (Bounded & Starvation-Free)

Executed inside `RecurrenceService::evaluate_and_generate` in strict phase order inside one `BEGIN IMMEDIATE` transaction:
1. **Phase A:** Bounded historical catch-up (`<= MAX_CATCHUP_BATCH_SIZE` earliest missing past dates per active rule, advancing `catchup_cursor_date`).
2. **Phase B:** Future rolling horizon generation (`[logical_today, logical_today + horizon_days - 1]`).
3. **Phase C:** Bounded missed-policy evaluation (`MAX_MISSED_BATCH_SIZE = 100` per run).

1. **Bounded Transition Query (No Second Cursor Needed, Zero `ask` Starvation):**
   - Query active past recurring occurrences with `missed_policy IN ('keep_as_missed', 'skip')` in deterministic chronological order:
     ```sql
     SELECT te.*, rt.missed_policy
     FROM task_executions te
     JOIN recurring_tasks rt ON rt.id = te.recurring_task_id
     WHERE te.source = 'recurring'
       AND te.deleted_at IS NULL
       AND rt.deleted_at IS NULL
       AND te.status IN ('todo', 'in_progress')
       AND te.scheduled_date < ?logical_today
       AND rt.missed_policy IN ('keep_as_missed', 'skip')
     ORDER BY te.scheduled_date ASC, te.id ASC
     LIMIT 100
     ```
   - Because `keep_as_missed` and `skip` transition rows out of `('todo', 'in_progress')` and `ask` rows are excluded from this query, `ask` occurrences **cannot** consume the batch or starve other pending transitions, and repeated runs naturally process subsequent batches in chronological order.
   - Pending `ask` occurrences (`rt.missed_policy = 'ask'`, `te.status IN ('todo', 'in_progress')`, `te.scheduled_date < ?logical_today`) are queried separately (`ORDER BY te.scheduled_date ASC, te.id ASC LIMIT 100`) and returned in `pending_missed_prompts`.
2. **Policy Application (inside single `BEGIN IMMEDIATE` transaction):**
   - **`keep_as_missed`:**
     - Stop any active timer on that occurrence via `timer_ops::stop_timer_for_task_in_tx`.
     - Update `status = 'missed'`, `updated_at = now_iso`, `version = version + 1`.
     - Insert `TaskEventType::Missed` (`old_value = previous_status`, `new_value = "missed"`).
   - **`skip`:**
     - Stop any active timer via `timer_ops::stop_timer_for_task_in_tx`.
     - Update `status = 'skipped'`, `updated_at = now_iso`, `version = version + 1`.
     - Insert `TaskEventType::Skipped`.
   - **`ask`:**
     - Leave `status` untouched (`todo` or `in_progress`) and return in `pending_missed_prompts` so Gate 4B UI can prompt the user to choose Complete (`done`), Keep Missed (`missed`), or Skip (`skipped`).
   - None of these policies ever moves `scheduled_date` forward.
3. **Occurrence Status Transitions (`RecurrenceService::set_occurrence_status`):**
   - Supports recurring occurrence transitions:
     - `todo | in_progress -> done | cancelled | missed | skipped`
     - `missed -> done | skipped` (explicit recovery)
     - `done | cancelled | skipped -> todo` (reopen)
   - Whenever transitioning to `done`, `cancelled`, `missed`, or `skipped`, calls `timer_ops::stop_timer_for_task_in_tx` atomically in the same transaction and records `StatusChanged` / `Missed` / `Skipped` in `task_events`.

---

## 6. Edit-Scope Semantics (Protecting Occurrences Containing Work)

### Eligibility Guard for Series-Wide Edits

For both `this_and_future` (`cutoff = anchor_date`) and `entire_series_future_only` (`cutoff = logical_today`), an existing occurrence is eligible to be updated or soft-deleted by a series edit **only if all** of the following hold:
1. `source = 'recurring' AND recurring_task_id = ?1 AND deleted_at IS NULL`
2. `scheduled_date >= cutoff`
3. `status = 'todo'` (every `in_progress`, `done`, `cancelled`, `missed`, and `skipped` occurrence is **preserved unchanged**)
4. **No time-log history whatsoever and no active timer:**
   ```sql
   NOT EXISTS (
       SELECT 1 FROM task_time_logs ttl
       WHERE ttl.task_execution_id = task_executions.id
   )
   ```
   *(Do **not** filter `task_time_logs` by `deleted_at`: even soft-deleted time logs represent historical work and strictly protect the occurrence from series-wide modification or soft-deletion.)*

Any occurrence with `status = 'in_progress'`, terminal status, or **any** `task_time_logs` row (active timer, closed log, or soft-deleted log) is **never** modified or soft-deleted by a series edit; its data, `task_time_logs`, and `task_events` remain intact.

1. **`this_occurrence_only`:**
   - Modifies only the selected `task_execution` row (`title`, `description`, `priority`, `scheduled_date`, `planned_start`, `planned_end`, `estimated_minutes`, `notes`) while preserving `original_date` and leaving `recurring_tasks` + `recurrence_rules` untouched. Records `Updated` / `Rescheduled` in `task_events`.
2. **`this_and_future` (anchored at `anchor_date`):**
   - Updates `recurring_tasks` definition and/or `recurrence_rules` (`version = version + 1`) and atomically sets `catchup_cursor_date = max_opt(existing_cursor, anchor_date - 1 day)`.
   - Updates eligible future occurrences (`scheduled_date >= anchor_date`, `status = 'todo'`, no `task_time_logs` rows whatsoever regardless of `deleted_at` status) whose `original_date` still matches the updated rule; soft-deletes (`deleted_at = now_iso`) eligible future `todo` occurrences with no `task_time_logs` rows whatsoever (regardless of `deleted_at` status) whose `original_date` no longer matches the updated rule; and generates missing occurrences for `[anchor_date, horizon_end]`.
3. **`entire_series_future_only`:**
   - Updates `recurring_tasks` and `recurrence_rules` and atomically sets `catchup_cursor_date = max_opt(existing_cursor, logical_today - 1 day)`.
   - Applies updates and soft-deletes only to eligible future occurrences (`scheduled_date >= logical_today`, `status = 'todo'`, no `task_time_logs` rows whatsoever regardless of `deleted_at` status), and regenerates `[logical_today, horizon_end]`.
4. **Series Lifecycle (`pause`, `resume`, `end`, `delete`):**
   - `pause`: sets `recurring_tasks.status = 'paused'` (stops generating new occurrences; existing occurrences remain).
   - `resume`: sets `recurring_tasks.status = 'active'` and runs horizon generation from `logical_today`.
   - `end`: sets `recurring_tasks.status = 'ended'` and records an `ended` lifecycle audit event; stops future generation and preserves **all** existing occurrences (past and future), time logs, and audit history unchanged.
   - `delete`: soft-deletes `recurring_tasks` (`deleted_at`), records a `deleted` lifecycle audit event, preserves all past occurrences (`original_date < logical_today`), and atomically soft-deletes only future (`original_date >= logical_today`) `todo` occurrences with no `task_time_logs` rows whatsoever (including soft-deleted logs), recording `TaskEventType::Deleted` for each removed occurrence.

---

## 7. Transaction & Concurrency Behavior

- Every `RecurrenceService` write operation executes inside **one** `self.db.transaction(|tx| ...)` (`BEGIN IMMEDIATE`), capturing `now_utc = self.clock.now_utc()` **inside** the transaction closure and loading `device_id` from `settings_repo::get(tx)?.device_id`.
- `evaluate_and_generate` is idempotent under repeated or concurrent invocations: `BEGIN IMMEDIATE` serializes writers and `ux_task_executions_recurring_origin` guarantees no duplicate `(recurring_task_id, original_date)` rows can ever exist.
- `commands/recurrence.rs` emits `DataChanged { domains: vec![DataDomain::Recurrence, DataDomain::Tasks, ...] }` (including `DataDomain::Timer` whenever `stop_timer_for_task_in_tx` stopped an active timer) **only** after `Ok(...)` returns.

---

## 8. Test Plan

- **Domain unit tests (`domain::recurrence`):**
  - `daily`, `interval` (every `N` days), `daily` weekdays-only, `weekly` (multi-week + multi-weekday), `monthly` (`month_day = 31` clamping in Feb/Apr, `month_last_day = 1` across 28/29/30/31-day months), `yearly` (`Feb 29` on leap year 2024/2028 vs `Feb 28` on 2025/2026), `end_date`, and deterministic `max_occurrences` ordinals independent of DB row counts or soft deletion.
  - DST spring-forward / fall-back (`America/New_York`, `Australia/Lord_Howe`) proving calendar-date generation never shifts or skips a day.
  - Logical-day boundary (`03:59` vs `04:00` local time) for missed-occurrence evaluation.
- **Integration tests (`src-tauri/tests/recurrence_backend.rs`):**
  - Full CRUD + pause/resume/end + 30-day rolling horizon generation.
  - **Persisted Catch-Up Cursor & Bounded Missed Evaluation:** Long offline gap (> `60` dates) catches up in `<= 60`-date batches advancing `catchup_cursor_date` atomically without scanning prior dates or skipping dates; failed transactions roll back `catchup_cursor_date`; > `100` pending missed transitions process across repeated runs in `(scheduled_date ASC, id ASC)` order; `ask` occurrences never starve `keep_as_missed`/`skip` transitions.
  - Idempotency: repeated `evaluate_and_generate` calls and concurrent threads produce zero duplicates and zero duplicate `Created` events.
  - Soft-delete idempotency: deleting an occurrence prevents regeneration and still consumes its `max_occurrences` ordinal; restoring recovers the existing row.
  - Rollover isolation: `RolloverService::run_rollover` never moves or prompts recurring occurrences.
  - Missed-occurrence policies (`keep_as_missed`, `skip`, `ask`), recovery (`missed -> done | skipped`), and atomic timer auto-stop (`stop_timer_for_task_in_tx`) on `missed`/`skip`/`done`/`cancelled`/`delete`.
  - **Edit scopes & work protection:** `this_occurrence_only`, `this_and_future`, `entire_series_future_only` preserve `done`/`cancelled`/`missed`/`skipped`, `in_progress`, and `todo` occurrences containing **any** `task_time_logs` row (including active timers, closed logs, and soft-deleted time logs), and roll back atomically on error.

---

## 9. Acceptance Criteria

1. All 5 frequencies (`daily`, `weekly`, `monthly`, `yearly`, `interval`) and schedule options work deterministically across DST, month-end, and leap years.
2. Generation is idempotent (`ux_task_executions_recurring_origin`) across repeated runs, concurrent calls, and soft-deleted occurrences.
3. Missed-occurrence evaluation respects `keep_as_missed`, `skip`, and `ask` at the logical-day boundary without rolling occurrences forward.
4. Edit scopes never alter completed or historical occurrences.
5. Recurring occurrences remain isolated from manual rollover while remaining compatible with Focus Timer auto-stop and time logs.
6. `cargo test`, `cargo clippy --all-targets -- -D warnings`, `pnpm build`, and `pnpm test` pass with regenerated `src/lib/bindings.ts`.

---

## 10. Implementation Sequence

1. **Gate 4A (Backend):**
   - `domain/recurrence.rs` (entities, validation, date expansion, transitions) + unit tests.
   - `infrastructure/sqlite_repos/recurrence_repo.rs` + `task_repo.rs` recurring query/update helpers.
   - `application/recurrence_service.rs` (CRUD, lifecycle, `evaluate_and_generate`, missed recovery, edit scopes, timer auto-stop integration).
   - `commands/recurrence.rs`, `app_state.rs`, `lib.rs`, regenerated `src/lib/bindings.ts`, and `tests/recurrence_backend.rs`.
2. **Gate 4B (Frontend — Outline):**
   - Recurring task list/creation/edit modal (with frequency & edit-scope selector), Today/Upcoming recurring occurrence badges & missed-prompt banner, and lifecycle integration on app launch/focus.

---

## 11. Summary of Revision 3 Corrections & Algorithm Interaction

1. **Persisted Catch-Up Cursor (`0010_recurrence_catchup_cursor.sql`):** `recurrence_rules.catchup_cursor_date` tracks the inclusive highest `original_date` caught up so far. Phase A jumps directly to `max(rule.start_date, catchup_cursor_date + 1 day)` using pure `NaiveDate` math, processes at most `60` eligible dates per run, inserts idempotently via `ux_task_executions_recurring_origin`, and advances `catchup_cursor_date` inside the same `BEGIN IMMEDIATE` transaction.
2. **Bounded Missed-Policy Evaluation (`MAX_MISSED_BATCH_SIZE = 100`):** Phase C queries `rt.missed_policy IN ('keep_as_missed', 'skip')` ordered by `(te.scheduled_date ASC, te.id ASC) LIMIT 100`, atomically stopping active timers and transitioning rows out of `('todo', 'in_progress')`. Querying `ask` rows separately prevents `ask` prompts from starving `keep_as_missed`/`skip` transitions without needing a second cursor.
3. **Full Work-History Protection:** `this_and_future` and `entire_series_future_only` restrict updates and soft-deletes to `status = 'todo'` occurrences with `NOT EXISTS (SELECT 1 FROM task_time_logs ttl WHERE ttl.task_execution_id = task_executions.id)` (no `deleted_at` filter), protecting all occurrences with any active, closed, or soft-deleted work history.

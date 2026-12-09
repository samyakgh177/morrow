# Morrow — Milestone 6: Habits Implementation Plan

**Status:** Final Approved Plan (Planning Only — Pre-Implementation)  
**Prerequisites Completed:** M1 Foundation, M2 Core Tasks, M3 Focus Timer, M4 Recurring Tasks, M5 Calendar & Standalone Events

---

## 1. Repository Audit

Inspection of the repository confirms that the database schema, navigation route, IPC event domain, and logical-day infrastructure for Habits are already in place, while habit domain, repository, service, command, and UI modules do not yet exist.

### 1.1 Existing Schema (`src-tauri/migrations/0005_habits_calendar_inbox.sql`)

- **`habits` table:**
  - Columns: `id`, `area_id`, `goal_id`, `project_id`, `name`, `description`, `tracking_type` (`'boolean' | 'numeric' | 'duration'`), `frequency` (`'daily' | 'weekly' | 'monthly' | 'custom'`), `target_count`, `target_value`, `min_threshold`, `unit`, `weekdays_json`, `rest_days_json`, `interval_value`, `start_date`, `end_date`, `reminder_time`, `status` (`'active' | 'paused' | 'archived'`), `created_at`, `updated_at`, `deleted_at`, `version`.
  - `CHECK` constraints: non-empty trimmed `name`, valid `tracking_type`/`frequency`/`status`, `target_count >= 1`, `target_value > 0`, `min_threshold > 0`, `interval_value >= 1`, `end_date IS NULL OR end_date >= start_date`, `min_threshold IS NULL OR target_value IS NULL OR min_threshold <= target_value`, `version >= 1`.
  - Indexes: `idx_habits_status ON habits(status) WHERE deleted_at IS NULL`, `idx_habits_project ON habits(project_id) WHERE deleted_at IS NULL`.
- **`habit_logs` table:**
  - Columns: `id`, `habit_id` (`REFERENCES habits(id) ON DELETE RESTRICT`), `log_date` (local `YYYY-MM-DD`), `status` (`'completed' | 'skipped' | 'rest'`), `numeric_value` (`REAL >= 0`), `duration_seconds` (`INTEGER >= 0`), `note`, `created_at`, `updated_at`, `deleted_at`, `version`.
  - Partial unique index: `ux_habit_logs_single_skip_or_rest ON habit_logs(habit_id, log_date) WHERE status IN ('skipped', 'rest') AND deleted_at IS NULL`.
  - Blanket `UNIQUE(habit_id, log_date)` is intentionally omitted (`D-018`) to allow multiple `'completed'` entries per day for `numeric` and `duration` habits.
  - Indexes: `idx_habit_logs_habit_date`, `idx_habit_logs_date` (both `WHERE deleted_at IS NULL`).
- **Schema assessment:** No new SQL migration is required for M6. Application-level serialized `Database::transaction` (`BEGIN IMMEDIATE`) enforces single-active-log-per-date for `boolean` habits and rejects mixing `'completed'` with `'skipped'`/`'rest'` on the same `(habit_id, log_date)`.

### 1.2 Reusable Foundations

- **Rust:**
  - `domain::clock::{Clock, ClockConfig, format_utc_ms}` and `settings_repo::get` (`timezone`, `day_start_time`, `week_starts_on`).
  - `domain::task::deserialize_patch_field` and `domain::calendar::validate_local_date`.
  - `infrastructure::db::Database::{read, transaction}` (`BEGIN IMMEDIATE`).
  - `commands::events::{DataChanged, DataDomain::Habits}`.
  - `infrastructure::sqlite_repos::activity_event_repo` (`insert`, `list_for_entity`).
- **Frontend:**
  - `"habits"` navigation route in `src/app/navigation/nav-items.ts` (currently rendered via `ModulePlaceholder` in `src/App.tsx`).
  - `useModalFocusTrap`, `useUiStore` (`hasOtherModalOpen` bidirectional modal exclusivity).
  - `useLogicalTodayQuery`, `useManualRolloverTrigger`, `TodayPage.tsx`.

---

## 2. Confirmed Product & Technical Decisions

### 2.1 Core Foundation Decisions (`D-014`, `D-015`, `D-018`)
- Habits and `habit_logs` are strictly separate from `task_executions`, `recurring_tasks`, and `calendar_events`. Ordinary rollover never touches habits.
- Supported tracking types: `boolean`, `numeric` (with `unit`, `target_value`, `min_threshold`), and `duration` (stored in `duration_seconds`, with `target_value` / `min_threshold`).
- `numeric` and `duration` habits allow multiple active `'completed'` logs on the same `log_date`; `boolean` habits allow at most one active log per `(habit_id, log_date)`.
- Optional `project_id` (plus nullable `area_id`, `goal_id`); relationship pickers remain deferred until M7.
- All `log_date` values are local `YYYY-MM-DD` dates evaluated against `ClockConfig::logical_day`.
- Soft deletion (`deleted_at`), archival (`status = 'archived'`), `version = version + 1`, and `expected_version` optimistic concurrency are preserved.

### 2.2 Decision 1 — Conflicting Habit Logs
- Mixing `'completed'` with `'skipped'` or `'rest'` on the same `(habit_id, log_date)` is rejected with `AppError::Validation`.
- Users must explicitly delete/soft-delete the conflicting active log before recording another state on that date.
- Do **not** introduce `replaceExisting` auto-replacement semantics.
- Multiple `'completed'` logs on the same `(habit_id, log_date)` remain supported for `numeric` and `duration` habits.

### 2.3 Decision 2 — Tracking Type Immutability
- `tracking_type` (`boolean` | `numeric` | `duration`) is immutable after habit creation.
- `UpdateHabitInput` omits `tracking_type` (cannot convert between `boolean`, `numeric`, and `duration`).
- Historical `habit_logs` are never reinterpreted or migrated.
- `HabitFormModal` clearly displays the habit's tracking type as a read-only indicator during editing.

### 2.4 Decision 3 — Streak and Period Evaluation Rules
- **Rest:**
  - An explicit `'rest'` log preserves the streak neutrally (neither increments completion counts nor breaks the streak).
  - A configured rest day in `rest_days_json` also preserves the streak neutrally without counting as a completion.
- **Skipped:**
  - An explicit `'skipped'` log breaks the streak and does not count as a completion or rest.
- **Incomplete Current Period:**
  - An unlogged current `logical_today` does not break a `daily` or `custom` streak until that logical day closes.
  - An incomplete current week does not break a `weekly` streak until the week closes.
  - An incomplete current month does not break a `monthly` streak until the month closes.
  - Evaluated consistently against `settings.timezone` and `ClockConfig::logical_day`.
- **Weekly Boundaries:**
  - `weekly` periods align to `settings.week_starts_on` (`monday`, `sunday`, or `saturday`).
- **Numeric & Duration Qualification:**
  - A daily `numeric` or `duration` habit qualifies on `log_date` when the sum of active `'completed'` logs reaches:
    1. `min_threshold`, if configured;
    2. otherwise `target_value`, if configured;
    3. otherwise a value strictly greater than `0`.
  - Numeric comparisons use a documented floating-point tolerance (`NUMERIC_EPSILON = 1e-9`, i.e., `sum + NUMERIC_EPSILON >= threshold`) to prevent binary float precision errors (e.g., `0.1 + 0.2 >= 0.3`).
- **`custom` Interval Frequency Evaluation:**
  - `frequency = 'custom'` evaluates scheduled occurrence dates `d >= start_date` (and `d <= end_date` if set) where `(d - start_date).num_days() % interval_value == 0` (using pure calendar-day math).
  - Non-scheduled dates between `interval_value` steps are neutral (neither increment nor break the streak).
  - On a scheduled `custom` date: qualifying completion increments the streak; explicit `'rest'` or `rest_days_json` preserves the streak neutrally; explicit `'skipped'` or closing unlogged breaks the streak; `d == logical_today` unlogged preserves the streak until the day closes.
- **`daily` with Optional `weekdays_json`:**
  - When `weekdays_json` is empty/`NULL`, every day is scheduled (subject to `rest_days_json`). When `weekdays_json` is non-empty, only selected weekdays are scheduled and unselected weekdays are neutral.
- **Historical Recalculation & Period Progress:**
  - Editing or soft-deleting historical logs recalculates `currentStreak` and `bestStreak` deterministically using the same rest/skipped rules across `[start_date, min(logical_today, end_date)]`.
  - Period progress explicitly distinguishes `completed`, `rest`, `skipped`, and `incomplete` states.

### 2.5 Decision 4 — Activity History
- Record habit lifecycle events in the existing immutable `activity_events` table using `ActivityEntityType::Habit` (`"habit"`) atomically inside the mutation transaction:
  - `created`, `updated`, `paused`, `resumed`, `archived`, `deleted`, `restored`.
- Expose `list_habit_activity` via `activity_event_repo::list_for_entity`.
- No separate habit history table and no SQL migration are needed.

### 2.6 Decision 5 — Calendar Integration Deferred
- Read-only habit indicators on M5 Calendar Day/Week/Month views are deferred out of M6.
- M6 scope covers Habits management, Habit history & progress, and Today dashboard Habit Checklist integration. M5 Calendar components must not be modified in M6.

---

## 3. Proposed Implementation Gates

### Gate 6A — Habit CRUD, Lifecycle & Logging Backend + Habits Page
- **User-Visible Outcome:** Users can open **Habits**, create/edit/pause/resume/archive/soft-delete/restore habits (with `tracking_type` fixed on edit and atomic `activity_events` history), log daily completions (including multiple `numeric`/`duration` entries on the same date), log `skip` or `rest` (rejecting conflicting states), and edit/delete individual log entries.
- **Backend Responsibilities:**
  - `domain/habit.rs`: `Habit`, `HabitLog`, enums (`HabitStatus`, `HabitTrackingType`, `HabitFrequency`, `HabitLogStatus`), `CreateHabitInput`, `UpdateHabitInput` (no `tracking_type`), `LogHabitInput`, `UpdateHabitLogInput`, `DailyHabitSummary`, pure validation.
  - `domain/activity.rs`: Add `ActivityEntityType::Habit` (`"habit"`).
  - `habit_repo.rs`: parameterized SQLite queries, `expected_version` optimistic updates (`version = version + 1`), soft delete/restore.
  - `habit_service.rs`: clock capture once inside `Database::transaction`, `boolean` single-active-log guard, `AppError::Validation` on mixing `'completed'` with `'skipped'`/`'rest'`, multi-entry aggregation, atomic `activity_events` insertion (`created`, `updated`, `paused`, `resumed`, `archived`, `deleted`, `restored`).
  - `commands/habits.rs`: thin async commands emitting `DataChanged { domains: vec![DataDomain::Habits] }`.
- **Frontend Responsibilities:**
  - `queryKeys.habits`, `habit-queries.ts`, `useUiStore` modal exclusivity, `HabitsPage.tsx`, `HabitFormModal.tsx` (fixed `trackingType` badge on edit), `HabitLogModal.tsx`, wire `"habits"` in `App.tsx`.
- **Files Likely to Change:**
  - `src-tauri/src/domain/{mod.rs,habit.rs,activity.rs}`
  - `src-tauri/src/infrastructure/sqlite_repos/{mod.rs,habit_repo.rs}`
  - `src-tauri/src/application/{mod.rs,habit_service.rs}`
  - `src-tauri/src/commands/{mod.rs,habits.rs}`
  - `src-tauri/src/{app_state.rs,lib.rs}`, `src-tauri/tests/habits_backend.rs`
  - `src/lib/{bindings.ts,query-keys.ts}`, `src/stores/ui-store.ts`, `src/App.tsx`
  - `src/features/habits/{habit-queries.ts,HabitsPage.tsx,HabitFormModal.tsx,HabitLogModal.tsx,HabitsPage.test.tsx}`
- **Database Migration:** None.
- **Acceptance Criteria:**
  1. `boolean` habits enforce at most one active log per `(habit_id, log_date)`.
  2. `numeric` and `duration` habits allow multiple `'completed'` entries per date and aggregate daily totals accurately.
  3. Mixing `'completed'` with `'skipped'`/`'rest'` on the same `(habit_id, log_date)` fails with `AppError::Validation`; soft-deleting the conflicting log allows logging the new state.
  4. `tracking_type` cannot be changed on edit and is clearly displayed in the UI.
  5. Habit lifecycle mutations atomically insert `activity_events` rows (`created`, `updated`, `paused`, `resumed`, `archived`, `deleted`, `restored`).
  6. Soft-deleted logs/habits preserve history and can be restored cleanly.

### Gate 6B — Frequency-Aware Streak Engine & Habit History/Progress View
- **User-Visible Outcome:** Users see accurate frequency-aware `currentStreak`, `bestStreak`, and period completion progress (`completed`, `rest`, `skipped`, `incomplete`) for every habit, plus a detail drawer to inspect, backdate, edit, and delete historical logs.
- **Backend Responsibilities:**
  - Pure domain streak & period-progress evaluator in `domain/habit.rs` implementing all Decision 3 rules (`daily`, `weekly` with `week_starts_on`, `monthly`, `custom` interval, `weekdays_json`, `rest_days_json`, `min_threshold`/`target_value`/`> 0` with `1e-9` tolerance, neutral `'rest'`, breaking `'skipped'`, incomplete current period preservation).
  - `HabitService::get_habit_progress` and `list_habits_with_progress` reading `ClockConfig` and `week_starts_on` inside `Database::read`.
- **Frontend Responsibilities:**
  - Display streak & period progress badges on `HabitsPage.tsx`; implement `HabitDetailDrawer.tsx` showing period progress (`completed`/`rest`/`skipped`/`incomplete`), `activity_events` history, and individual `habit_logs` with edit/delete/backdate actions.
- **Files Likely to Change:**
  - `src-tauri/src/domain/habit.rs`, `src-tauri/src/application/habit_service.rs`, `src-tauri/src/commands/habits.rs`, `src-tauri/tests/habits_backend.rs`
  - `src/lib/bindings.ts`, `src/features/habits/{habit-queries.ts,HabitsPage.tsx,HabitDetailDrawer.tsx,HabitsPage.test.tsx}`
- **Database Migration:** None.
- **Acceptance Criteria:**
  1. `daily`, `weekly`, `monthly`, and `custom` interval streaks follow Decision 3 rules (rest neutral, skipped breaks, incomplete current period preserved).
  2. `numeric` and `duration` qualification uses `min_threshold` -> `target_value` -> `> 0` with `1e-9` float tolerance.
  3. Editing or soft-deleting historical logs recalculates `currentStreak` and `bestStreak` consistently.
  4. `weekly` periods respect `settings.week_starts_on`; timezone/`day_start_time` changes affect logical-day evaluation without mutating stored `log_date` strings.

### Gate 6C — Today Dashboard Habit Checklist Integration
- **User-Visible Outcome:** Today's dashboard displays active habits relevant for `logicalToday` in a visually distinct Habit Checklist section with quick boolean toggle, incremental `numeric`/`duration` logging, and `skip`/`rest` actions, synchronized with the Habits view.
- **Backend Responsibilities:**
  - `HabitService::list_habits_for_date(date)` returning active habits (`status = 'active'`, `start_date <= date`, `end_date IS NULL OR end_date >= date`) with daily aggregated totals, threshold/target progress, due/rest-day state, and period status.
- **Frontend Responsibilities:**
  - Add distinct `TodayHabitsSection.tsx` inside `TodayPage.tsx` (in both `timeline` and `grouped_by_plan` layouts, visually distinct from manual tasks, recurring occurrences, and calendar events), sharing `habit-queries.ts` so Today and Habits stay synchronized.
- **Files Likely to Change:**
  - `src-tauri/src/application/habit_service.rs`, `src-tauri/src/commands/habits.rs`, `src-tauri/tests/habits_backend.rs`
  - `src/lib/bindings.ts`, `src/features/habits/TodayHabitsSection.tsx`, `src/features/today/{TodayPage.tsx,TodayPage.test.tsx}`
- **Database Migration:** None.
- **Acceptance Criteria:**
  1. Today displays active habits for `logicalToday` visually distinct from tasks and calendar events.
  2. Paused, archived, deleted, not-yet-started (`start_date > logicalToday`), or ended (`end_date < logicalToday`) habits are excluded.
  3. Logging, skipping, resting, or deleting a log from Today updates both Today and Habits immediately via `queryKeys.habits` and `DataDomain::Habits`.
  4. M5 Calendar components remain unmodified.

---

## 4. Test Strategy & Critical Edge Cases

- **Rust Unit Tests (`domain/habit.rs`):**
  - Validation of `tracking_type`, `frequency`, `min_threshold <= target_value`, `end_date >= start_date`, JSON weekday/rest-day arrays.
  - Streak & period evaluation for `daily` (with/without `weekdays_json`), `weekly` (`monday`/`sunday`/`saturday` starts), `monthly` (leap-year Feb), and `custom` (`interval_value` steps).
  - Neutral `'rest'` vs. breaking `'skipped'`, incomplete current day/week/month preservation, and `numeric` `1e-9` float tolerance (`0.1 + 0.2 >= 0.3`).
- **Rust Integration Tests (`tests/habits_backend.rs`):**
  - `boolean` single-active-log enforcement and `numeric`/`duration` multi-entry aggregation.
  - Rejection (`AppError::Validation`) when mixing `'completed'` with `'skipped'`/`'rest'` on the same `(habit_id, log_date)`, and allowing replacement only after explicit soft deletion of the conflicting log.
  - `tracking_type` immutability and `expected_version` optimistic concurrency.
  - Atomic `activity_events` recording (`created`, `updated`, `paused`, `resumed`, `archived`, `deleted`, `restored`) and rollback on failure.
  - Logical-day `04:00` boundary (`03:59` vs `04:00`) and timezone changes preserving `log_date`.
  - Historical log edit/soft-delete recalculating `currentStreak` and `bestStreak`.
- **Frontend Tests (`HabitsPage.test.tsx`, `TodayPage.test.tsx`):**
  - Habit CRUD with fixed `trackingType` indicator on edit; multi-entry `numeric`/`duration` logging; conflict error handling; `HabitDetailDrawer` historical log edit/delete; Today checklist actions & `queryKeys.habits` synchronization; bidirectional modal exclusivity with `QuickCaptureModal`.

---

## 5. Risks & Explicitly Deferred Scope

- **Risks:**
  1. Unbounded historical `habit_logs` scans during streak calculation as logs grow — mitigate by querying logs per habit ordered descending via `idx_habit_logs_habit_date`.
  2. Floating-point `REAL` precision on `numeric_value` sums — mitigate with `NUMERIC_EPSILON = 1e-9` in `domain/habit.rs`.
- **Explicitly Deferred Scope:**
  - Read-only habit indicators on M5 Calendar Day/Week/Month views.
  - M7 Areas, Goals, Milestones, and Projects management UI & link pickers (`area_id`, `goal_id`, `project_id` remain nullable in M6).
  - M8 Structured Learning Plans.
  - OS push notifications for `habits.reminder_time` (stored as metadata only in M6).
  - M9 History & Analytics cross-entity charts.

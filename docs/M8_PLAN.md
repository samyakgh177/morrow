# Morrow — M8: Structured Learning Plans (Complete Implementation Plan)

**Status:** Implementation-Ready Specification (Awaiting User Approval)  
**Baseline Commit:** `b1d7326` (`feat(organization): implement M7 Gates 7B and 7C organization UI`)  
**Working Tree:** Clean (M7 Gates 7A, 7B, and 7C are all committed)

> **Delivery Principle:** **M8 is one complete product milestone.** The four phases below are internal implementation stages, not independently complete feature deliveries. M8 is only complete when users can create/organize plans, enroll concurrently, execute sessions with snapshot & resource preservation, track time, revisit/skip/advance days, and view active sessions on Today.

---

## 1. Repository Audit

### 1.1 Commit & Workspace State
- `main` is at `b1d7326` with a clean working tree. M7 Gates 7A, 7B, and 7C are committed.
- `src/app/navigation/nav-items.ts` already defines `"plans"` (`BookOpen`, `"Organize"`, `Milestone 8`).
- `src/App.tsx` currently renders `ModulePlaceholder` for `"plans"`.
- `DataDomain` in `src-tauri/src/domain/activity.rs` and `src/lib/bindings.ts` already includes `"plans"`.
- `src/lib/query-keys.ts` does not yet define `plans` query keys or a `"plans"` mapping in `queryRootsForDomain`.

### 1.2 Existing Plan Infrastructure
- **Database (`0003_plans.sql` & `0004_tasks_and_recurrence.sql`):**
  - Tables `plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`, and `plan_day_sessions` exist with composite foreign keys `(enrollment_id, plan_id)` and `(plan_day_id, plan_id)` and partial unique indexes `ux_plan_enrollments_one_live_per_plan` and `ux_plan_day_sessions_one_active_per_enrollment`.
  - `task_executions` has `source = 'plan'`, `plan_task_id`, `plan_day_session_id`, `snapshot_plan_name`, `snapshot_day_number`, `snapshot_phase_title`, and `ux_task_executions_plan_session_task`.
- **Rust Backend:**
  - `TaskExecution` (`domain/task.rs`) and `task_repo.rs` / `recurrence_repo.rs` already map `plan_task_id`, `plan_day_session_id`, and `snapshot_*` fields.
  - `TaskService::set_task_status` and `TimerService` already support `TaskSource::Plan` (`todo` / `in_progress`) and call `timer_ops::stop_timer_for_task_in_tx` when completing or cancelling tasks.
  - `TaskService::update_manual`, `reschedule_task`, and `soft_delete` reject non-manual tasks; `RolloverService` ignores `source = 'plan'` tasks.
  - **Missing:** `domain/plan.rs`, `infrastructure/sqlite_repos/plan_repo.rs`, `application/plan_service.rs`, `commands/plans.rs`, `ActivityEntityType` plan variants, and execution-resource snapshot persistence.
- **Frontend:**
  - `TodayPage.tsx` separates `planTasks` and has `groupPlanTasks`, but only queries `scheduledDate: logicalToday` and lacks a dedicated **Active Plan Sessions** panel for open sessions across dates.
  - **Missing:** `src/features/plans/` (library, editor, enrollment controls, active `PlanSessionPanel`, session history), `plan-queries.ts`, and UI store state.

---

## 2. Existing Schema Assessment & Migration Audit

### 2.1 Existing Tables Assessment
- **`plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`:** Sufficient as defined in `0003_plans.sql` for template CRUD, M7 relationships (`area_id`, `project_id`, `goal_id`), and enrollment lifecycle (`active`, `paused`, `completed`, `abandoned`, one live enrollment per plan).
- **`task_executions` (`0004_tasks_and_recurrence.sql`):** Sufficient for task-level snapshots (`title`, `description`, `priority`, `planned_start`, `planned_end`, `estimated_minutes`, `notes`, `area_id`, `project_id`, `goal_id`, `snapshot_plan_name`, `snapshot_day_number`, `snapshot_phase_title`).
- **Identified Schema Gaps Requiring Migration `0011_plan_execution_snapshots.sql`:**
  1. **Learning Resource Snapshots (`plan_execution_resources`):** Currently `plan_task_resources` is attached only to `plan_tasks`, not `task_executions`. Editing or deleting resources on a template after a session starts would silently alter or erase resources on active and historical sessions. A dedicated `plan_execution_resources` snapshot table is required.
  2. **Session-Level Day/Phase Snapshots & Revisit Kind (`plan_day_sessions`):** `plan_day_sessions` currently stores `plan_day_id` and `day_number`, but not `snapshot_plan_title`, `snapshot_day_title`, `snapshot_phase_title`, `snapshot_phase_order`, or whether the session is a normal `progression` vs. a `revisit`. Adding these columns ensures closed/revisited sessions remain self-describing even if the template is later edited or reordered, and prevents revisit sessions from moving `current_day_number` backwards.
  3. **Preservation of Existing M1–M7 Data:** Migration `0011` only adds one new table (`plan_execution_resources`) and nullable/defaulted columns on `plan_day_sessions`. All existing M1–M7 tables, triggers, indexes, and rows remain untouched.

---

## 3. Final Product Decisions (Q1–Q8)

- **Q1 — Plan Day vs. Calendar Day:** A plan day is a curriculum unit, not a calendar day. When a session opens, generated `task_executions` receive `scheduled_date = session.opened_date` (`logicalToday` at session start). Plans never auto-advance when calendar dates pass.
- **Q2 — Unfinished Tasks on Session Close:** Unfinished tasks remain associated with their original session, are never automatically cancelled, and are never silently transferred to the next session. Closing a session preserves their status by default, with an explicit opt-in checkbox (`cancel_unfinished: false` by default) to cancel remaining unfinished tasks during closure.
- **Q3 — Skip, Repeat, and Revisit:**
  - **Normal close & sequential advance:** Closing a `progression` session advances `enrollment.current_day_number` to the next active day if a higher day exists. When closing the **final** progression day, `enrollment.current_day_number` remains on that final day and the enrollment remains `active` (with no active session) until the user explicitly invokes `complete_enrollment` ("Complete Plan").
  - **Jump forward (`jump_to_plan_day`):** Intentionally skips intermediate days (`target_day_number > current_day_number`) and updates `enrollment.current_day_number = target_day_number` when no active session exists.
  - **Revisit (`revisit_plan_day`):** Creates a **new** `plan_day_sessions` row (`session_kind = 'revisit'`) for an earlier day (`target_day_number < current_day_number`) without moving `enrollment.current_day_number` backwards.
  - **Repeat (`repeat_current_day`):** Creates another **new** `plan_day_sessions` row (`session_kind = 'revisit'`) for `current_day_number` after its previous session is `closed` (for example, repeating the final day before calling `complete_enrollment`, or repeating the current day without advancing).
  - All three actions require `enrollment.status = 'active'` and no active session, never reactivate or overwrite closed historical sessions, and preserve all prior execution history.
- **Q4 — Template Edits and Snapshots:** Template edits (`plans`, `plan_days`, `plan_tasks`, `plan_task_resources`) apply only to future unstarted sessions. Active and closed sessions retain their snapshots untouched.
- **Q5 — Enrollable Plan Status:** Only `ready` plans with at least one active `plan_day` can be newly enrolled. `draft` and `archived` plans cannot receive new enrollments, while existing historical enrollments on archived plans remain accessible.
- **Q6 — Day Ordering:** Explicit atomic `reorder_plan_days(plan_id, ordered_day_ids)` updates `day_number` to `1..N` using a two-phase update inside a single SQLite transaction to avoid transient `ux_plan_days_plan_day_number` collisions, without mutating historical `plan_day_sessions` or `task_executions` snapshots.
- **Q7 — Multiple Active Plans on Today:** `TodayPage` renders a dedicated **Active Plan Sessions** panel with one card per active session (plan title, current day & phase, progress, session tasks, timer controls, expandable resources, and Close/Advance action), keeping plan tasks distinct from ordinary manual and recurring tasks.
- **Q8 — Plan Archive and Deletion:** Archiving prevents new enrollments while allowing existing live (`active`/`paused`) enrollments to pause, continue, complete, or abandon. Soft-deleting a plan rejects if any `active` or `paused` enrollment exists; users must complete or abandon live enrollments first, and historical records remain accessible.

---

## 4. Snapshot Model & Historical Curriculum Preservation

### 4.1 Complete Snapshot Contents on Session Start
When `start_plan_day_session` runs inside a single transaction, it copies:
1. **Onto `plan_day_sessions`:** `plan_id`, `enrollment_id`, `plan_day_id`, `day_number`, `session_kind` (`'progression' | 'revisit'`), `opened_date` (`logicalToday`), `snapshot_plan_title`, `snapshot_day_title`, `snapshot_phase_title`, `snapshot_phase_order`.
2. **Onto each `task_executions` (`source = 'plan'`):** `title`, `description`, `priority`, `scheduled_date = opened_date`, `planned_start`, `planned_end`, `estimated_minutes`, `notes`, `rollover_policy = 'never'`, `sort_order`, `plan_task_id`, `plan_day_session_id`, `area_id`, `project_id`, `goal_id` (copied from parent `plans`), `snapshot_plan_name`, `snapshot_day_number`, `snapshot_phase_title`.
3. **Onto `plan_execution_resources`:** For every active `plan_task_resource` of each `plan_task`, copy `task_execution_id`, `source_resource_id`, `title`, `url`, `resource_type`, `notes`, `sort_order`, `created_at`.

### 4.2 Historical Curriculum Preservation Rules
- **Soft deletion vs. hard deletion:** `PlanService` uses **soft deletion (`deleted_at = now_iso`)** exclusively for `plans`, `plan_days`, `plan_tasks`, and `plan_task_resources` — it never issues hard `DELETE FROM` statements on curriculum tables.
- **Verified foreign keys (`0003_plans.sql`, `0004_tasks_and_recurrence.sql`, `0011_plan_execution_snapshots.sql`):**
  - `plan_day_sessions` references `plan_days(id, plan_id)` with `ON DELETE RESTRICT`.
  - `task_executions` references `plan_tasks(id)` with `ON DELETE RESTRICT`.
  - `plan_task_resources` references `plan_tasks(id)` with `ON DELETE RESTRICT`.
  - `plan_execution_resources` references `task_executions(id)` with `ON DELETE RESTRICT` and `plan_task_resources(id)` with `ON DELETE SET NULL`.
- **Independence of historical snapshots:** Soft-deleting a day, task, or resource hides it from future template editing and future session generation while preserving all SQLite foreign-key references. Existing `plan_day_sessions`, `task_executions`, and `plan_execution_resources` snapshots remain complete and readable independently of live templates.
- Editing a template's title, tasks, resources, or day ordering never mutates existing `plan_day_sessions`, `task_executions`, or `plan_execution_resources`.

---

## 5. Enrollment & Session State Machines

### 5.1 Enrollment Lifecycle (`plan_enrollments.status`)
- **`active`** (initial on `enroll_in_plan`):
  - `active -> paused` (`pause_enrollment`, sets `paused_at`): **rejects** if an active `plan_day_session` exists (`AppError::Validation` / `Conflict`); the user must close the active session first. Preserves all historical closed sessions and unfinished task statuses.
  - `active -> completed` (explicit `complete_enrollment` **only** — closing the final progression session never auto-completes the enrollment): **rejects** if an active `plan_day_session` exists; the user must close the active session first. Sets `completed_at` and preserves all historical sessions and unfinished task statuses.
  - `active -> abandoned` (`abandon_enrollment`, sets `abandoned_at`): if an active `plan_day_session` exists, atomically closes it (`status = 'closed'`, `closed_at = now_iso`), stops any active timer on its tasks via `timer_ops::stop_timer_for_task_in_tx`, and preserves unfinished task statuses (never silently cancels tasks). Preserves all historical closed sessions.
  - **Active without an active session (including after closing the final day):** The user can start the next `progression` session (if a higher day exists), repeat the current day (`repeat_current_day`), revisit an earlier day (`revisit_plan_day`), jump forward (`jump_to_plan_day`), pause, abandon, or explicitly call `complete_enrollment` ("Complete Plan").
- **`paused`**:
  - `paused -> active` (`resume_enrollment`, clears `paused_at`): transitions `paused -> active` only; does **not** automatically start a `plan_day_session`.
  - `paused -> abandoned` (`abandon_enrollment`, sets `abandoned_at`): preserves all historical sessions and unfinished task statuses (and closes/stops any active session/timer if present).
- **`completed` / `abandoned`**: Terminal states. A new enrollment for the same plan creates a new `plan_enrollments` row (allowed by `ux_plan_enrollments_one_live_per_plan`). All historical sessions and task statuses remain intact.

### 5.2 Session Lifecycle (`plan_day_sessions.status`)
- **`active`** (at most one per enrollment via `ux_plan_day_sessions_one_active_per_enrollment`):
  - Requires `enrollment.status = 'active'` and no existing active session for that enrollment.
  - Created via:
    - `start_plan_day_session`: opens a `progression` session for `enrollment.current_day_number` (rejected if a `progression` session for that exact `current_day_number` was already closed — use `repeat_current_day` instead).
    - `jump_to_plan_day(target_day_number)`: validates `target_day_number > enrollment.current_day_number` and target active day exists; updates `enrollment.current_day_number = target_day_number` and opens a `progression` session.
    - `revisit_plan_day(target_day_number)`: validates `target_day_number < enrollment.current_day_number` and target active day exists; creates a `revisit` session without changing `enrollment.current_day_number`.
    - `repeat_current_day`: validates `enrollment.current_day_number` has at least one prior `closed` session; creates a new `revisit` session for `enrollment.current_day_number` without changing `enrollment.current_day_number`.
  - `active -> closed` (`close_plan_day_session(session_id, cancel_unfinished, notes?)`):
    - Stops any active timer on tasks in this session via `timer_ops::stop_timer_for_task_in_tx`.
    - If `cancel_unfinished == true`, transitions `todo`/`in_progress` tasks in this session to `cancelled` (with `cancelled_at` and `TaskEvent`). Otherwise preserves their status.
    - Sets `status = 'closed'`, `closed_at = now_iso`.
    - If `session_kind == 'progression'`: advances `enrollment.current_day_number` to the next active day if a higher day exists; if closing the final day, leaves `enrollment.current_day_number` on that final day and leaves `enrollment.status = 'active'` until explicit `complete_enrollment`.
    - If `session_kind == 'revisit'`: leaves `enrollment.current_day_number` unchanged.
- **`closed`**: Immutable historical record. Never reopened or overwritten.

---

## 6. Architecture, Service Responsibilities & Transaction Rules

- **Layering:** `commands/plans.rs` (thin IPC) → `application/plan_service.rs` (`Database::transaction`, `Clock`, `UuidGenerator`, `timer_ops`, `activity_repo`, `validate_relationship_targets`) → `domain/plan.rs` (pure validation & state transitions) → `infrastructure/sqlite_repos/plan_repo.rs` (parameterized SQL).
- **Transactions & Concurrency:**
  - Capture `Clock::now_utc_iso()` and `ClockConfig::logical_today()` inside `Database::transaction`.
  - Enforce `expected_version` optimistic concurrency on `plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`, and `plan_day_sessions`.
  - Use `timer_ops::stop_timer_for_task_in_tx` inside the same transaction for task completion/cancellation, `close_plan_day_session`, and `abandon_enrollment` (when closing an active session) — never nested transactions. (`pause_enrollment` and `complete_enrollment` reject while an active session exists.)
  - Record `ActivityEvent` rows (`Plan`, `PlanEnrollment`, `PlanDaySession`) in `activity_events` inside the same transaction.
  - Emit `DataChanged` (`["plans"]`, plus `"tasks"` / `"timer"` when executions or timers change) only after transaction commit.

---

## 7. Database Migration Requirements (`0011_plan_execution_snapshots.sql`)

Register `0011_plan_execution_snapshots.sql` in `src-tauri/src/infrastructure/migrations.rs`:

1. Create `plan_execution_resources`:
   - `id TEXT PRIMARY KEY`
   - `task_execution_id TEXT NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT`
   - `source_resource_id TEXT REFERENCES plan_task_resources(id) ON DELETE SET NULL`
   - `title TEXT NOT NULL CHECK (length(trim(title)) > 0)`
   - `url TEXT NOT NULL CHECK (length(trim(url)) > 0)`
   - `resource_type TEXT NOT NULL DEFAULT 'link' CHECK (resource_type IN ('link', 'video', 'article', 'doc', 'book', 'exercise', 'other'))`
   - `notes TEXT`
   - `sort_order INTEGER NOT NULL DEFAULT 0`
   - `created_at TEXT NOT NULL`
   - Index `idx_plan_execution_resources_exec_sort ON plan_execution_resources(task_execution_id, sort_order)`.
2. Alter `plan_day_sessions` to add:
   - `session_kind TEXT NOT NULL DEFAULT 'progression' CHECK (session_kind IN ('progression', 'revisit'))`
   - `snapshot_plan_title TEXT`
   - `snapshot_day_title TEXT`
   - `snapshot_phase_title TEXT`
   - `snapshot_phase_order INTEGER`

---

## 8. Four Implementation Phases (One M8 Milestone)

### Phase 1 — Curriculum Backend
- `domain/plan.rs`, `infrastructure/sqlite_repos/plan_repo.rs`, `application/plan_service.rs`, `commands/plans.rs`, `ActivityEntityType::Plan`, `0011_plan_execution_snapshots.sql`.
- CRUD, soft-delete/restore, optimistic concurrency, atomic two-phase `reorder_plan_days`, `reorder_plan_tasks`, `reorder_plan_task_resources`, M7 `area_id`/`project_id`/`goal_id` validation, and generated `bindings.ts` + `query-keys.ts` (`plans`, `DataChanged`).

### Phase 2 — Curriculum Management UI
- `src/features/plans/plan-queries.ts`, `PlansPage.tsx`, `PlanFormModal.tsx` (with `RelationshipPickers`), `PlanEditorView.tsx` (phases, ordered days, tasks, ordered learning resources, delete confirmations, status controls `draft`/`ready`/`archived`), `ui-store.ts` modal exclusivity, `App.tsx` `"plans"` route.

### Phase 3 — Enrollment & Execution Backend
- `enroll_in_plan`, `pause_enrollment`, `resume_enrollment`, `abandon_enrollment`, `complete_enrollment`.
- `start_plan_day_session`, `jump_to_plan_day`, `revisit_plan_day`, `repeat_current_day`, `close_plan_day_session` (with `cancel_unfinished` opt-in), `list_active_plan_sessions`, `list_plan_enrollments`, `get_plan_session_detail` (including `plan_execution_resources`), `ActivityEntityType::{PlanEnrollment, PlanDaySession}`, `timer_ops::stop_timer_for_task_in_tx` integration.

### Phase 4 — Execution UI & Today Integration
- Enrollment controls & progress display on `PlansPage` / `PlanDetailDrawer` (including completed/historical session inspection).
- `PlanSessionPanel.tsx`: active session cards with plan title, day & phase, progress, task completion & timer controls, expandable `plan_execution_resources`, unfinished task visibility, and Close/Advance (with optional "Cancel unfinished tasks" toggle) + Revisit/Jump controls.
- `TodayPage.tsx`: **Active Plan Sessions** panel rendering one card per active session, keeping plan tasks distinct from ordinary Today tasks.

---

## 9. End-to-End Acceptance Journeys

M8 passes acceptance only when all 7 journeys work end-to-end across Rust and React:
1. **Journey 1 — Create & Organize:** Create draft plan → link Area/Project → add phases & days → add tasks & multiple resources → reorder days/tasks/resources → mark `ready`.
2. **Journey 2 — Enroll & Execute:** Enroll in ready plan → start Day 1 → generate task & resource snapshots → complete tasks & run timer → close session → advance to Day 2 → close final day → verify enrollment remains `active` until explicit `complete_enrollment`.
3. **Journey 3 — Preserve Unfinished Work:** Start multi-task session → complete subset → close without cancelling → verify unfinished tasks stay in closed session & inspect historical session details.
4. **Journey 4 — Skip, Revisit & Repeat:** Complete Day 1 & advance to Day 2 → revisit Day 1 (new `revisit` session, original Day 1 session unchanged, progression stays on Day 2) → repeat current day after closing or jump forward to a later day while preserving all closed sessions.
5. **Journey 5 — Template Changes After Enrollment:** Enroll & start session → edit template title, tasks, and resources → verify active & closed sessions retain original snapshots → verify future session uses updated template.
6. **Journey 6 — Multiple Concurrent Plans:** Enroll in two plans → start sessions in both → verify both appear on Today → verify global single-timer exclusivity & independent progression.
7. **Journey 7 — Lifecycle & Deletion:** Archive plan with live enrollment (new enrollment rejected, existing continues) → verify `pause_enrollment` and `complete_enrollment` reject while a session is active → close session, pause & resume (verifying resume does not auto-start a session), or abandon an active session (verifying session closes and timer stops atomically while unfinished tasks remain preserved) → reject plan delete while live enrollment exists → abandon or complete enrollment → delete plan → historical records remain accessible.

---

## 10. Testing & Verification Strategy

- **During Implementation:** Focused `cargo test` after Phases 1 & 3; focused Vitest tests after Phases 2 & 4.
- **Final Comprehensive Verification (All 4 Phases Together):**
  - `cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`
  - `pnpm test && pnpm build && git diff --check`
  - Explicit verification of: migration 0011 upgrade & fresh init, snapshot & resource isolation, timer auto-stop & exclusivity, rollover isolation, Today Active Plan Sessions separation, and all 7 end-to-end journeys, followed by one comprehensive Codex review.

---

## 11. Risks, Dependencies & Implementation Order

- **Risks:** Day `day_number` renumbering collisions (mitigated by two-phase offset inside transaction); resource snapshot omissions (mitigated by `plan_execution_resources` in migration `0011`); accidental timer deadlocks (mitigated by using `timer_ops::stop_timer_for_task_in_tx` inside existing `Database::transaction`).
- **Recommended Order:** Approve `docs/M8_PLAN.md` → Phase 1 → Phase 2 → Phase 3 → Phase 4 → Final Comprehensive Verification → Single Codex Review → Commit M8.

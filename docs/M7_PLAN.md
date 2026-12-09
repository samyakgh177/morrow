# Morrow M7 — Areas, Goals, Milestones & Projects Implementation Plan

**Status:** Proposed (Awaiting Decision Approval)  
**Scope:** Milestone 7 (`areas`, `goals`, `milestones`, `projects`, `goal_projects`, and contextual relationship pickers)

---

## 1. Current-State Audit

### What Already Exists
- **Database Schema (`0002_organization.sql`):**
  - All five M7 tables are already created and indexed: `areas`, `goals`, `milestones`, `projects`, and `goal_projects` (`PRIMARY KEY (goal_id, project_id)` + `idx_goal_projects_project`).
  - Downstream foreign keys (`area_id`, `project_id`, `goal_id`) already exist on `task_executions`, `recurring_tasks`, `habits`, `calendar_events`, and `notes`.
- **IPC Events & Navigation:**
  - `DataDomain::Areas`, `DataDomain::Goals`, `DataDomain::Milestones`, and `DataDomain::Projects` already exist in `src-tauri/src/commands/events.rs`.
  - `NAV_ITEMS` (`src/app/navigation/nav-items.ts`) already defines routes `"areas"`, `"goals"`, and `"projects"` under the `"Organize"` section; `src/App.tsx` currently renders `ModulePlaceholder` for all three.
- **Partial Relationship Support:**
  - `Habit`, `CalendarEvent`, and `Note` already expose `areaId`, `projectId`, and `goalId` on both Create and Update inputs.
  - `CreateRecurringTaskInput` already includes `areaId`, `projectId`, `goalId`, while `UpdateRecurringSeriesInput` does not yet expose them.
  - `TaskExecution` stores `areaId`, `projectId`, `goalId` in the entity and repository, while `CreateTaskInput` and `UpdateTaskInput` do not yet expose them.
  - Existing frontend forms (`HabitFormModal`, `EventFormModal`, `RecurringSeriesFormModal`, `TaskCreateForm`, `Note` editor) currently pass `null` or omit relationship pickers.

### What Is Missing
- **Backend:** Domain types/validation, SQLite repositories, application services (`AreaService`, `GoalService`, `MilestoneService`, `ProjectService`), atomic `activity_events` recording, Tauri commands, and generated TypeScript bindings for Areas, Goals, Milestones, Projects, and `goal_projects`.
- **Frontend:** Query keys (`queryKeys.areas`, `goals`, `milestones`, `projects`), TanStack Query hooks, dedicated `AreasPage`, `GoalsPage` (with Milestones + derived progress), and `ProjectsPage` (with `goal_projects` linking), contextual Notes access from Areas/Goals/Projects, and relationship pickers in Tasks, Recurring Tasks, Habits, Calendar Events, and Notes.

---

## 2. Product Behavior & UX Decisions (Confirmed)

1. **Goal `project_based` Progress Calculation Rule:**
   - **Confirmed:** When `progress_type = 'project_based'`, derive progress percentage from linked projects in `goal_projects` as `completed_projects / eligible_linked_projects`, excluding soft-deleted and `archived` projects from the denominator (including `planned`, `active`, `on_hold`, and `completed` projects; 0% when 0 eligible projects exist).
2. **Goal `milestones` Progress Calculation Rule:**
   - **Confirmed:** When `progress_type = 'milestones'`, derive progress from non-deleted milestones belonging to the goal, excluding `cancelled` milestones from the denominator: `done_count / (total - cancelled_count)` (0% if all are cancelled or none exist).
3. **Goal `numeric` & `manual` Progress Calculation Rules:**
   - **Confirmed (`numeric`):** `(current_value / target_value) × 100`, capped at 100% (`0` → `0%`, `target_value` → `100%`, values above `target_value` → `100%`), preserving validation requiring `target_value > 0` and `current_value >= 0`.
   - **Confirmed (`manual`):** User-controlled percentage clamped to `0..=100` (`0` → `0%`, `100` → `100%`).
3. **Auto-Completing vs. Manual Goal Status:**
   - **Confirmed:** Keep `goals.status` (`not_started`, `active`, `completed`, `paused`, `abandoned`) explicitly user-controlled rather than auto-completing a goal when derived progress reaches 100%, so users can add/reopen milestones or projects intentionally.
4. **Relationship Picker Scope Across Existing Modules:**
   - **Confirmed:** Add compact, optional Area / Project / Goal selectors to:
     - **Tasks:** Task edit/detail drawer or row edit (and optional selector in task creation).
     - **Recurring Tasks:** `RecurringSeriesFormModal` (series-level `areaId`, `projectId`, `goalId`).
     - **Habits:** `HabitFormModal` (`areaId`, `projectId`, `goalId`).
     - **Calendar Events:** `EventFormModal` (`areaId`, `projectId`, `goalId`).
     - **Notes:** `NotesPage` metadata/editor + contextual "Notes" panel inside Area, Goal, and Project detail views (fulfilling `D-020`).
5. **Activity History (`activity_events`):**
   - **Confirmed:** Add `ActivityEntityType::Area`, `Goal`, `Milestone`, and `Project` in `domain/activity.rs` (no DB migration needed; `activity_events.entity_type` has no enum CHECK constraint) and record lifecycle events atomically (`created`, `updated`, `archived`/`paused`/`completed`, `deleted`, `restored`, `linked_project`, `unlinked_project`).

---

## 3. Proposed Navigation & Page Structure

- **Sidebar Routes (existing `NAV_ITEMS` in `Organize`):**
  - **Areas (`/areas` -> `AreasPage.tsx`):** Ordered list/cards of Areas with color/icon badge, description, active/archived filter, show-deleted toggle, create/edit modal, archive/restore/delete actions, and a detail drawer showing linked Goals, Projects, and contextual Notes.
  - **Goals (`/goals` -> `GoalsPage.tsx`):** Filterable by status and Area; displays progress bar/summary according to `progress_type` (`milestones`, `project_based`, `numeric`, `manual`), target date, and linked Area. Clicking a Goal opens `GoalDetailDrawer` with Milestone checklist/reordering/CRUD, linked Projects (`goal_projects` picker), numeric/manual progress update, activity history, and contextual Notes.
  - **Projects (`/projects` -> `ProjectsPage.tsx`):** Filterable by status (`planned`, `active`, `on_hold`, `completed`, `archived`), priority, and Area. Clicking a Project opens `ProjectDetailDrawer` with linked Goals (`goal_projects`), linked Tasks/Notes summary, lifecycle actions, and activity history.

---

## 4. Entity Relationships & Lifecycle Behavior

- **Areas (`active` | `archived` + `deleted_at`):**
  - Archiving (`status = 'archived'`) or soft-deleting (`deleted_at`) an Area preserves all linked Goals, Projects, Tasks, Habits, Events, and Notes.
  - Hard deletion is not exposed in the UI; DB `ON DELETE SET NULL` acts as a safety net.
- **Goals (`not_started` | `active` | `completed` | `paused` | `abandoned` + `deleted_at`):**
  - Transitioning to `completed` sets `completed_at = now_utc`; transitioning out clears `completed_at`.
  - Soft-deleting a Goal preserves its Milestones and `goal_projects` rows for restoration.
  - `milestones` FK uses `ON DELETE RESTRICT` in SQLite; soft deletion avoids cascade loss.
- **Milestones (`todo` | `in_progress` | `done` | `cancelled` + `deleted_at`):**
  - Ordered by `sort_order` within a Goal; `done` sets `completed_at`, reopening clears it.
  - Soft-deleting/restoring a Milestone recalculates `milestones`-mode Goal progress immediately.
- **Projects (`planned` | `active` | `on_hold` | `completed` | `archived` + `deleted_at`):**
  - Can exist with `area_id = NULL` and zero linked Goals.
  - `completed` sets `completed_at`; other statuses clear `completed_at`.
- **Goal-Project Links (`goal_projects`):**
  - Idempotent `link_goal_project(goal_id, project_id)` and `unlink_goal_project(goal_id, project_id)`, validating both entities exist and are non-deleted before linking.
- **Downstream Links (`area_id`, `project_id`, `goal_id`):**
  - Remain optional (`NULL` by default) on Tasks, Recurring Tasks, Habits, Calendar Events, and Notes. Updating or clearing a link validates that the referenced entity exists and is not soft-deleted.

---

## 5. Backend & Frontend Implementation Requirements

### Backend (Rust)
- **Domain (`src-tauri/src/domain/`):**
  - New `organization.rs` (or `area.rs`, `goal.rs`, `project.rs` — single cohesive `organization.rs` or per-entity modules matching existing flat `domain/` style): structs, enums, `Create*Input`, `Update*Input` (using `deserialize_patch_field` for nullable patches), `GoalProgressSummary`, pure validation (`trim`, `target_date >= start_date`, `target_value > 0`, `current_value >= 0`, `manual` 0..=100), and pure `compute_goal_progress`.
  - Extend `CreateTaskInput`, `UpdateTaskInput`, and `UpdateRecurringSeriesInput` with `area_id`, `project_id`, `goal_id` (validating non-deleted targets).
  - Add `ActivityEntityType::{Area, Goal, Milestone, Project}` in `domain/activity.rs`.
- **Infrastructure (`src-tauri/src/infrastructure/sqlite_repos/`):**
  - `organization_repo.rs` (or per-entity repos): parameterized SQL, `deleted_at IS NULL` filtering, explicit `version = version + 1` optimistic concurrency, `goal_projects` junction queries.
- **Application (`src-tauri/src/application/`):**
  - `organization_service.rs` (exposing `AreaService`, `GoalService`, `MilestoneService`, `ProjectService` or cohesive `OrganizationService` methods) using `Database::transaction`, single clock capture per transaction, and atomic `activity_events` inserts.
- **Commands (`src-tauri/src/commands/organization.rs`) & `lib.rs`:**
  - Thin async Tauri commands emitting `DataChanged` with `DataDomain::{Areas, Goals, Milestones, Projects}`.
  - Regenerate `src/lib/bindings.ts` via `export_typescript_bindings`.

### Frontend (React + TypeScript)
- **Query Keys (`src/lib/query-keys.ts`):** Add `areas`, `goals`, `milestones`, `projects` roots and map them in `queryRootsForDomain`.
- **Queries & Mutations (`src/features/organization/organization-queries.ts`):** TanStack Query hooks invalidating affected organization roots (and `goals` when milestones or `goal_projects` change).
- **Modal Exclusivity (`src/stores/ui-store.ts`):** Register organization modals/drawers in `hasOtherModalOpen` so `Cmd/Ctrl+K` Quick Capture stays suppressed while dialogs/drawers are open; reuse `useModalFocusTrap` for keyboard accessibility.
- **Shared Relationship Pickers (`src/features/organization/RelationshipPickers.tsx`):** Reusable accessible `<select>` controls for Area, Project, and Goal (showing active non-deleted items, plus preserving any currently linked archived/deleted label if needed) for Tasks, Recurring Series, Habits, Calendar Events, and Notes.
- **UI States:** Explicit loading, empty, error + Retry, and destructive-action confirmation states across all M7 pages and drawers.

---

## 6. Required Schema Changes

- **None.** `src-tauri/migrations/0002_organization.sql` already defines `areas`, `goals`, `milestones`, `projects`, `goal_projects`, and all required indexes and foreign keys. `activity_events` accepts new `entity_type` strings without schema changes.

---

## 7. Test Strategy

- **Rust Unit Tests (`cargo test --lib`):**
  - Validation of titles/names, date ranges (`target_date >= start_date`), numeric/manual bounds, status transitions (`completed_at` set/clear), and pure `compute_goal_progress` across all 4 modes (`milestones`, `project_based`, `numeric`, `manual`) including cancelled milestones, archived/deleted projects, and zero denominators.
- **Rust Integration Tests (`src-tauri/tests/organization_backend.rs`):**
  - CRUD, optimistic concurrency (`expected_version`), archival, soft-delete/restore, and atomic `activity_events` rollback.
  - `goal_projects` idempotent linking/unlinking and `project_based` progress derivation.
  - Task, Recurring Task, Habit, Calendar Event, and Note linking validation (rejecting missing/soft-deleted targets) and `ON DELETE` / archival history preservation.
- **Frontend Tests (Vitest + Testing Library):**
  - `OrganizationFlow.test.tsx`: Areas CRUD/archive/restore, Goals CRUD + all 4 progress modes + Milestones CRUD/reorder, Projects CRUD + `goal_projects` linking, contextual Notes, loading/empty/error+Retry, and modal focus trapping / `Cmd+K` suppression.
  - Existing module test updates verifying relationship pickers in Tasks, Recurring Series, Habits, Calendar Events, and Notes.

---

## 8. Implementation Gates & Acceptance Criteria

### Gate 7A — Organization Backend (Areas, Goals, Milestones, Projects, `goal_projects`)
- **Scope:** Domain types & pure goal-progress calculation, SQLite repos, application services, Tauri commands, generated TypeScript bindings, `DataDomain` invalidation mapping, and Rust unit + integration tests.
- **Acceptance Criteria:**
  1. Full CRUD, archival/lifecycle transitions, optimistic concurrency, soft-delete/restore, and atomic `activity_events` work for Areas, Goals, Milestones, and Projects.
  2. All 4 goal progress modes derive accurately and deterministically in Rust.
  3. `goal_projects` linking/unlinking is idempotent and transactional.
  4. `CreateTaskInput`, `UpdateTaskInput`, and `UpdateRecurringSeriesInput` support validated `areaId`, `projectId`, `goalId`.

### Gate 7B — Areas, Goals, Milestones & Projects UI
- **Scope:** `queryKeys`, `organization-queries.ts`, `AreasPage.tsx`, `GoalsPage.tsx` + `GoalDetailDrawer.tsx` (Milestones + progress + linked Projects + contextual Notes), `ProjectsPage.tsx` + `ProjectDetailDrawer.tsx` (linked Goals + contextual Notes), `App.tsx` routing, `ui-store.ts` modal exclusivity, and `OrganizationFlow.test.tsx`.
- **Acceptance Criteria:**
  1. Users can manage Areas, Goals, Milestones, and Projects end-to-end with keyboard-accessible modals/drawers.
  2. Goal progress updates immediately when Milestones, `goal_projects`, or numeric/manual values change.
  3. Loading, empty, error/Retry, and delete-confirmation states work cleanly without `Cmd+K` conflicts.

### Gate 7C — Cross-Module Relationship Pickers & Contextual Integration
- **Scope:** Reusable `RelationshipPickers.tsx`, wiring optional Area/Project/Goal pickers into Tasks, Recurring Series, Habits, Calendar Events, and Notes, plus frontend tests across those modules.
- **Acceptance Criteria:**
  1. Tasks, Recurring Tasks, Habits, Calendar Events, and Notes can be optionally linked to and unlinked from Areas, Projects, and Goals.
  2. Existing workflows without links remain uncluttered (`NULL` by default) and backward-compatible.
  3. Contextual views in Areas, Goals, and Projects reflect linked items accurately.

---

## 9. Dependencies & Implementation Order

1. **No new npm or Cargo dependencies required.** All UI primitives (Tailwind, Lucide, TanStack Query, React, `useModalFocusTrap`) and Rust crates (`rusqlite`, `chrono`, `serde`, `specta`, `thiserror`) are already approved and installed.
2. **Order:** Approve §2 decisions → **Gate 7A** (Backend + bindings) → **Gate 7B** (Dedicated Areas/Goals/Projects UI) → **Gate 7C** (Cross-module relationship pickers).

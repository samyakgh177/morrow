# Database Design — Morrow (Initial Planning Document)

> [!IMPORTANT]
> **Schema Review & Approval Gate**  
> This document is an **initial relational planning model**, NOT a finalized schema.  
> **No SQL migrations may be written or executed** until this relational model (including the unresolved entity gaps listed in Section 6) has been reviewed and approved by the project owner.

---

## 1. Design Philosophy & Conventions

- **Engine:** Single local SQLite database configured with `PRAGMA foreign_keys = ON` and `PRAGMA journal_mode = WAL`.
- **Ownership:** Rust (`rusqlite` + `rusqlite_migration`) owns all database connections, queries, and migrations.
- **Identifiers:** Application-generated UUIDv7 stored as `TEXT` primary keys.
- **Temporal Standards:**
  - Instants (`created_at`, `updated_at`, `deleted_at`, `completed_at`, `start_at`, `end_at`, `occurred_at`): UTC ISO-8601 strings with milliseconds.
  - Calendar dates (`scheduled_date`, `original_date`, `log_date`, `start_date`, `target_date`): Local `YYYY-MM-DD` strings.
  - Wall-clock times (`planned_start`, `planned_end`, `reminder_time`): Local `HH:MM` strings.
- **Booleans & Enums:** Booleans stored as `INTEGER` (`CHECK(col IN (0, 1))`); enums stored as `TEXT` with explicit `CHECK` constraints.
- **History & Soft Deletion:** User-facing definitions and logs use `deleted_at` (soft delete) and `RESTRICT` / `SET NULL` foreign keys so deleting or archiving a definition never wipes historical executions, habit logs, or time logs.
- **Optimistic/Sync Readiness:** Mutable tables carry `version INTEGER NOT NULL DEFAULT 1` and `updated_at`. Append-only audit tables are immutable.

---

## 2. Logical Entity Map

The relational model separates **definitions** (templates/rules/goals), **occurrences/logs** (what actually happened on a date), **time logs**, and **audit events**.

```text
Areas ──┬──► Goals ──► Milestones
        │      ▲
        │      │ (many-to-many: goal_projects)
        │      ▼
        ├──► Projects ◄──┐
        │                │
        ├──► Plans ──► Plan Days ──► Plan Tasks ──► Plan Task Resources
        │      │                         │
        │      ▼                         ▼
        │    Plan Enrollments ──► Plan Day Sessions ──► Task Executions ──► Task Time Logs
        │                                                   ▲     │
        ├──► Recurring Tasks ──► Recurrence Rules ──────────┘     └──► Task Events
        │
        ├──► Habits ──► Habit Logs
        │
        └──► Calendar Events

Inbox Items (polymorphic conversion tracking)
Daily Reviews
Activity Events (cross-domain audit log)
App Settings / Sync Outbox & Metadata (sync tables unused in MVP)
```

---

## 3. Planned Table Inventory

| Group | Table Name | Role | Status in Draft Spec |
|---|---|---|---|
| **System** | `app_settings` | User preferences, day-start boundary, device ID | Referenced; columns need formal definition |
| **Organization** | `areas` | Ongoing areas of life | Drafted |
| | `goals` | Desired outcomes & progress targets | Drafted (progress type needs confirmation) |
| | `milestones` | Ordered goal checkpoints | Drafted |
| | `projects` | Collections of related work | Drafted |
| | `goal_projects` | Many-to-many goal/project links | Drafted |
| **Plans** | `plans` | Learning plan definitions | Referenced; columns need formal definition |
| | `plan_days` | Ordered days & phases within a plan | Referenced; columns need formal definition |
| | `plan_tasks` | Template tasks inside a plan day | Referenced; columns need formal definition |
| | `plan_task_resources` | Multiple URLs/resources per plan task | Referenced; columns need formal definition |
| | `plan_enrollments` | User activation/progression state per plan | Referenced; columns need formal definition |
| | `plan_day_sessions` | Individual execution session of a plan day | Referenced; columns need formal definition |
| **Tasks & Time** | `task_executions` | Concrete task occurrences (manual, plan, recurring) | Partially drafted (base + snapshot columns needed) |
| | `recurring_tasks` | Reusable recurring task definitions | Drafted |
| | `recurrence_rules` | Frequency & schedule config (`1:1` with series) | Drafted |
| | `task_time_logs` | Start/stop timer intervals & manual entries | Referenced; columns need formal definition |
| | `task_events` | Immutable task-level audit events | Partially drafted |
| **Habits** | `habits` | Habit definitions & frequency targets | Drafted |
| | `habit_logs` | Date-stamped habit activity entries | Drafted |
| **Calendar & Inbox** | `calendar_events` | Standalone time-bound or all-day events | Drafted |
| | `inbox_items` | Quick Capture records & conversion references | Drafted |
| **Review & Audit** | `daily_reviews` | Daily reflection prompts & notes | Referenced; columns need formal definition |
| | `activity_events` | Cross-domain immutable audit log | Drafted |
| **Sync (Reserved)** | `sync_outbox` | Reserved placeholder (unused in MVP) | Referenced; columns need formal definition |
| | `sync_metadata` | Reserved placeholder (unused in MVP) | Referenced; columns need formal definition |

---

## 4. Key Integrity Constraints & Partial Unique Indexes

When the schema is finalized, SQLite constraints and partial unique indexes must enforce these invariants at the database level:

1. **Task source exclusivity (`task_executions`):**
   - `source = 'manual'` → `plan_task_id IS NULL`, `plan_day_session_id IS NULL`, `recurring_task_id IS NULL`.
   - `source = 'plan'` → `plan_task_id IS NOT NULL`, `plan_day_session_id IS NOT NULL`, `recurring_task_id IS NULL`.
   - `source = 'recurring'` → `recurring_task_id IS NOT NULL`, `plan_task_id IS NULL`, `plan_day_session_id IS NULL`.
2. **One global running timer (`task_time_logs`):**
   - Partial unique index on open timer rows (e.g., `WHERE end_at IS NULL AND deleted_at IS NULL`) so concurrent timer starts cannot both succeed.
3. **No duplicate recurring occurrences (`task_executions`):**
   - Partial unique index on `(recurring_task_id, original_date)` (or `scheduled_date` — see Section 6) where `recurring_task_id IS NOT NULL AND deleted_at IS NULL`.
4. **Plan progression uniqueness:**
   - Partial unique index enforcing at most one live/active enrollment per plan (or per enrollment lifecycle rule).
   - Partial unique index enforcing at most one active `plan_day_session` per enrollment.
5. **Non-contradictory recurrence rules (`recurrence_rules`):**
   - Disallow invalid combinations such as setting both `month_day` and `month_last_day = 1` simultaneously.
6. **Non-overlapping time logs (`task_time_logs`):**
   - Validated in application transaction (`end_at > start_at`, no overlap against any non-deleted log) alongside DB `CHECK` constraints.
7. **Historical preservation:**
   - Use `ON DELETE RESTRICT` or `ON DELETE SET NULL` (never silent `ON DELETE CASCADE`) on historical execution/log foreign keys.

---

## 5. Planned Migration Strategy (Not Yet Created)

Once the complete schema is approved, migrations will be consolidated into clean initial versioned SQL files (e.g., `0001_core.sql` through `0007_seed_settings.sql`), avoiding premature half-schemas.

Every migration must:
- Execute atomically inside a transaction via `rusqlite_migration`.
- Have automated upgrade, constraint, and rollback tests.
- Never be edited after being applied to a released database (new changes must use a new sequential migration).
- Trigger an online backup before running on an existing production database.

---

## 6. Schema Items Requiring Design & Approval Before Implementation

Because the attached reference specification assumed several "existing" tables from a prior concept (`DAYFLOW`), the following must be explicitly specified and approved in a schema review before Milestone 1 migrations are written:

1. **Unspecified Table Definitions:** Complete column lists, constraints, and indexes for:
   - `plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`, `plan_day_sessions`
   - Base columns & plan-snapshot columns of `task_executions`
   - `task_time_logs`, `task_events`
   - `daily_reviews`, `app_settings`, `sync_outbox`, `sync_metadata`
2. **Goal `progress_type` Enum:** Confirm whether `goals.progress_type` should allow `'project_based'` alongside `('milestones', 'numeric', 'manual')`.
3. **Recurring Uniqueness Column:** Confirm whether the partial unique index preventing duplicate recurring occurrences keys on `(recurring_task_id, original_date)` or `(recurring_task_id, scheduled_date)` (since recurring occurrences never roll over, these are normally identical, unless a user explicitly reschedules one occurrence).
4. **Notes Entity:** Confirm whether Inbox-to-Note conversion and Project Notes require a dedicated `notes` table in MVP or should be deferred.
5. **Version Increment Mechanism:** Confirm whether `version` increments are handled explicitly in Rust `UPDATE` statements or via SQLite `AFTER UPDATE` triggers (and ensure triggers do not cause recursive trigger firing).

# Database Design — Morrow (Complete 26-Table Relational Model)

> [!IMPORTANT]
> **Pre-Migration Review Gate**  
> This document defines the complete 26-table relational model (the original 25 planned tables plus `notes`) for final approval before Milestone 1.  
> **No SQL migration files have been created or executed.** Do not write or run migrations until this specification is approved.

---

## 1. Global Conventions & SQLite Pragmas

- **Database Engine:** Single local SQLite database (`rusqlite` bundled).
- **Required Connection Pragmas:**
  - `PRAGMA journal_mode = WAL;` (applied by the serialized writer on initialization)
  - `PRAGMA synchronous = NORMAL;`
  - `PRAGMA foreign_keys = ON;` (enforced on every writer and reader connection)
  - `PRAGMA busy_timeout = 5000;`
  - `PRAGMA query_only = ON;` (enforced on all separate read pool connections)
- **Primary Keys:** Rust-generated UUIDv7 stored as `TEXT`.
- **Timestamps & Dates:**
  - Instants: UTC ISO-8601 (`TEXT`) with millisecond precision (e.g., `2026-12-09T12:19:36.000Z`).
  - Calendar dates: Local `YYYY-MM-DD` (`TEXT`), never converted to UTC timestamps.
  - Wall-clock times: Local `HH:MM` (`TEXT`).
- **Booleans:** `INTEGER` (`0` or `1`) with `CHECK` constraints.
- **Soft Deletion:** User-facing mutable entities carry `deleted_at TEXT` (nullable). Standard queries must filter `deleted_at IS NULL`.
- **History Preservation:** Historical execution, log, and audit tables use `ON DELETE RESTRICT` or `ON DELETE SET NULL`—never silent `ON DELETE CASCADE` from a mutable definition to historical work logs.
- **Versioning:** Mutable tables carry `version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1)`. Updates explicitly increment `version = version + 1` in Rust repository `UPDATE` SQL (**no SQLite `AFTER UPDATE` triggers**).

---

## 2. Database Integrity Resolutions (Gate 0 Review)

1. **Recurring Occurrence Idempotency Across Soft Deletes (`task_executions`):**
   - `ux_task_executions_recurring_origin` is `UNIQUE ON task_executions(recurring_task_id, original_date) WHERE source = 'recurring' AND recurring_task_id IS NOT NULL` (**without** `AND deleted_at IS NULL`).
   - Soft-deleting a generated occurrence keeps the `(recurring_task_id, original_date)` row present so subsequent `generate_recurring_occurrences` runs (`INSERT OR IGNORE`) never regenerate a deleted occurrence; `restore_task` restores the existing row (`deleted_at = NULL`).
   - Likewise, `ux_task_executions_plan_session_task` enforces `UNIQUE ON task_executions(plan_day_session_id, plan_task_id) WHERE source = 'plan' AND plan_day_session_id IS NOT NULL` across active and soft-deleted rows.
   - **Testing requirement:** Integration tests verifying soft-delete prevents re-generation and `restore_task` recovers the exact row.
2. **Absence of Blanket `UNIQUE(habit_id, log_date)` (`habit_logs`):**
   - **Explicit Justification:** `numeric` and `duration` habits support multiple incremental logs on the same `log_date` (e.g., multiple water glasses or meditation sessions), which `HabitService` aggregates into a daily summary. A blanket `UNIQUE(habit_id, log_date)` constraint would break multi-entry logging.
   - **Targeted Guardrails:**
     - DB partial unique index `ux_habit_logs_single_skip_or_rest` enforces at most one active `'skipped'` or `'rest'` log per `(habit_id, log_date) WHERE status IN ('skipped', 'rest') AND deleted_at IS NULL`.
     - Inside serialized `BEGIN IMMEDIATE` transactions, `HabitService` enforces at most one active `'completed'` log per `(habit_id, log_date)` for `boolean` habits and rejects mixing `'completed'` with `'rest'`/`'skipped'` on the same date unless explicitly replaced.
   - **Testing requirement:** Tests proving multiple `numeric`/`duration` entries succeed and aggregate, duplicate `boolean` logs are guarded, and duplicate `rest`/`skipped` rows fail at the index level.
3. **Transactional Overlap Protection for Manual Time Entries (`task_time_logs`):**
   - Because SQLite lacks range-exclusion constraints, overlap prevention is enforced via `BEGIN IMMEDIATE` transactions on the serialized writer (`SqliteUnitOfWork::write`), acquiring the write lock before reading existing logs.
   - Uses half-open `[start_at, end_at)` UTC intervals (`end_at > start_at` for manual logs; `end_at >= start_at` for timer stops) so back-to-back touching entries (e.g., `10:00–10:30`, `10:30–11:00`) are valid.
   - Transaction rejects `TIME_OVERLAP` if any non-deleted log has `start_at < new_end AND (end_at IS NULL OR end_at > new_start)`, alongside `ux_task_time_logs_single_active_timer`.
   - **Testing requirement:** Concurrency and boundary tests covering overlapping manual entries, touching intervals, manual entries overlapping a running timer, and `TIME_IN_FUTURE`.
4. **Cross-Plan Consistency in `plan_day_sessions`:**
   - `plan_enrollments` exposes `UNIQUE (id, plan_id)` and `plan_days` exposes `UNIQUE (id, plan_id)`.
   - `plan_day_sessions` carries `plan_id TEXT NOT NULL` with **two composite foreign keys**:
     - `FOREIGN KEY (enrollment_id, plan_id) REFERENCES plan_enrollments(id, plan_id) ON DELETE RESTRICT`
     - `FOREIGN KEY (plan_day_id, plan_id) REFERENCES plan_days(id, plan_id) ON DELETE RESTRICT`
   - SQLite structurally rejects any session attempting to pair an enrollment from Plan A with a `plan_day` from Plan B.
   - **Testing requirement:** SQLite integration test verifying cross-plan `plan_day_sessions` insertion fails with a foreign-key violation.
5. **Inclusive Semantics for All-Day Calendar Event End Dates (`calendar_events`):**
   - When `all_day = 1`, `start_date` and `end_date` (`YYYY-MM-DD`) are **inclusive** local calendar dates (`[start_date, end_date]`): a single-day event on `2026-12-10` stores `start_date = '2026-12-10'` and `end_date = '2026-12-10'`; a 3-day span Dec 10–12 stores `'2026-12-10'` to `'2026-12-12'`.
   - Calendar date-window queries `[range_start, range_end]` match via `start_date <= range_end AND end_date >= range_start`.
   - Timed events (`all_day = 0`) use half-open UTC intervals `[start_at, end_at)`.
   - **Testing requirement:** Tests covering single-day all-day events, multi-day spans across month/DST boundaries, and day/week/month range queries.

---

## 3. Entity Relationship Summary

```text
app_settings (singleton config + device_id)

areas ──┬──► goals ──► milestones
        │      ▲
        │      │ (goal_projects M:N)
        │      ▼
        ├──► projects ◄───────┐
        │                     │
        ├──► plans ──► plan_days (phase_title, phase_order) ──► plan_tasks ──► plan_task_resources
        │      │          │                                          │
        │      ▼          ▼ (composite plan_id FK)                   ▼
        │    plan_enrollments ──► plan_day_sessions ────────► task_executions ──► task_time_logs
        │                                                            ▲     │
        ├──► recurring_tasks ──► recurrence_rules ───────────────────┘     └──► task_events
        │
        ├──► habits (optional area/goal/project) ──► habit_logs
        │
        ├──► calendar_events (timed UTC [start_at, end_at) OR all-day inclusive [start_date, end_date])
        │
        └──► notes (Markdown; optional area/project/goal/inbox_item)

inbox_items (polymorphic conversion tracking)
daily_reviews (unique per logical review_date)
activity_events (cross-domain immutable audit log)
sync_outbox, sync_metadata (reserved placeholders; unused in MVP)
```

---

## 4. Complete Table Inventory (26 Tables)

| # | Table | Domain | Purpose |
|---|---|---|---|
| 1 | `app_settings` | System | Application configuration & installation `device_id` |
| 2 | `areas` | Organization | Ongoing areas of life |
| 3 | `goals` | Organization | Long-term outcomes & derived progress configuration |
| 4 | `milestones` | Organization | Ordered checkpoints within a goal |
| 5 | `projects` | Organization | Defined collections of work |
| 6 | `goal_projects` | Organization | Many-to-many links between goals and projects |
| 7 | `plans` | Plans | Structured learning plan definitions |
| 8 | `plan_days` | Plans | Ordered plan days with `phase_title` & `phase_order` |
| 9 | `plan_tasks` | Plans | Template tasks inside a plan day |
| 10 | `plan_task_resources` | Plans | Multiple learning resources linked to a plan task |
| 11 | `plan_enrollments` | Plans | Active/paused/completed/abandoned plan progression |
| 12 | `plan_day_sessions` | Plans | Execution session for a specific plan day (composite FK on `plan_id`) |
| 13 | `recurring_tasks` | Recurrence | Reusable recurring task templates |
| 14 | `recurrence_rules` | Recurrence | Authoritative frequency, timezone & schedule bounds |
| 15 | `task_executions` | Tasks | Concrete occurrences (`manual`, `plan`, or `recurring`) |
| 16 | `task_time_logs` | Time | Timer runs & non-overlapping manual time entries |
| 17 | `task_events` | Audit | Immutable task-level audit events |
| 18 | `habits` | Habits | Habit definitions, targets, thresholds & rest days |
| 19 | `habit_logs` | Habits | Daily habit activity, skipped, and rest records |
| 20 | `calendar_events` | Calendar | Standalone timed or inclusive all-day events |
| 21 | `inbox_items` | Inbox | Quick Capture items & conversion tracking |
| 22 | `notes` | Notes | Markdown notes (MVP) linked to Inbox/Areas/Projects/Goals |
| 23 | `daily_reviews` | Review | Daily reflection entries keyed by logical date |
| 24 | `activity_events` | Audit | Cross-domain immutable audit log |
| 25 | `sync_outbox` | Sync (Reserved) | Unused MVP placeholder for future sync |
| 26 | `sync_metadata` | Sync (Reserved) | Unused MVP placeholder for future sync |

---

## 5. Detailed Table Definitions

### 5.1 System

#### 1. `app_settings`
Singleton configuration table (`id = 1`) seeded in the initial migration.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `INTEGER` | `PRIMARY KEY CHECK (id = 1)` | Enforces singleton row |
| `device_id` | `TEXT` | `NOT NULL` | Generated UUID per installation |
| `theme` | `TEXT` | `NOT NULL DEFAULT 'system' CHECK (theme IN ('dark', 'light', 'system'))` | UI theme |
| `time_format` | `TEXT` | `NOT NULL DEFAULT '24h' CHECK (time_format IN ('12h', '24h'))` | Display format |
| `week_starts_on` | `TEXT` | `NOT NULL DEFAULT 'monday' CHECK (week_starts_on IN ('monday', 'sunday', 'saturday'))` | Global & calendar/habit week start |
| `timezone` | `TEXT` | `NOT NULL DEFAULT 'UTC'` | IANA timezone name (initialized to local system TZ on first launch) |
| `day_start_time` | `TEXT` | `NOT NULL DEFAULT '04:00'` | Local `HH:MM` logical-day boundary |
| `default_priority` | `TEXT` | `NOT NULL DEFAULT 'medium' CHECK (default_priority IN ('low', 'medium', 'high', 'urgent'))` | Default manual task priority |
| `default_rollover_policy` | `TEXT` | `NOT NULL DEFAULT 'carry_forward' CHECK (default_rollover_policy IN ('carry_forward', 'ask', 'never'))` | Default manual task rollover |
| `auto_rollover_enabled` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (auto_rollover_enabled IN (0, 1))` | Enable automatic rollover |
| `ask_before_carry_forward` | `INTEGER` | `NOT NULL DEFAULT 0 CHECK (ask_before_carry_forward IN (0, 1))` | Prompt when policy is `ask` |
| `show_completed_tasks` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (show_completed_tasks IN (0, 1))` | Display toggle |
| `show_cancelled_tasks` | `INTEGER` | `NOT NULL DEFAULT 0 CHECK (show_cancelled_tasks IN (0, 1))` | Display toggle |
| `show_missed_in_history` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (show_missed_in_history IN (0, 1))` | Display toggle |
| `today_layout` | `TEXT` | `NOT NULL DEFAULT 'timeline' CHECK (today_layout IN ('timeline', 'grouped_by_plan'))` | Today layout preference |
| `default_missed_policy` | `TEXT` | `NOT NULL DEFAULT 'keep_as_missed' CHECK (default_missed_policy IN ('keep_as_missed', 'skip', 'ask'))` | Default recurrence missed policy |
| `recurrence_horizon_days` | `INTEGER` | `NOT NULL DEFAULT 30 CHECK (recurrence_horizon_days BETWEEN 7 AND 365)` | Rolling generation horizon |
| `default_calendar_view` | `TEXT` | `NOT NULL DEFAULT 'week' CHECK (default_calendar_view IN ('day', 'week', 'month'))` | Initial calendar view |
| `default_event_duration_minutes` | `INTEGER` | `NOT NULL DEFAULT 60 CHECK (default_event_duration_minutes > 0)` | Default event length |
| `auto_backup_enabled` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (auto_backup_enabled IN (0, 1))` | Periodic local online backups |
| `backup_retention_count` | `INTEGER` | `NOT NULL DEFAULT 10 CHECK (backup_retention_count >= 1)` | Number of backups retained |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Explicit Rust update increment |

---

### 5.2 Organization (Areas, Goals, Milestones, Projects)

#### 2. `areas`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `name` | `TEXT` | `NOT NULL CHECK (length(trim(name)) > 0)` | Area name |
| `description` | `TEXT` | `NULL` | Optional description |
| `color` | `TEXT` | `NULL` | Hex/token color |
| `icon` | `TEXT` | `NULL` | Icon key |
| `sort_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Display order |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived'))` | Archival state |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_areas_status_sort ON areas(status, sort_order) WHERE deleted_at IS NULL`.

#### 3. `goals`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Goal title |
| `description` | `TEXT` | `NULL` | Optional description |
| `status` | `TEXT` | `NOT NULL DEFAULT 'not_started' CHECK (status IN ('not_started', 'active', 'completed', 'paused', 'abandoned'))` | Lifecycle status |
| `progress_type` | `TEXT` | `NOT NULL DEFAULT 'milestones' CHECK (progress_type IN ('milestones', 'project_based', 'numeric', 'manual'))` | Authoritative derivation mode |
| `target_value` | `REAL` | `NULL CHECK (target_value IS NULL OR target_value > 0)` | Used when `numeric` |
| `current_value` | `REAL` | `NULL CHECK (current_value IS NULL OR current_value >= 0)` | Used when `numeric` or `manual` (0..100%) |
| `unit` | `TEXT` | `NULL` | Optional unit for `numeric` |
| `start_date` | `TEXT` | `NULL` | Local `YYYY-MM-DD` |
| `target_date` | `TEXT` | `NULL` | Local `YYYY-MM-DD` |
| `completed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `CHECK (target_date IS NULL OR start_date IS NULL OR target_date >= start_date)`.
- **Indexes:** `idx_goals_area_status ON goals(area_id, status) WHERE deleted_at IS NULL`.

#### 4. `milestones`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `goal_id` | `TEXT` | `NOT NULL REFERENCES goals(id) ON DELETE RESTRICT` | Parent goal |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Checkpoint title |
| `description` | `TEXT` | `NULL` | Optional details |
| `status` | `TEXT` | `NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'in_progress', 'done', 'cancelled'))` | Milestone status |
| `target_date` | `TEXT` | `NULL` | Local `YYYY-MM-DD` |
| `completed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `sort_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Order within goal |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_milestones_goal_sort ON milestones(goal_id, sort_order) WHERE deleted_at IS NULL`.

#### 5. `projects`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `name` | `TEXT` | `NOT NULL CHECK (length(trim(name)) > 0)` | Project name |
| `description` | `TEXT` | `NULL` | Optional description |
| `status` | `TEXT` | `NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'active', 'on_hold', 'completed', 'archived'))` | Project status |
| `priority` | `TEXT` | `NOT NULL DEFAULT 'medium' CHECK (priority IN ('low', 'medium', 'high', 'urgent'))` | Priority |
| `start_date` | `TEXT` | `NULL` | Local `YYYY-MM-DD` |
| `target_date` | `TEXT` | `NULL` | Local `YYYY-MM-DD` |
| `completed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `CHECK (target_date IS NULL OR start_date IS NULL OR target_date >= start_date)`.
- **Indexes:** `idx_projects_area_status ON projects(area_id, status) WHERE deleted_at IS NULL`.

#### 6. `goal_projects`
Many-to-many junction table between goals and projects.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `goal_id` | `TEXT` | `NOT NULL REFERENCES goals(id) ON DELETE CASCADE` | Goal FK |
| `project_id` | `TEXT` | `NOT NULL REFERENCES projects(id) ON DELETE CASCADE` | Project FK |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |

- **Primary Key:** `PRIMARY KEY (goal_id, project_id)`.
- **Indexes:** `idx_goal_projects_project ON goal_projects(project_id)`.

---

### 5.3 Structured Learning Plans

#### 7. `plans`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Plan title |
| `description` | `TEXT` | `NULL` | Overview |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `status` | `TEXT` | `NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'ready', 'archived'))` | Only `ready` plans can be activated |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_plans_status ON plans(status) WHERE deleted_at IS NULL`, `idx_plans_project ON plans(project_id) WHERE deleted_at IS NULL`.

#### 8. `plan_days`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `plan_id` | `TEXT` | `NOT NULL REFERENCES plans(id) ON DELETE RESTRICT` | Parent plan |
| `day_number` | `INTEGER` | `NOT NULL CHECK (day_number >= 1)` | 1-based sequential day number |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Day title |
| `description` | `TEXT` | `NULL` | Day summary/notes |
| `phase_title` | `TEXT` | `NULL` | Phase grouping label |
| `phase_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Phase display ordering |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `UNIQUE (id, plan_id)` (supports composite FK validation from `plan_day_sessions`).
- **Partial Unique Index:** `ux_plan_days_plan_day_number UNIQUE ON plan_days(plan_id, day_number) WHERE deleted_at IS NULL`.

#### 9. `plan_tasks`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `plan_day_id` | `TEXT` | `NOT NULL REFERENCES plan_days(id) ON DELETE RESTRICT` | Parent plan day |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Template task title |
| `description` | `TEXT` | `NULL` | Task instructions |
| `priority` | `TEXT` | `NOT NULL DEFAULT 'medium' CHECK (priority IN ('low', 'medium', 'high', 'urgent'))` | Default priority |
| `planned_start` | `TEXT` | `NULL` | Local `HH:MM` |
| `planned_end` | `TEXT` | `NULL` | Local `HH:MM` |
| `estimated_minutes` | `INTEGER` | `NULL CHECK (estimated_minutes IS NULL OR estimated_minutes > 0)` | Duration estimate |
| `notes` | `TEXT` | `NULL` | Template notes |
| `sort_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Task order within day |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_plan_tasks_day_sort ON plan_tasks(plan_day_id, sort_order) WHERE deleted_at IS NULL`.

#### 10. `plan_task_resources`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `plan_task_id` | `TEXT` | `NOT NULL REFERENCES plan_tasks(id) ON DELETE RESTRICT` | Parent template task |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Display label |
| `url` | `TEXT` | `NOT NULL CHECK (length(trim(url)) > 0)` | External URL / reference |
| `resource_type` | `TEXT` | `NOT NULL DEFAULT 'link' CHECK (resource_type IN ('link', 'video', 'article', 'doc', 'book', 'exercise', 'other'))` | Resource category |
| `notes` | `TEXT` | `NULL` | Optional context |
| `sort_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Display order |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_plan_task_resources_task_sort ON plan_task_resources(plan_task_id, sort_order) WHERE deleted_at IS NULL`.

#### 11. `plan_enrollments`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `plan_id` | `TEXT` | `NOT NULL REFERENCES plans(id) ON DELETE RESTRICT` | Plan being studied |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'completed', 'abandoned'))` | Enrollment lifecycle |
| `current_day_number` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (current_day_number >= 1)` | Current unlocked day |
| `started_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `paused_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `completed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `abandoned_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `UNIQUE (id, plan_id)` (supports composite FK validation from `plan_day_sessions`).
- **Partial Unique Index:** `ux_plan_enrollments_one_live_per_plan UNIQUE ON plan_enrollments(plan_id) WHERE status IN ('active', 'paused') AND deleted_at IS NULL`.

#### 12. `plan_day_sessions`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `plan_id` | `TEXT` | `NOT NULL` | Shared plan anchor for composite FKs |
| `enrollment_id` | `TEXT` | `NOT NULL` | Parent enrollment (composite FK) |
| `plan_day_id` | `TEXT` | `NOT NULL` | Target plan day (composite FK) |
| `day_number` | `INTEGER` | `NOT NULL CHECK (day_number >= 1)` | Snapshotted day number |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'closed'))` | Session lifecycle |
| `opened_date` | `TEXT` | `NOT NULL` | Local `YYYY-MM-DD` |
| `closed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `notes` | `TEXT` | `NULL` | Session reflection/notes |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Composite Foreign Keys (Cross-Plan Integrity):**
  - `FOREIGN KEY (enrollment_id, plan_id) REFERENCES plan_enrollments(id, plan_id) ON DELETE RESTRICT`
  - `FOREIGN KEY (plan_day_id, plan_id) REFERENCES plan_days(id, plan_id) ON DELETE RESTRICT`
- **Partial Unique Index:** `ux_plan_day_sessions_one_active_per_enrollment UNIQUE ON plan_day_sessions(enrollment_id) WHERE status = 'active' AND deleted_at IS NULL`.
- **Indexes:** `idx_plan_day_sessions_enrollment ON plan_day_sessions(enrollment_id, day_number) WHERE deleted_at IS NULL`.

---

### 5.4 Recurring Tasks, Task Executions, Time Tracking & Task Events

#### 13. `recurring_tasks`
Template definition only. Authoritative schedule bounds live on `recurrence_rules`.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Series title |
| `description` | `TEXT` | `NULL` | Optional details |
| `priority` | `TEXT` | `NOT NULL DEFAULT 'medium' CHECK (priority IN ('low', 'medium', 'high', 'urgent'))` | Default priority |
| `planned_start` | `TEXT` | `NULL` | Local `HH:MM` |
| `planned_end` | `TEXT` | `NULL` | Local `HH:MM` |
| `estimated_minutes` | `INTEGER` | `NULL CHECK (estimated_minutes IS NULL OR estimated_minutes > 0)` | Duration estimate |
| `notes` | `TEXT` | `NULL` | Template notes |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'ended'))` | Generation state |
| `missed_policy` | `TEXT` | `NOT NULL DEFAULT 'keep_as_missed' CHECK (missed_policy IN ('keep_as_missed', 'skip', 'ask'))` | Evaluated at `04:00` logical-day boundary |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete (preserves past occurrences) |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:** `idx_recurring_tasks_status ON recurring_tasks(status) WHERE deleted_at IS NULL`.

#### 14. `recurrence_rules`
1:1 authoritative schedule definition per `recurring_tasks` row.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `recurring_task_id` | `TEXT` | `NOT NULL UNIQUE REFERENCES recurring_tasks(id) ON DELETE CASCADE` | 1:1 with series |
| `frequency` | `TEXT` | `NOT NULL CHECK (frequency IN ('daily', 'weekly', 'monthly', 'yearly', 'interval'))` | Recurrence pattern |
| `interval_value` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (interval_value >= 1)` | Every N units |
| `weekdays_json` | `TEXT` | `NULL` | JSON array e.g. `["mon","wed","fri"]` |
| `month_day` | `INTEGER` | `NULL CHECK (month_day IS NULL OR (month_day BETWEEN 1 AND 31))` | Day of month |
| `month_last_day` | `INTEGER` | `NOT NULL DEFAULT 0 CHECK (month_last_day IN (0, 1))` | Last day of month flag |
| `timezone` | `TEXT` | `NOT NULL` | IANA timezone name |
| `start_date` | `TEXT` | `NOT NULL` | Authoritative start `YYYY-MM-DD` |
| `end_date` | `TEXT` | `NULL` | Optional end `YYYY-MM-DD` |
| `max_occurrences` | `INTEGER` | `NULL CHECK (max_occurrences IS NULL OR max_occurrences >= 1)` | Optional cap |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:**
  - `CHECK (NOT (month_day IS NOT NULL AND month_last_day = 1))`
  - `CHECK (end_date IS NULL OR end_date >= start_date)`

#### 15. `task_executions`
Concrete task occurrence table unifying `manual`, `plan`, and `recurring` executions while strictly isolating sources and preserving historical snapshots.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `source` | `TEXT` | `NOT NULL CHECK (source IN ('manual', 'plan', 'recurring'))` | Occurrence origin |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Title (snapshotted for plan/recurring) |
| `description` | `TEXT` | `NULL` | Description |
| `status` | `TEXT` | `NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'in_progress', 'done', 'cancelled', 'missed', 'skipped'))` | `missed` may transition to `done` or `skipped` |
| `priority` | `TEXT` | `NOT NULL DEFAULT 'medium' CHECK (priority IN ('low', 'medium', 'high', 'urgent'))` | Priority |
| `scheduled_date` | `TEXT` | `NULL` | Current local `YYYY-MM-DD` |
| `original_date` | `TEXT` | `NULL` | Original assigned local `YYYY-MM-DD` (immutable for rollover/recurrence) |
| `planned_start` | `TEXT` | `NULL` | Local `HH:MM` |
| `planned_end` | `TEXT` | `NULL` | Local `HH:MM` |
| `estimated_minutes` | `INTEGER` | `NULL CHECK (estimated_minutes IS NULL OR estimated_minutes > 0)` | Estimate |
| `notes` | `TEXT` | `NULL` | Execution notes |
| `rollover_policy` | `TEXT` | `NOT NULL DEFAULT 'carry_forward' CHECK (rollover_policy IN ('carry_forward', 'ask', 'never'))` | Policy (`never` for recurring) |
| `sort_order` | `INTEGER` | `NOT NULL DEFAULT 0` | Order within day/list |
| `completed_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `cancelled_at` | `TEXT` | `NULL` | UTC ISO-8601 ms |
| `recurring_task_id` | `TEXT` | `NULL REFERENCES recurring_tasks(id) ON DELETE RESTRICT` | Required when `source = 'recurring'` |
| `plan_task_id` | `TEXT` | `NULL REFERENCES plan_tasks(id) ON DELETE RESTRICT` | Required when `source = 'plan'` |
| `plan_day_session_id` | `TEXT` | `NULL REFERENCES plan_day_sessions(id) ON DELETE RESTRICT` | Required when `source = 'plan'` |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `snapshot_plan_name` | `TEXT` | `NULL` | Immutable plan title snapshot |
| `snapshot_day_number` | `INTEGER` | `NULL` | Immutable plan day snapshot |
| `snapshot_phase_title` | `TEXT` | `NULL` | Immutable phase snapshot |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Source & State Invariants (`CHECK`):**
  ```sql
  CHECK (
    (source = 'manual' AND recurring_task_id IS NULL AND plan_task_id IS NULL AND plan_day_session_id IS NULL)
    OR (source = 'plan' AND plan_task_id IS NOT NULL AND plan_day_session_id IS NOT NULL AND recurring_task_id IS NULL)
    OR (source = 'recurring' AND recurring_task_id IS NOT NULL AND original_date IS NOT NULL AND plan_task_id IS NULL AND plan_day_session_id IS NULL)
  )
  ```
  - `CHECK (source = 'recurring' OR status NOT IN ('missed', 'skipped'))`
  - `CHECK (source != 'recurring' OR rollover_policy = 'never')`
- **Partial Unique Indexes (Preserving Idempotency Even When Soft-Deleted):**
  - `ux_task_executions_recurring_origin UNIQUE ON task_executions(recurring_task_id, original_date) WHERE source = 'recurring' AND recurring_task_id IS NOT NULL`
  - `ux_task_executions_plan_session_task UNIQUE ON task_executions(plan_day_session_id, plan_task_id) WHERE source = 'plan' AND plan_day_session_id IS NOT NULL`
- **Indexes:**
  - `idx_task_executions_date_sort ON task_executions(scheduled_date, sort_order) WHERE deleted_at IS NULL`
  - `idx_task_executions_status_date ON task_executions(status, scheduled_date) WHERE deleted_at IS NULL`
  - `idx_task_executions_plan_session ON task_executions(plan_day_session_id) WHERE deleted_at IS NULL`
  - `idx_task_executions_recurring ON task_executions(recurring_task_id, original_date) WHERE deleted_at IS NULL`
  - `idx_task_executions_project ON task_executions(project_id) WHERE deleted_at IS NULL`

#### 16. `task_time_logs`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `task_execution_id` | `TEXT` | `NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT` | Parent task occurrence |
| `entry_type` | `TEXT` | `NOT NULL CHECK (entry_type IN ('timer', 'manual'))` | Live timer vs. manual entry |
| `start_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms (half-open `[start_at, end_at)`) |
| `end_at` | `TEXT` | `NULL` | `NULL` means active running timer |
| `duration_seconds` | `INTEGER` | `NULL CHECK (duration_seconds IS NULL OR duration_seconds >= 0)` | Computed on stop / manual entry |
| `note` | `TEXT` | `NULL` | Optional session note |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:**
  - `CHECK (end_at IS NULL OR end_at >= start_at)`
  - `CHECK (entry_type = 'timer' OR (end_at IS NOT NULL AND end_at > start_at AND duration_seconds > 0))`
- **Partial Unique Index (Single Global Running Timer):**
  - `ux_task_time_logs_single_active_timer UNIQUE ON task_time_logs((1)) WHERE end_at IS NULL AND deleted_at IS NULL`
- **Indexes:**
  - `idx_task_time_logs_task ON task_time_logs(task_execution_id, start_at) WHERE deleted_at IS NULL`
  - `idx_task_time_logs_range ON task_time_logs(start_at, end_at) WHERE deleted_at IS NULL`

#### 17. `task_events`
Immutable append-only audit log for tasks.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `task_execution_id` | `TEXT` | `NOT NULL REFERENCES task_executions(id) ON DELETE RESTRICT` | Target task |
| `event_type` | `TEXT` | `NOT NULL CHECK (event_type IN ('created', 'updated', 'status_changed', 'rescheduled', 'carried_over', 'carry_dismissed', 'missed', 'skipped', 'timer_started', 'timer_stopped', 'manual_time_logged', 'linked_to_project', 'linked_to_goal', 'deleted', 'restored'))` | Event kind |
| `old_value` | `TEXT` | `NULL` | Serialized previous state/value |
| `new_value` | `TEXT` | `NULL` | Serialized new state/value |
| `occurred_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `device_id` | `TEXT` | `NOT NULL` | Device UUID |

- **Indexes:** `idx_task_events_task_time ON task_events(task_execution_id, occurred_at)`.

---

### 5.5 Habits

#### 18. `habits`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `name` | `TEXT` | `NOT NULL CHECK (length(trim(name)) > 0)` | Habit name |
| `description` | `TEXT` | `NULL` | Optional description |
| `tracking_type` | `TEXT` | `NOT NULL DEFAULT 'boolean' CHECK (tracking_type IN ('boolean', 'numeric', 'duration'))` | Metric kind |
| `frequency` | `TEXT` | `NOT NULL CHECK (frequency IN ('daily', 'weekly', 'monthly', 'custom'))` | Evaluation period |
| `target_count` | `INTEGER` | `NULL CHECK (target_count IS NULL OR target_count >= 1)` | e.g., 3 times/week |
| `target_value` | `REAL` | `NULL CHECK (target_value IS NULL OR target_value > 0)` | e.g., 3.0 litres or 600 sec |
| `min_threshold` | `REAL` | `NULL CHECK (min_threshold IS NULL OR min_threshold > 0)` | Minimum qualifying value |
| `unit` | `TEXT` | `NULL` | e.g., `L`, `pages`, `min` |
| `weekdays_json` | `TEXT` | `NULL` | Selected required weekdays JSON |
| `rest_days_json` | `TEXT` | `NULL` | Configured rest weekdays JSON |
| `interval_value` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (interval_value >= 1)` | Custom interval step |
| `start_date` | `TEXT` | `NOT NULL` | Local `YYYY-MM-DD` |
| `end_date` | `TEXT` | `NULL` | Optional local `YYYY-MM-DD` |
| `reminder_time` | `TEXT` | `NULL` | Local `HH:MM` |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'archived'))` | Lifecycle status |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `CHECK (end_date IS NULL OR end_date >= start_date)`, `CHECK (min_threshold IS NULL OR target_value IS NULL OR min_threshold <= target_value)`.
- **Indexes:** `idx_habits_status ON habits(status) WHERE deleted_at IS NULL`, `idx_habits_project ON habits(project_id) WHERE deleted_at IS NULL`.

#### 19. `habit_logs`
Blanket `UNIQUE(habit_id, log_date)` is intentionally omitted so `numeric` and `duration` habits can record multiple entries per day.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `habit_id` | `TEXT` | `NOT NULL REFERENCES habits(id) ON DELETE RESTRICT` | Parent habit |
| `log_date` | `TEXT` | `NOT NULL` | Local `YYYY-MM-DD` |
| `status` | `TEXT` | `NOT NULL DEFAULT 'completed' CHECK (status IN ('completed', 'skipped', 'rest'))` | Supports explicit rest/skip history |
| `numeric_value` | `REAL` | `NULL CHECK (numeric_value IS NULL OR numeric_value >= 0)` | For `numeric` habits |
| `duration_seconds` | `INTEGER` | `NULL CHECK (duration_seconds IS NULL OR duration_seconds >= 0)` | For `duration` habits |
| `note` | `TEXT` | `NULL` | Optional reflection note |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Partial Unique Index:** `ux_habit_logs_single_skip_or_rest UNIQUE ON habit_logs(habit_id, log_date) WHERE status IN ('skipped', 'rest') AND deleted_at IS NULL`.
- **Indexes:** `idx_habit_logs_habit_date ON habit_logs(habit_id, log_date) WHERE deleted_at IS NULL`, `idx_habit_logs_date ON habit_logs(log_date) WHERE deleted_at IS NULL`.

---

### 5.6 Calendar, Inbox & Notes

#### 20. `calendar_events`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Event title |
| `description` | `TEXT` | `NULL` | Optional notes |
| `all_day` | `INTEGER` | `NOT NULL DEFAULT 0 CHECK (all_day IN (0, 1))` | Timed vs. inclusive all-day |
| `start_at` | `TEXT` | `NULL` | UTC ISO-8601 ms (when `all_day = 0`) |
| `end_at` | `TEXT` | `NULL` | UTC ISO-8601 ms (when `all_day = 0`) |
| `start_date` | `TEXT` | `NULL` | **Inclusive** local `YYYY-MM-DD` (when `all_day = 1`) |
| `end_date` | `TEXT` | `NULL` | **Inclusive** local `YYYY-MM-DD` (when `all_day = 1`) |
| `location` | `TEXT` | `NULL` | Optional location |
| `color` | `TEXT` | `NULL` | Optional color |
| `reminder_minutes` | `INTEGER` | `NULL CHECK (reminder_minutes IS NULL OR reminder_minutes >= 0)` | Optional offset |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:**
  ```sql
  CHECK (
    (all_day = 0 AND start_at IS NOT NULL AND end_at IS NOT NULL AND end_at >= start_at AND start_date IS NULL AND end_date IS NULL)
    OR
    (all_day = 1 AND start_date IS NOT NULL AND end_date IS NOT NULL AND end_date >= start_date AND start_at IS NULL AND end_at IS NULL)
  )
  ```
- **Indexes:**
  - `idx_calendar_events_timed ON calendar_events(start_at, end_at) WHERE all_day = 0 AND deleted_at IS NULL`
  - `idx_calendar_events_all_day ON calendar_events(start_date, end_date) WHERE all_day = 1 AND deleted_at IS NULL`

#### 21. `inbox_items`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `item_type` | `TEXT` | `NOT NULL CHECK (item_type IN ('task', 'idea', 'note', 'reminder'))` | Captured kind |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Capture headline |
| `body` | `TEXT` | `NULL` | Optional details |
| `status` | `TEXT` | `NOT NULL DEFAULT 'inbox' CHECK (status IN ('inbox', 'processed', 'archived'))` | Triage status |
| `scheduled_date` | `TEXT` | `NULL` | Optional local `YYYY-MM-DD` (added in `0008`) |
| `priority` | `TEXT` | `NULL CHECK (priority IS NULL OR priority IN ('low', 'medium', 'high', 'urgent'))` | Optional priority (added in `0008`) |
| `converted_entity_type` | `TEXT` | `NULL CHECK (converted_entity_type IS NULL OR converted_entity_type IN ('task', 'project', 'goal', 'note', 'calendar_event'))` | Polymorphic conversion type |
| `converted_entity_id` | `TEXT` | `NULL` | Target UUID (validated by service) |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Constraints:** `CHECK ((converted_entity_type IS NULL AND converted_entity_id IS NULL) OR (converted_entity_type IS NOT NULL AND converted_entity_id IS NOT NULL))`.
- **Indexes:** `idx_inbox_items_status_created ON inbox_items(status, created_at) WHERE deleted_at IS NULL`.

#### 22. `notes`
Markdown notes entity supporting a dedicated **Notes** view and contextual access from Inbox, Areas, Projects, and Goals.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `title` | `TEXT` | `NOT NULL CHECK (length(trim(title)) > 0)` | Note title |
| `body` | `TEXT` | `NOT NULL DEFAULT ''` | Markdown content |
| `status` | `TEXT` | `NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived'))` | Archival state |
| `is_pinned` | `INTEGER` | `NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1))` | Pin flag |
| `area_id` | `TEXT` | `NULL REFERENCES areas(id) ON DELETE SET NULL` | Optional area |
| `project_id` | `TEXT` | `NULL REFERENCES projects(id) ON DELETE SET NULL` | Optional project |
| `goal_id` | `TEXT` | `NULL REFERENCES goals(id) ON DELETE SET NULL` | Optional goal |
| `inbox_item_id` | `TEXT` | `NULL REFERENCES inbox_items(id) ON DELETE SET NULL` | Optional source capture link |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Indexes:**
  - `idx_notes_status_pinned ON notes(status, is_pinned, updated_at) WHERE deleted_at IS NULL`
  - `idx_notes_area ON notes(area_id) WHERE deleted_at IS NULL`
  - `idx_notes_project ON notes(project_id) WHERE deleted_at IS NULL`
  - `idx_notes_goal ON notes(goal_id) WHERE deleted_at IS NULL`
  - *(Planned M9, migration `0012_journal_note_links.sql`)* `daily_review_id TEXT REFERENCES daily_reviews(id) ON DELETE SET NULL` + `idx_notes_daily_review ON notes(daily_review_id) WHERE deleted_at IS NULL AND daily_review_id IS NOT NULL`

---

### 5.7 Daily Review, Audit & Future Sync Placeholders

#### 23. `daily_reviews`
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `review_date` | `TEXT` | `NOT NULL` | Local logical date `YYYY-MM-DD` |
| `went_well` | `TEXT` | `NULL` | Reflection prompt 1 |
| `to_improve` | `TEXT` | `NULL` | Reflection prompt 2 |
| `notes` | `TEXT` | `NULL` | Additional notes |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `deleted_at` | `TEXT` | `NULL` | Soft delete |
| `version` | `INTEGER` | `NOT NULL DEFAULT 1 CHECK (version >= 1)` | Version counter |

- **Partial Unique Index:** `ux_daily_reviews_date UNIQUE ON daily_reviews(review_date) WHERE deleted_at IS NULL`.

#### 24. `activity_events`
Immutable append-only cross-domain audit history.

| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `entity_type` | `TEXT` | `NOT NULL` | Domain entity type |
| `entity_id` | `TEXT` | `NOT NULL` | Target UUID |
| `event_type` | `TEXT` | `NOT NULL` | Action name |
| `old_value` | `TEXT` | `NULL` | Optional JSON/text |
| `new_value` | `TEXT` | `NULL` | Optional JSON/text |
| `occurred_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `device_id` | `TEXT` | `NOT NULL` | Device UUID |

- **Indexes:** `idx_activity_events_entity_time ON activity_events(entity_type, entity_id, occurred_at)`, `idx_activity_events_occurred ON activity_events(occurred_at)`.
- **M9 History & Backups Note:** Bounded History queries leverage `idx_activity_events_occurred`, `idx_task_executions_scheduled`, `idx_habit_logs_habit_date`, `idx_calendar_events_date`, and `idx_task_time_logs_task`. No backup metadata table is required; backups are stored as category-prefixed files in `app_data_dir/backups/` using filesystem metadata.

#### 25. `sync_outbox` *(Reserved — Unused in MVP)*
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `id` | `TEXT` | `PRIMARY KEY` | UUIDv7 |
| `entity_type` | `TEXT` | `NOT NULL` | Changed entity type |
| `entity_id` | `TEXT` | `NOT NULL` | Changed entity ID |
| `operation` | `TEXT` | `NOT NULL CHECK (operation IN ('insert', 'update', 'delete'))` | Change kind |
| `payload_json` | `TEXT` | `NOT NULL` | Serialized mutation payload |
| `created_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |
| `synced_at` | `TEXT` | `NULL` | NULL until synced |
| `retry_count` | `INTEGER` | `NOT NULL DEFAULT 0` | Retry counter |
| `last_error` | `TEXT` | `NULL` | Last error message |

#### 26. `sync_metadata` *(Reserved — Unused in MVP)*
| Column | Type | Constraints / Default | Notes |
|---|---|---|---|
| `key` | `TEXT` | `PRIMARY KEY` | Metadata key |
| `value` | `TEXT` | `NOT NULL` | Metadata value |
| `updated_at` | `TEXT` | `NOT NULL` | UTC ISO-8601 ms |

---

## 6. Planned Initial Migration Organization (Not Yet Created)

Once this schema is approved, consolidated initial migrations will live in `src-tauri/migrations/`:

```text
0001_core_settings.sql          # app_settings + seed row
0002_organization.sql           # areas, goals, milestones, projects, goal_projects
0003_plans.sql                  # plans, plan_days, plan_tasks, plan_task_resources, enrollments, sessions
0004_tasks_and_recurrence.sql   # recurring_tasks, recurrence_rules, task_executions, task_time_logs, task_events
0005_habits_calendar_inbox.sql  # habits, habit_logs, calendar_events, inbox_items, notes
0006_reviews_audit_sync.sql     # daily_reviews, activity_events, sync_outbox, sync_metadata
```

Every migration will run transactionally via `rusqlite_migration`, be covered by automated migration/constraint tests, and never be altered once released.

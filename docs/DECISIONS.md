# Architectural & Product Decisions — Morrow

This log separates **Confirmed Decisions** (established by the project brief) from **Unresolved Questions & Conflicts** that require explicit user approval before implementation starts.

---

## 1. Confirmed Decisions

| ID | Category | Decision |
|---|---|---|
| **D-001** | Platform & Scope | macOS desktop first, local-first, offline-first, single-device MVP. No Next.js, PostgreSQL, cloud sync, user accounts, or AI features in the initial release. |
| **D-002** | Core Stack | Tauri 2 + React + TypeScript + Vite + pnpm + Rust backend + local SQLite. |
| **D-003** | Architecture | Layered modular monolith: React Presentation → Generated TS Bindings → Thin Tauri Commands → Application Services (Transactions) → Pure Domain Layer → SQLite Infrastructure. |
| **D-004** | Persistence Ownership | Rust owns 100% of SQLite access and migrations (`rusqlite` bundled + `rusqlite_migration` planned). React never executes SQL or accesses SQLite directly, and no arbitrary SQL plugin/command may be exposed. |
| **D-005** | Business Logic Ownership | All authoritative domain rules (rollover, recurrence, streaks, goal progress, timer elapsed time, plan progression) live in Rust, not in React. |
| **D-006** | Time & Determinism | Instants stored as UTC ISO-8601 (`ms`), calendar dates as local `YYYY-MM-DD`, times as local `HH:MM`. Time-dependent logic uses an injectable `Clock` abstraction; default logical-day boundary is `04:00` local time (configurable). |
| **D-007** | Domain Separation | One-time tasks, recurring tasks, habits, calendar events, goals, milestones, projects, areas, and learning plans remain distinct entities. |
| **D-008** | Rollover Isolation | Ordinary task rollover (`carry_forward`, `ask`, `never`) never affects recurring occurrences or habit logs. |
| **D-009** | Recurrence Integrity | Generation is idempotent and protected by unique constraints; rule edits preserve completed/historical occurrences. |
| **D-010** | Timer Rules | One active focus timer globally (enforced via partial unique index), state survives restarts, manual entries supported and must not overlap. |
| **D-011** | Habit Rules | Supports `boolean`, `numeric`, and `duration` tracking; streaks respect configured frequency and rest days. |
| **D-012** | Plan Progression & Snapshots | Learning plans advance only via explicit session closure/advancement (never by missed calendar days). Editing plans never rewrites historical execution snapshots. |
| **D-013** | History & Deletion | Prefer soft deletion (`deleted_at`) and archival (`RESTRICT` / `SET NULL` FKs) over destructive cascading deletes. |
| **D-014** | Backups | Use SQLite's online backup API (never naive file copy of an active WAL DB). |
| **D-015** | Documentation Gate | No SQL migrations, dependency installations, or feature code until specs and initial database design are reviewed and approved. |

---

## 2. Unresolved Questions & Conflicts Requiring Approval

These ambiguities/conflicts were identified by comparing the existing `morrow` repository, the foundation instructions, and the attached `DAYFLOW` technical specification:

### Q-001: Product Name (`Morrow` vs. `DAYFLOW`)
- **Conflict:** The repository (`package.json`, `tauri.conf.json`, `Cargo.toml`) and project prompt name the app **Morrow** (`com.samyakg.morrow`), whereas the attached detailed specification is titled **DAYFLOW**.
- **Assumption used in docs:** Treated **Morrow** as the canonical product name.
- **Approval needed:** Confirm whether **Morrow** is final everywhere (including UI copy and docs).

### Q-002: Repository Layout (Root Single-App vs. Monorepo)
- **Conflict:** The existing repository is a standard single-app Tauri 2 layout (`src/` + `src-tauri/` at root). Section 5 of the attached specification shows a `pnpm` workspace monorepo (`apps/desktop/...` + `packages/schemas/`).
- **Tradeoff:** Keeping the root layout avoids unnecessary churn for a desktop-only MVP; a monorepo adds workspace structure early for a hypothetical future web app.
- **Approval needed:** Confirm **Option A (root Tauri layout)** vs. **Option B (`apps/desktop` + `packages/schemas` monorepo)** before Milestone 1.

### Q-003: Missing Table Definitions from "Existing Model" References
- **Gap:** The attached specification refers to *"preserve the existing plan model"*, *"keep the original execution model"*, and *"retain the existing `app_settings`, `sync_outbox` and `sync_metadata` tables"*, as well as *"spreadsheet-inspired plan editor and existing import wizard"*. However, `morrow` is a fresh Tauri starter with **no** existing tables, schemas, or UI screens.
- **Missing DDL/Specs:** Exact schemas for `plans`, `plan_days`, `plan_tasks`, `plan_task_resources`, `plan_enrollments`, `plan_day_sessions`, `task_executions` (base + snapshot columns), `task_time_logs`, `task_events`, `daily_reviews`, `app_settings`, `sync_outbox`, and `sync_metadata`.
- **Approval needed:** Review and approve full definitions for these tables in `DATABASE_DESIGN.md` before any SQL migration is written.

### Q-004: Goal Progress Types (`project_based` Gap)
- **Conflict:** Section 14.3 of the attached spec describes four goal progress methods (*milestone-based*, *project-based*, *numeric*, *manual*), while Section 19.4's draft `goals` table `CHECK` constraint only includes `('milestones', 'numeric', 'manual')`.
- **Approval needed:** Confirm whether `'project_based'` should be supported in the initial MVP schema and domain logic.

### Q-005: Standalone `notes` Entity Scope
- **Gap:** Section 12.2 (Inbox) mentions converting an Inbox item into a `Note`, and Section 15 (Projects) mentions Projects containing `Notes`, but no `notes` table or `NoteService` is included in the schema/services/commands lists.
- **Approval needed:** Confirm whether standalone `notes` are part of the MVP (requiring a `notes` table & service) or deferred post-MVP (limiting Inbox conversions to tasks, projects, goals, and calendar events initially).

### Q-006: Plan Task Rollover Interaction
- **Ambiguity:** Section 8.4 states plan tasks *"retain the original plan session relationship. Their execution may be carried forward under the plan's rollover rules"*, while Section 16 states *"the next plan day is generated only when the current session is closed and the user advances"*.
- **Approval needed:** Clarify whether unfinished tasks from an **open** `plan_day_session` automatically appear on Today across subsequent logical days (and whether `plan` tasks have configurable rollover policies or simply stay active in Today until the user closes the session).

### Q-007: Habit-to-Project Association
- **Ambiguity:** `task_executions`, `recurring_tasks`, and `calendar_events` all include `area_id`, `project_id`, and `goal_id`, while the draft `habits` table only includes `area_id` and `goal_id`.
- **Approval needed:** Confirm whether habits intentionally omit `project_id` (since habits are ongoing behaviours rather than project deliverables) or should allow an optional `project_id`.

### Q-008: Recurring Occurrence Uniqueness & Missed Cutoff Timing
- **Ambiguity:**
  1. Should the partial unique index preventing duplicate recurring occurrences key on `(recurring_task_id, original_date)` or `(recurring_task_id, scheduled_date)`? (Keying on `original_date` allows a user to manually reschedule one occurrence without colliding with another date's generated occurrence.)
  2. When does an unfinished recurring occurrence transition to `missed` under `keep_as_missed`—at the next logical-day boundary (`04:00` local time) or at `planned_end`?
- **Approval needed:** Confirm both rules before Milestone 4 (and schema finalization for #1).

### Q-009: Dependency Compatibility with Starter Versions
- **Observation:** The starter repository uses `react: ^19.1.0`, `vite: ^8.0.16`, `typescript: ~6.0.3`, and Rust edition `2024`.
- **Approval needed:** Approve running a compatibility check (for `tauri-specta`, `shadcn/ui`, `react-hook-form`, `@tanstack/react-query`, `vitest`, `rusqlite_migration`) and adjusting versions if any library lacks React 19 / Vite 8 / TS 6 support before installing packages in Milestone 1.

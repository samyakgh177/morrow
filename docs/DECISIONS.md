# Architectural & Product Decisions — Morrow

This log separates **Confirmed Decisions** from **Remaining Open Items / Future Milestone Details**. All Milestone 1 blocking decisions are resolved, subject to final user sign-off on the completed documentation and schema.

---

## 1. Confirmed Decisions

| ID | Category | Decision |
|---|---|---|
| **D-001** | Product Identity | The canonical product name is **Morrow** (all `DAYFLOW` references replaced). |
| **D-002** | Baseline | Morrow is a fresh application; there is no pre-existing plan editor or import wizard to preserve. |
| **D-003** | Repository Layout | Keep the current flat single-app Tauri 2 root layout (`src/` and `src-tauri/`). Do not restructure into a monorepo for the MVP. |
| **D-004** | Platform & Scope | macOS desktop first, local-first, offline-first, single-device MVP. No Next.js, PostgreSQL, cloud sync, user accounts, or AI features in the initial release. |
| **D-005** | Core Stack | Tauri 2 + React + TypeScript + Vite + pnpm + Rust backend + local SQLite. |
| **D-006** | Architecture | Layered modular monolith: React Presentation → Generated TS Bindings → Thin Tauri Commands → Application Services (Transactions) → Pure Domain Layer → SQLite Infrastructure. |
| **D-007** | Persistence & Concurrency | Rust owns 100% of SQLite access and migrations. SQLite runs in **WAL mode** with a **serialized writer** (`BEGIN IMMEDIATE`) and **separate read connections** (`r2d2_sqlite` read-only pool). |
| **D-008** | Transaction Abstraction | Use an explicit **Unit-of-Work** transaction abstraction at the application/domain boundary so multi-record writes remain atomic while keeping `rusqlite` and Tauri strictly outside the Domain layer. |
| **D-009** | IPC Bindings | Approve the pinned **`tauri-specta = "=2.0.0-rc.30"`** stack (`specta = "=2.0.0-rc.29"`, `specta-typescript = "0.0.16"`), conditional on a successful compile and binding-generation smoke test at the start of Milestone 1 (fallback: hand-written typed IPC wrappers if the smoke test fails). |
| **D-010** | Business Logic Ownership | All authoritative domain rules (rollover, recurrence, streaks, goal progress, timer elapsed time, plan progression) live in Rust, not in React. |
| **D-011** | Time & Determinism | Instants stored as UTC ISO-8601 (`ms`), calendar dates as local `YYYY-MM-DD`, times as local `HH:MM`. Time-dependent logic uses an injectable `Clock` abstraction; default logical-day boundary is `04:00` local time (configurable). |
| **D-012** | All-Day Calendar Semantics | All-day `calendar_events` use **inclusive** local calendar dates (`[start_date, end_date]` where single-day events have `start_date == end_date`), never converted to UTC timestamps. Timed events use half-open UTC intervals `[start_at, end_at)`. |
| **D-013** | Versioning Strategy | Use explicit Rust repository increments (`version = version + 1` in `UPDATE` SQL), **not** SQLite `AFTER UPDATE` triggers. |
| **D-014** | Domain Separation | One-time tasks, recurring tasks, habits, calendar events, notes, goals, milestones, projects, areas, and learning plans remain distinct entities. |
| **D-015** | Rollover Isolation | Ordinary task rollover (`carry_forward`, `ask`, `never`) never affects recurring occurrences or habit logs. |
| **D-016** | Recurrence Rules & Missed States | Idempotent generation keys on `(recurring_task_id, original_date)` **across all rows including soft-deleted ones** so deleted occurrences are never silently regenerated. Unfinished recurring occurrences transition to `missed` at the `04:00` (configured day-start) logical-day boundary. Missed occurrences may later be completed (`done`) or marked `skipped`, with every transition preserved in `task_events`. |
| **D-017** | Timer & Overlap Protection | One active focus timer globally (enforced via partial unique index); state survives restarts. Manual time entries use `[start_at, end_at)` half-open intervals and are protected against overlaps via `BEGIN IMMEDIATE` serialized-writer transaction checks. |
| **D-018** | Habits | Supports `boolean`, `numeric`, and `duration` tracking with `min_threshold`, `rest_days_json`, explicit `completed`/`skipped`/`rest` logs, and optional `project` links. Blanket `UNIQUE(habit_id, log_date)` is intentionally omitted to allow multiple `numeric`/`duration` entries per day (while enforcing single `boolean` completion and single `skipped`/`rest` marker per day). |
| **D-019** | Goals | Goal progress supports `milestones`, `project_based`, `numeric`, and `manual` modes. |
| **D-020** | Notes | Include a lightweight `notes` entity in the MVP with a **dedicated Notes view**, **contextual access** from relevant modules (Inbox, Areas, Projects, Goals), and **Markdown** content. |
| **D-021** | Learning Plans & Phases | Plans advance only via explicit session closure/advancement. Plan phases are stored as `phase_title` and `phase_order` on `plan_days`. Unfinished learning-plan tasks remain in the active **Plan Session** panel and do **not** automatically appear in **Today**. Cross-plan mismatches in `plan_day_sessions` are prevented at the DB level via composite `(id, plan_id)` foreign keys. |
| **D-022** | Navigation & Screen Behaviour | **Upcoming** shows forward-looking scheduled tasks, recurring occurrences, and events beyond Today. **Today `grouped_by_plan`** groups active plan tasks by plan/session while keeping manual tasks, recurring tasks, habits, and events visually distinct. **History** is the full cross-entity operational audit log; **Journal** is the focused reflection view (`daily_reviews` + linked Markdown notes). |
| **D-023** | History, Deletion & Backups | Prefer soft deletion (`deleted_at`) and archival (`RESTRICT`/`SET NULL` FKs) over destructive cascading deletes. Backups use SQLite's online backup API (`rusqlite::backup::Backup`). |
| **D-024** | Pre-Implementation Gate | No SQL migrations, dependency installations, or feature code until final review sign-off is given. |

---

## 2. Remaining Open Items (Non-Blocking for Milestone 1)

No unresolved decisions block **Milestone 1** (foundation, migrations, WAL pool, `tauri-specta` smoke test, and shell). The following downstream details will be confirmed prior to their respective milestones:

### Q-001: CSV / JSON Plan Import Schema (Needed by Milestone 8 / Milestone 9)
- Exact CSV column header specification, multi-resource delimiter/encoding rules, and JSON import schema versioning for structured learning-plan import/export.

### Q-002: `project_based` Goal Progress Weighting (Needed by Milestone 7)
- Confirm whether `project_based` goal progress averages task completion across all linked non-archived projects, counts `completed` projects over total linked projects, or allows choosing per goal.

### Q-003: Automatic Backup Trigger Cadence (Needed by Milestone 9)
- Confirm default automatic backup interval (e.g., once per logical day on app launch or every N hours) alongside pre-migration, pre-import, and pre-restore triggers.

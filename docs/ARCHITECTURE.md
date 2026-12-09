# Architecture — Morrow

**Status:** Approved Target Architecture (Gate 0 complete; implementation begins after final review sign-off)

Morrow is a **layered modular monolith**: one desktop application, one local SQLite database, cleanly separated vertical feature modules, and strict dependency boundaries between business logic, persistence, IPC, and UI.

---

## 1. Layer Overview & Dependency Direction

Dependencies point strictly inward toward the **Domain** layer:

```text
┌──────────────────────────────────────────────────────────┐
│ 5. React Presentation (src/)                             │
│    UI components, screens, forms, TanStack Query, Zustand│
└───────────────────────────┬──────────────────────────────┘
                            │ Generated TS Bindings (tauri-specta)
┌───────────────────────────▼──────────────────────────────┐
│ 4. Tauri Interface (src-tauri/src/commands/)             │
│    Thin #[tauri::command] adapters, payload validation   │
└───────────────────────────┬──────────────────────────────┘
                            │ Calls use cases
┌───────────────────────────▼──────────────────────────────┐
│ 3. Application Layer (src-tauri/src/application/)        │
│    Use-case services, Unit-of-Work transactions, events  │
└──────────────┬────────────────────────────┬──────────────┘
               │ Uses domain rules          │ Uses trait ports
┌──────────────▼──────────────┐ ┌───────────▼──────────────┐
│ 1. Domain Layer             │ │ 2. Infrastructure Layer  │
│ (src-tauri/src/domain/)     │ │ (src-tauri/src/infra/)   │
│ Entities, value objects,    │◄┤ SQLite WAL writer/reader │
│ pure rules, UnitOfWork &    │ │ pool, migrations, Clock, │
│ repository traits, errors   │ │ UUIDv7, online backup    │
└─────────────────────────────┘ └──────────────────────────┘
```

*(Infrastructure implements the `UnitOfWork`, repository, and `Clock` traits defined at the Domain/Application boundary. `domain/` has zero dependencies on `rusqlite`, `tauri`, `r2d2`, or OS clocks.)*

---

## 2. Layer Responsibilities

### 2.1 Domain Layer (`src-tauri/src/domain/`)

**Purpose:** Pure business rules and domain integrity, completely independent of Tauri, SQLite, React, or OS clocks.

- **Contains:**
  - Entities and value objects (`TaskExecution`, `RecurringTask`, `RecurrenceRule`, `Habit`, `HabitLog`, `CalendarEvent`, `InboxItem`, `Note`, `Area`, `Goal`, `Milestone`, `Project`, `Plan`, `PlanDay`, `PlanTask`, `PlanTaskResource`, `PlanEnrollment`, `PlanDaySession`, `TimeLog`, `DailyReview`)
  - Domain enums (`TaskStatus`, `TaskSource`, `RolloverPolicy`, `MissedPolicy`, `HabitTrackingType`, `HabitLogStatus`, `GoalProgressType`, etc.)
  - Pure rule engines:
    - Task status transition validation (including `missed` → `done`/`skipped` transitions)
    - Rollover eligibility evaluation (excluding recurring occurrences & habit logs)
    - Deterministic, timezone-aware recurrence occurrence calculation (DST, leap year, month-end)
    - Habit daily summary aggregation and frequency-aware streak computation (with thresholds and rest days)
    - Goal progress derivation (`milestones`, `project_based`, `numeric`, `manual`)
    - Learning plan progression & snapshot rules
    - Logical-day calculation (`local date of (local_time - day_start_boundary)`)
    - Timer elapsed time & half-open `[start_at, end_at)` overlap math
  - Repository trait ports, `UnitOfWork` port, `Clock`, `IdGenerator`, and domain error types
- **Forbidden:** SQL queries, `rusqlite` types, `tauri` imports, filesystem calls, `Utc::now()` / `Local::now()`.

### 2.2 Application Layer (`src-tauri/src/application/`)

**Purpose:** Orchestrate user-facing workflows, enforce cross-entity invariants, and control transaction boundaries via an explicit **Unit-of-Work** abstraction.

- **Contains:**
  - Use-case services: `TaskService`, `RecurrenceService`, `RolloverService`, `HabitService`, `CalendarService`, `InboxService`, `NoteService`, `AreaService`, `GoalService`, `MilestoneService`, `ProjectService`, `PlanService`, `PlanExecutionService`, `TimerService`, `HistoryService`, `BackupService`, `SettingsService`
  - **Explicit Unit-of-Work (`UnitOfWork` / `ReadRepos` + `WriteRepos` traits):**
    - Read use cases acquire a read-only `ReadRepos` scope backed by a separate read connection without blocking writes.
    - Mutating use cases open an atomic write transaction via `uow.write(|tx| { ... })`, accessing multiple repositories bound to that single serialized `BEGIN IMMEDIATE` transaction (`TaskRepo`, `TimeLogRepo`, `TaskEventRepo`, `ActivityEventRepo`, etc.) and committing or rolling back cleanly without exposing `rusqlite::Transaction` to domain or application logic.
  - Explicit `version = version + 1` increment coordination on mutable entity updates
  - Recording immutable audit events (`task_events`, `activity_events`)
  - Returning domain change tags so the Tauri interface can emit `data-changed` events only after commit
- **Forbidden:** Raw SQL strings, `rusqlite` imports, React/UI concerns, Tauri window handles.

### 2.3 Infrastructure Layer (`src-tauri/src/infrastructure/`)

**Purpose:** Concrete adapters for SQLite persistence, migrations, system services, and data safety.

- **Contains:**
  - **SQLite WAL Concurrency Architecture:**
    - **Serialized writer:** Single writer connection guarded by a `Mutex<Connection>` using `TransactionBehavior::Immediate` (`BEGIN IMMEDIATE`) for all write transactions, migrations, and online backup/restore swaps.
    - **Separate read connections:** Pooled read-only connections (`r2d2` + `r2d2_sqlite`) initialized with `OpenFlags::SQLITE_OPEN_READ_ONLY`, `PRAGMA query_only = ON`, `PRAGMA foreign_keys = ON`, and `PRAGMA busy_timeout = 5000`, allowing non-blocking concurrent reads alongside WAL writes.
  - Transactional SQLite migrations (`rusqlite_migration`)
  - Concrete SQLite repository implementations using parameterized SQL and explicit `version = version + 1` increments on updates
  - SQLite online backup & restore runner (`rusqlite::backup::Backup`, `PRAGMA integrity_check`)
  - System `Clock` implementation (`chrono` + `chrono-tz`) and UUIDv7 generator (`uuid`)
  - Safe JSON/CSV file import/export helpers
- **Forbidden:** Business rules (e.g., deciding rollover or streak logic inside SQL repository methods).

### 2.4 Tauri Interface Layer (`src-tauri/src/commands/`)

**Purpose:** Thin IPC boundary exposing typed commands to the React frontend and broadcasting backend events.

- **Contains:**
  - `#[tauri::command]` handlers grouped by feature (`tasks`, `recurrence`, `habits`, `calendar`, `inbox`, `notes`, `areas`, `goals`, `projects`, `plans`, `timer`, `history`, `settings`, `backup`)
  - Request/response DTOs annotated for `tauri-specta` TypeScript code generation
  - `AppState` wiring services, `UnitOfWork`, `Clock`, and event emitter
  - `tauri::async_runtime::spawn_blocking` bridging async commands to synchronous SQLite operations
  - `data-changed` event emission after committed mutations
  - Safe error translation (converting internal `AppError` into structured user-safe IPC errors)
- **Forbidden:** Direct SQL calls, multi-step business logic, exposing raw SQL execution.

### 2.5 React Presentation Layer (`src/`)

**Purpose:** Responsive, keyboard-friendly desktop UI with zero business authority.

- **Contains:**
  - App shell, sidebar navigation (`Today`, `Upcoming`, `Calendar`, `Inbox`, `Notes`, `Habits`, `Goals`, `Projects`, `Areas`, `Plans`, `History`, `Journal`, `Settings`), command palette, theme & design tokens
  - Dedicated **Notes** view (with safe Markdown rendering) plus contextual notes panels inside Inbox, Areas, Projects, and Goals
  - Dedicated active **Plan Session** panel for ongoing learning-plan tasks
  - Reusable UI primitives (`shadcn/ui` + Tailwind CSS + Lucide icons)
  - `TanStack Query` hooks calling generated `bindings.ts` and invalidating on `data-changed`
  - `Zustand` UI store for purely ephemeral state (selected date, active modal/drawer, temporary view filters)
  - `react-hook-form` + `Zod` for immediate form feedback (mirroring, never replacing, Rust validation)
- **Forbidden:** Implementing rollover, streak math, recurrence expansion, timer authority, or direct DB access.

---

## 3. Target Directory Structure (Flat Root Layout — Confirmed)

Morrow keeps the current flat single-app Tauri 2 root layout (`src/` and `src-tauri/`):

```text
morrow/
├── AGENTS.md
├── README.md
├── docs/
├── package.json
├── tsconfig.json
├── vite.config.ts
├── src/                               # React Presentation Layer
│   ├── app/
│   │   ├── layout/                    # App shell, sidebar, command palette
│   │   ├── navigation/
│   │   ├── providers/                 # QueryClient, Theme, Tauri event listener
│   │   └── routes/
│   ├── components/
│   │   ├── ui/                        # shadcn/ui primitives
│   │   └── shared/                    # Shared presentation & safe Markdown components
│   ├── features/                      # Feature-sliced UI modules
│   │   ├── today/
│   │   ├── upcoming/
│   │   ├── tasks/
│   │   ├── recurrence/
│   │   ├── calendar/
│   │   ├── habits/
│   │   ├── inbox/
│   │   ├── notes/
│   │   ├── goals/
│   │   ├── milestones/
│   │   ├── projects/
│   │   ├── areas/
│   │   ├── plans/
│   │   ├── timer/
│   │   ├── journal/
│   │   ├── history/
│   │   └── settings/
│   ├── stores/
│   │   └── ui-store.ts                # Ephemeral UI-only Zustand store
│   └── lib/
│       ├── bindings.ts                # Auto-generated by tauri-specta (never hand-edit)
│       ├── query-keys.ts
│       ├── format.ts
│       └── time.ts                    # Display formatting helpers only
└── src-tauri/                         # Rust Backend
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    ├── migrations/                    # Versioned SQL migrations (created after schema approval)
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── app_state.rs
        ├── error.rs
        ├── domain/                    # Pure entities, rules, traits (no rusqlite/tauri)
        │   ├── clock.rs
        │   ├── uow.rs                 # UnitOfWork & repository trait ports
        │   ├── task.rs
        │   ├── recurrence.rs
        │   ├── habit.rs
        │   ├── calendar.rs
        │   ├── inbox.rs
        │   ├── note.rs
        │   ├── area.rs
        │   ├── goal.rs
        │   ├── project.rs
        │   ├── plan.rs
        │   └── timer.rs
        ├── application/               # Use-case services & transaction orchestration
        │   ├── task_service.rs
        │   ├── recurrence_service.rs
        │   ├── rollover_service.rs
        │   ├── habit_service.rs
        │   ├── calendar_service.rs
        │   ├── inbox_service.rs
        │   ├── note_service.rs
        │   ├── area_service.rs
        │   ├── goal_service.rs
        │   ├── project_service.rs
        │   ├── plan_service.rs
        │   ├── timer_service.rs
        │   ├── history_service.rs
        │   ├── backup_service.rs
        │   └── settings_service.rs
        ├── infrastructure/            # SQLite writer/read pool, migrations, clock, backup
        │   ├── db.rs
        │   ├── uow_sqlite.rs
        │   ├── clock.rs
        │   ├── id.rs
        │   ├── backup.rs
        │   └── sqlite_repos/
        └── commands/                  # Thin Tauri IPC handlers & DTOs
```

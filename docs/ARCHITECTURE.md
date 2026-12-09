# Architecture — Morrow

**Status:** Proposed Target Architecture (Not yet implemented; current repo is the Tauri 2 starter)

Morrow is designed as a **layered modular monolith**: one desktop application, one local SQLite database, cleanly separated vertical feature modules, and strict dependency boundaries between business logic, persistence, IPC, and UI.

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
│    Use-case services, transaction orchestration, events  │
└──────────────┬────────────────────────────┬──────────────┘
               │ Uses domain rules          │ Uses trait ports
┌──────────────▼──────────────┐ ┌───────────▼──────────────┐
│ 1. Domain Layer             │ │ 2. Infrastructure Layer  │
│ (src-tauri/src/domain/)     │ │ (src-tauri/src/infra/)   │
│ Entities, value objects,    │◄┤ SQLite repos, migrations,│
│ pure rules, repository      │ │ Clock impl, UUIDv7,      │
│ traits, domain errors       │ │ online backup, FS/IO     │
└─────────────────────────────┘ └──────────────────────────┘
```

*(Note: Infrastructure implements the repository and clock traits defined by the Domain/Application boundary.)*

---

## 2. Layer Responsibilities

### 2.1 Domain Layer

**Purpose:** Pure business rules and domain integrity, completely independent of Tauri, SQLite, React, or OS clocks.

- **Contains:**
  - Entities and value objects (`TaskExecution`, `RecurringTask`, `RecurrenceRule`, `Habit`, `HabitLog`, `CalendarEvent`, `InboxItem`, `Area`, `Goal`, `Milestone`, `Project`, `Plan`, `PlanEnrollment`, `PlanDaySession`, `TimeLog`)
  - Domain enums (`TaskStatus`, `TaskSource`, `RolloverPolicy`, `MissedPolicy`, `HabitTrackingType`, etc.)
  - Pure rule engines:
    - Task status transition validation
    - Rollover eligibility evaluation (excluding recurring occurrences & habit logs)
    - Deterministic, timezone-aware recurrence occurrence calculation (DST, leap year, month-end)
    - Habit daily summary aggregation and frequency-aware streak computation
    - Goal progress derivation
    - Learning plan progression & snapshot rules
    - Logical-day calculation (`(local_time - day_start_boundary)`)
    - Timer elapsed time & overlap validation
  - Repository interfaces (Rust traits) and `Clock` / `IdGenerator` abstractions
- **Forbidden:** SQL queries, `rusqlite` types, `tauri` imports, filesystem calls, `Utc::now()` / `Local::now()`.

### 2.2 Application Layer

**Purpose:** Orchestrate user-facing workflows, enforce cross-entity invariants, and manage transaction boundaries.

- **Contains:**
  - Use-case services: `TaskService`, `RecurrenceService`, `RolloverService`, `HabitService`, `CalendarService`, `InboxService`, `GoalService`, `MilestoneService`, `ProjectService`, `AreaService`, `PlanService`, `PlanExecutionService`, `TimerService`, `HistoryService`, `BackupService`, `SettingsService`
  - Unit-of-work / transaction coordination (ensuring multi-table writes and audit events commit atomically)
  - Recording immutable audit events (`task_events`, `activity_events`)
  - Returning domain change tags so the Tauri interface can emit `data-changed` events
- **Forbidden:** Raw SQL strings, React/UI concerns, Tauri window handles.

### 2.3 Infrastructure Layer

**Purpose:** Concrete adapters for persistence, system services, and data safety.

- **Contains:**
  - SQLite connection pool/manager (`WAL` mode, `foreign_keys = ON`, `spawn_blocking` execution)
  - Transactional SQLite migrations (`rusqlite_migration`)
  - Concrete repository implementations mapping between Rust domain structs and parameterized SQLite queries
  - SQLite online backup & restore runner (`rusqlite::backup::Backup`, `PRAGMA integrity_check`)
  - System `Clock` implementation (`chrono` + `chrono-tz`) and UUIDv7 generator (`uuid`)
  - Safe JSON/CSV file import/export helpers
- **Forbidden:** Business rules (e.g., deciding rollover or streak logic inside SQL repository methods).

### 2.4 Tauri Interface Layer

**Purpose:** Thin IPC boundary exposing typed commands to the React frontend and broadcasting backend events.

- **Contains:**
  - `#[tauri::command]` handlers grouped by feature (`tasks`, `recurrence`, `habits`, `calendar`, `inbox`, `areas`, `goals`, `projects`, `plans`, `timer`, `history`, `settings`, `backup`)
  - Request/response DTOs annotated for `tauri-specta` TypeScript code generation
  - `AppState` wiring services, database handle, and event emitter
  - `data-changed` event emission after committed mutations
  - Safe error translation (converting internal `AppError` into structured user-safe IPC errors)
- **Forbidden:** Direct SQL calls, multi-step business logic, exposing raw SQL execution.

### 2.5 React Presentation Layer

**Purpose:** Responsive, keyboard-friendly desktop UI with zero business authority.

- **Contains:**
  - App shell, sidebar navigation, command palette, theme & design tokens
  - Feature screens (`Today`, `Calendar`, `Upcoming`, `Inbox`, `Habits`, `Goals`, `Projects`, `Areas`, `Plans`, `History`, `Journal`, `Settings`)
  - Reusable UI primitives (`shadcn/ui` + Tailwind + Lucide)
  - `TanStack Query` hooks calling generated `bindings.ts` and invalidating on `data-changed`
  - `Zustand` UI store for purely ephemeral state (selected date, active modal/drawer, temporary view filters)
  - `react-hook-form` + `Zod` for immediate form feedback (mirroring, never replacing, Rust validation)
- **Forbidden:** Implementing rollover, streak math, recurrence expansion, timer authority, or direct DB access.

---

## 3. Proposed Directory Structure

> **Note:** This directory structure is **proposed** and illustrative only. The current repository uses the flat Tauri 2 root layout (`src/` + `src-tauri/`). Whether to keep this flat layout or adopt a `pnpm` workspace monorepo (`apps/desktop/` + `packages/schemas/`) is an open architectural decision in [docs/DECISIONS.md](./DECISIONS.md).

### Option A (Proposed — Root Tauri Layout Matching Existing Repo)

```text
morrow/
├── AGENTS.md
├── README.md
├── docs/
├── package.json
├── tsconfig.json
├── vite.config.ts
├── src/                               # React Presentation Layer (Proposed)
│   ├── app/
│   │   ├── layout/                    # App shell, sidebar, command palette
│   │   ├── navigation/
│   │   ├── providers/                 # QueryClient, Theme, Tauri event listener
│   │   └── routes/
│   ├── components/
│   │   ├── ui/                        # shadcn/ui primitives
│   │   └── shared/                    # Shared presentation components
│   ├── features/                      # Feature-sliced UI modules
│   │   ├── today/
│   │   ├── tasks/
│   │   ├── recurrence/
│   │   ├── calendar/
│   │   ├── habits/
│   │   ├── inbox/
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
└── src-tauri/                         # Rust Backend (Proposed)
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    ├── migrations/                    # Versioned SQL migrations (pending schema approval)
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── app_state.rs
        ├── error.rs
        ├── domain/                    # Pure entities, value objects, rules, traits
        │   ├── clock.rs
        │   ├── task.rs
        │   ├── recurrence.rs
        │   ├── habit.rs
        │   ├── calendar.rs
        │   ├── inbox.rs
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
        │   ├── area_service.rs
        │   ├── goal_service.rs
        │   ├── project_service.rs
        │   ├── plan_service.rs
        │   ├── timer_service.rs
        │   ├── history_service.rs
        │   ├── backup_service.rs
        │   └── settings_service.rs
        ├── infrastructure/            # SQLite DB, migrations, repos, clock, backup, FS
        │   ├── db.rs
        │   ├── clock.rs
        │   ├── id.rs
        │   ├── backup.rs
        │   └── sqlite_repos/
        └── commands/                  # Thin Tauri IPC handlers & DTOs
```

### Option B (Alternative from Reference Spec — Monorepo)

The reference specification suggested `apps/desktop/` + `packages/schemas/` with `pnpm-workspace.yaml` to share import/common Zod schemas with a hypothetical future web app. See [docs/DECISIONS.md](./DECISIONS.md) to approve Option A or Option B before Milestone 1 scaffolding.

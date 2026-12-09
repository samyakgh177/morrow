# Architecture — Morrow

**Status:** M1–M8 Implemented; M9 Specified (Layered Modular Monolith)

Morrow is a **layered modular monolith**: one desktop application, one local SQLite database, cleanly separated vertical feature modules, and strict boundaries between pure domain rules, application coordination, SQLite persistence, IPC, and UI.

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
│    Thin #[tauri::command] adapters, spawn_blocking       │
└───────────────────────────┬──────────────────────────────┘
                            │ Calls use cases
┌───────────────────────────▼──────────────────────────────┐
│ 3. Application Layer (src-tauri/src/application/)        │
│    Use-case services coordinating concrete Database ops  │
└──────────────┬────────────────────────────┬──────────────┘
               │ Uses domain rules          │ Calls SQLite repos
┌──────────────▼──────────────┐ ┌───────────▼──────────────┐
│ 1. Domain Layer             │ │ 2. Infrastructure Layer  │
│ (src-tauri/src/domain/)     │ │ (src-tauri/src/infra/)   │
│ Entities, value objects,    │ │ Single WAL Database,     │
│ pure rules, stateless Clock │ │ parameterized repo fns,  │
│ & IdGenerator traits, errors│ │ migrations, backup       │
└─────────────────────────────┘ └──────────────────────────┘
```

*(`domain/` has zero dependencies on `rusqlite`, `tauri`, filesystem I/O, or OS clocks. Application services coordinate concrete `Database` read snapshots and write transactions while keeping all SQL inside `infrastructure/sqlite_repos/`.)*

---

## 2. Layer Responsibilities

### 2.1 Domain Layer (`src-tauri/src/domain/`)

**Purpose:** Pure business rules and domain integrity, completely independent of Tauri, SQLite, React, or OS clocks.

- **Contains:**
  - Entities and value objects (`AppSettings`, `ClockConfig`, and upcoming `TaskExecution`, `RecurringTask`, `RecurrenceRule`, `Habit`, `HabitLog`, `CalendarEvent`, `InboxItem`, `Note`, `Area`, `Goal`, `Milestone`, `Project`, `Plan`, `PlanDay`, `PlanTask`, `PlanTaskResource`, `PlanEnrollment`, `PlanDaySession`, `TimeLog`, `DailyReview`)
  - Pure rule engines:
    - Logical-day calculation (`ClockConfig::logical_day` / `compute_logical_day(now_utc, tz, day_start)`)
    - Task status transitions, rollover eligibility, deterministic recurrence calculation, habit frequency/streak evaluation, goal progress derivation, plan progression & snapshot rules, and half-open `[start_at, end_at)` timer math
  - Stateless `Clock` trait (`now_utc()`), `IdGenerator` trait, and `AppError` / `ErrorPayload`
- **Forbidden:** SQL queries, `rusqlite` types, `tauri` imports, filesystem calls, `Utc::now()` / `Local::now()`.

### 2.2 Application Layer (`src-tauri/src/application/`)

**Purpose:** Orchestrate user-facing workflows, enforce cross-entity invariants, and define transaction boundaries over `Database`.

- **Contains:**
  - Use-case services (`SettingsService`, `TaskService`, `RecurrenceService`, `RolloverService`, `HabitService`, `CalendarService`, `InboxService`, `NoteService`, `AreaService`, `GoalService`, `MilestoneService`, `ProjectService`, `PlanService`, `TimerService`, and planned M9 `BackupService`, `PlanImportService`, `JournalService`, `HistoryService`)
  - Coordinates `db.read(|tx| ...)` (consistent `DEFERRED` read snapshot) and `db.transaction(|tx| ...)` (atomic `BEGIN IMMEDIATE` write transaction)
  - Loads `ClockConfig` once from SQLite per relevant use case/transaction and passes it explicitly into pure domain functions
  - Coordinates explicit `version = version + 1` updates and immutable audit events (`task_events`, `activity_events`)
- **Forbidden:** Raw SQL strings (SQL belongs in `infrastructure/sqlite_repos/`), React/UI concerns, Tauri window handles.

### 2.3 Infrastructure Layer (`src-tauri/src/infrastructure/`)

**Purpose:** Concrete adapters for SQLite persistence, migrations, system services, and data safety.

- **Contains:**
  - **`Database` (`infrastructure/db.rs`):** Single WAL-configured SQLite connection behind `Mutex<Connection>` (`PRAGMA journal_mode = WAL`, `PRAGMA synchronous = NORMAL`, `PRAGMA foreign_keys = ON`, `PRAGMA busy_timeout = 5000`).
    - `read(|tx| ...)` enters `PRAGMA query_only = ON` (restored via RAII guard) and a `DEFERRED` transaction so multi-query reads observe a consistent snapshot.
    - `transaction(|tx| ...)` enters `BEGIN IMMEDIATE`, commits only on `Ok`, and rolls back on `Err` or unwind.
    - Mutex poisoning is surfaced explicitly as `AppError::DbError`; nested `Database` locking inside closures is forbidden.
  - Transactional SQLite migrations (`rusqlite_migration`) and first-launch local IANA timezone initialization (`iana-time-zone`, fallback `"UTC"`)
  - Concrete parameterized SQLite repository modules (`infrastructure/sqlite_repos/`)
  - SQLite online backup runner (`rusqlite::backup::Backup`, `PRAGMA integrity_check`) and M9 safe in-place WAL restore under `Database`'s `Mutex<Connection>` (`pre-restore` backup → integrity/schema check → `Backup::new` into live `Connection` → pragma reconfiguration → forward migrations if needed → post-restore integrity check)
  - Stateless `SystemClock` (`Utc::now()`) and `UuidV7Generator` (`uuid`)
- **Forbidden:** Business rules inside SQL repository functions.

### 2.4 Tauri Interface Layer (`src-tauri/src/commands/`)

**Purpose:** Thin IPC boundary exposing typed commands to the React frontend and broadcasting backend events.

- **Contains:**
  - `#[tauri::command]` handlers (`settings`, and upcoming feature commands)
  - `AppState` wiring `Database`, stateless `SystemClock`, and application services
  - `tauri::async_runtime::spawn_blocking` bridging async commands to synchronous SQLite operations
  - `data-changed` event emission after committed mutations (`tauri-specta`); restore emits `data-changed` across all domains to invalidate all frontend query caches
  - Safe error translation (`AppError::to_payload()`)
- **Forbidden:** Direct SQL calls, multi-step business logic, exposing raw SQL execution.

### 2.5 React Presentation Layer (`src/`)

**Purpose:** Responsive, keyboard-friendly desktop UI with zero business authority.

- **Contains:**
  - App shell, sidebar navigation, theme provider, and `SettingsPage`
  - `TanStack Query` hooks calling generated `src/lib/bindings.ts` and invalidating on `data-changed`
  - `Zustand` UI store for purely ephemeral state (active route, sidebar collapse, future drawers/filters)
  - `react-hook-form` + `Zod` for immediate form feedback (mirroring, never replacing, Rust validation)
- **Forbidden:** Implementing rollover, streak math, recurrence expansion, timer authority, or direct DB access.

---

## 3. Target Directory Structure (Flat Root Layout)

```text
morrow/
├── AGENTS.md
├── README.md
├── docs/
├── package.json
├── tsconfig.json
├── vite.config.ts
├── vitest.config.ts
├── src/                               # React Presentation Layer
│   ├── app/
│   │   ├── layout/                    # App shell & sidebar
│   │   ├── navigation/
│   │   └── providers/                 # QueryClient, Theme, data-changed listener
│   ├── features/                      # Feature-sliced UI modules
│   │   ├── placeholder/               # Milestone 1 module placeholders
│   │   └── settings/                  # Settings roundtrip UI & tests
│   ├── stores/
│   │   └── ui-store.ts                # Ephemeral UI-only Zustand store
│   └── lib/
│       ├── bindings.ts                # Auto-generated by tauri-specta (never hand-edit)
│       └── query-keys.ts
└── src-tauri/                         # Rust Backend
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    ├── migrations/                    # Versioned SQL migrations (0001..0006)
    ├── tests/
    │   └── database_integrity.rs
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── app_state.rs
        ├── domain/                    # Pure entities, rules, stateless Clock & errors
        │   ├── clock.rs
        │   ├── error.rs
        │   ├── id.rs
        │   └── settings.rs
        ├── application/               # Use-case services
        │   └── settings_service.rs
        ├── infrastructure/            # Single WAL Database, migrations, concrete repos, backup
        │   ├── backup.rs
        │   ├── clock.rs
        │   ├── db.rs
        │   ├── error_map.rs
        │   ├── id.rs
        │   ├── migrations.rs
        │   └── sqlite_repos/
        │       └── settings_repo.rs
        └── commands/                  # Thin Tauri IPC handlers & events
            ├── events.rs
            └── settings.rs
```

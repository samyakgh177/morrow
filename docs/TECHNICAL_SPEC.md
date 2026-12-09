# Technical Specification — Morrow

**Status:** Planning Specification (Implementation has not started; dependencies and schema are pending review)  
**Target Platform:** macOS desktop first (Apple Silicon & Intel via Tauri 2)  

---

## 1. Current Baseline vs. Intended Stack

### 1.1 Existing Starter Repository

The repository currently contains a freshly generated Tauri 2 starter application:

- **Tauri:** `tauri` v2, `tauri-build` v2, `tauri-plugin-opener` v2
- **Rust:** Edition `2024`, `serde` 1, `serde_json` 1
- **Frontend:** `react` `^19.1.0`, `react-dom` `^19.1.0`, `typescript` `~6.0.3`, `vite` `^8.0.16`, `pnpm`
- **Starter Config:** `src-tauri/tauri.conf.json` (`com.samyakg.morrow`, `"csp": null`), `src-tauri/capabilities/default.json` (`core:default`, `opener:default`)

### 1.2 Intended Technology Stack (Subject to Compatibility Review)

None of the additional libraries below are installed yet. Before installing, each must pass compatibility verification against React 19, Vite 8, TypeScript 6, Tauri 2, and Rust edition 2024:

| Layer | Preferred Technology | Purpose |
|---|---|---|
| Desktop runtime | Tauri 2 | Native macOS shell, IPC, lifecycle |
| Backend language | Rust (edition 2024) | Domain logic, use cases, persistence |
| Database | SQLite (via `rusqlite`, `bundled`) | Single-file local database |
| Migrations | `rusqlite_migration` | Transactional versioned schema migrations |
| Error handling (Rust) | `thiserror` | Typed domain/application error mapping |
| Date & time (Rust) | `chrono`, `chrono-tz` | UTC instants, timezone & calendar arithmetic |
| Identifiers | `uuid` (UUIDv7) | Time-sortable stable entity IDs |
| IPC type generation | `tauri-specta` + `specta` | Auto-generated TypeScript command bindings |
| Frontend UI | React 19, TypeScript (strict) | Presentation layer |
| Styling & components | Tailwind CSS, shadcn/ui, Lucide | Calm, accessible desktop UI |
| Server/backend cache | TanStack Query | Caching & invalidation of Tauri query results |
| UI-only state | Zustand | Ephemeral UI state (selected date, drawers, filters) |
| Forms & validation | `react-hook-form`, Zod | Frontend form state & client-side input validation |
| Parsing & date helpers | Papa Parse, `date-fns` | CSV plan import parsing, display date formatting |
| Charts (later phase) | Recharts | Analytics visualizations when implemented |
| Testing | `cargo test`, Vitest, Testing Library | Unit, integration, scenario, and UI tests |

---

## 2. Backend / Frontend Boundary & Data Flow

Rust owns **all** SQLite access and **all** authoritative business logic. React is strictly a presentation layer.

### Request / Mutation Flow

```text
React Component / Hook
  │  Calls generated typed binding (e.g., bindings.createTask(input))
  ▼
Tauri IPC Command Handler (thin adapter)
  │  Validates payload & extracts AppState / Clock
  ▼
Application Service / Use Case (e.g., TaskService::create_task)
  │  Opens transaction, orchestrates repositories & domain rules
  ▼
Domain Logic (pure rules, state transitions, invariants)
  │  Uses injected Clock; zero DB/Tauri/React dependencies
  ▼
Repository Trait → SQLite Repository Implementation
  │  Parameterized SQL queries via rusqlite inside spawn_blocking
  ▼
SQLite Database (WAL mode, foreign keys ON)
  │
  └─► On commit: Rust emits `data-changed` event with affected domain(s)
        └─► Frontend TanStack Query invalidates matching query roots
```

### Strict Prohibitions

- **No SQL in React:** No SQL queries, SQLite drivers, or Tauri SQL plugins.
- **No arbitrary SQL IPC:** Never expose raw SQL execution commands to the frontend.
- **No authoritative business logic in TypeScript:** Rollover eligibility, recurrence generation, habit streaks, goal progress percentages, timer elapsed totals, and plan progression must be computed in Rust.
- **Never hand-edit generated bindings:** Generated binding files (e.g., `bindings.ts`) are build/codegen artifacts owned by `tauri-specta`.

---

## 3. Data & Time Conventions (Intended)

| Concept | Convention | Notes |
|---|---|---|
| Primary Keys | UUIDv7 stored as `TEXT` | Generated in Rust; sortable and sync-compatible |
| Instants | UTC ISO-8601 (`TEXT`) with milliseconds | e.g., `2026-12-09T12:19:36.000Z` |
| Calendar Dates | Local `YYYY-MM-DD` (`TEXT`) | Never converted to UTC instants |
| Wall-Clock Times | Local `HH:MM` (`TEXT`) | Used for `planned_start` / `planned_end` / reminders |
| Booleans | `INTEGER` (`0` or `1`) | Enforced with `CHECK(col IN (0, 1))` |
| Enums | `TEXT` with `CHECK` constraints | Validated in both Rust and SQLite |
| Durations | Whole seconds (`INTEGER`) | Derived from logs where applicable |
| Soft Deletion | Nullable `deleted_at` (`TEXT`) | Excluded from standard queries |
| Record Versioning | `version INTEGER NOT NULL DEFAULT 1` | Incremented on updates; future sync readiness |
| Device Identity | One generated UUID per installation | Recorded in audit/future sync metadata |
| Structured Blobs | Validated JSON as `TEXT` | e.g., weekdays array |

### Clock Abstraction & Logical Day

- All time-dependent domain/application operations receive an injected `Clock` trait providing:
  - Current UTC instant (`now_utc()`)
  - Configured local timezone (`timezone()`)
  - Configured day-start boundary (default `04:00` local time)
- Domain logic must **never** call `Utc::now()` or system time directly, enabling deterministic testing across DST changes, leap years, month ends, and multi-day app closures.

---

## 4. Persistence, Concurrency & Integrity Strategy

### SQLite Configuration

- **Journal mode:** WAL (`PRAGMA journal_mode = WAL;`) for safe concurrent reads and responsive writes.
- **Foreign keys:** Always enabled (`PRAGMA foreign_keys = ON;`).
- **Off-thread execution:** Synchronous `rusqlite` operations run on a blocking thread pool (`spawn_blocking` or dedicated DB worker) so the Tauri/UI threads never stall.
- **Transactions:** Multi-record mutations (e.g., converting an inbox item, completing a task with an open timer, advancing a plan session, running rollover) execute within a single SQLite transaction.

### Backup, Restore & Portability

- **Online Backup API:** All backups (manual, scheduled, pre-migration, pre-import, pre-restore) must use SQLite's online backup API (`rusqlite::backup::Backup`), **never** a raw file copy of an active WAL database.
- **Safe Restore Flow:**
  1. Validate backup file format and run `PRAGMA integrity_check`.
  2. Verify schema/migration version compatibility.
  3. Create a safety backup of the current active database.
  4. Atomically replace the database cleanly (closing active connections / checkpoints) and reinitialize app state or restart.
- **Portable JSON Export/Import:** Exports user data with schema version metadata while excluding internal sync bookkeeping (`sync_outbox`, `sync_metadata`).

### Future Sync Compatibility (Deferred)

- Schema includes unused `sync_outbox` / `sync_metadata` placeholders, `version` counters, soft deletes (`deleted_at`), and immutable audit events (`task_events`, `activity_events`).
- **No sync engine, conflict resolution policy, cloud backend, or authentication** is designed or implemented in the desktop MVP.

---

## 5. Eventing & Frontend State Management

- **Backend-driven invalidation:** After every committed write transaction, Rust emits a Tauri `data-changed` event tagged with affected domain names (`tasks`, `recurrence`, `habits`, `calendar`, `inbox`, `goals`, `milestones`, `projects`, `areas`, `plans`, `timer`, `history`, `settings`).
- **TanStack Query:** Caches read command results and invalidates matching query keys upon receiving `data-changed`.
- **Zustand:** Holds ephemeral UI-only state (selected calendar date, active view/tab, open detail drawer, temporary filter toggles). Never used as persistent storage.

---

## 6. Error Handling Contract

Backend operations return a shared typed error enum (`thiserror`) serialized cleanly across IPC. Planned error categories:

- `NOT_FOUND`, `VALIDATION`, `INVALID_TRANSITION`
- `TIMER_ALREADY_RUNNING`, `TASK_NOT_ACTIVE`, `TIME_OVERLAP`, `TIME_IN_FUTURE`
- `PLAN_ALREADY_ACTIVE`, `PLAN_NOT_READY`, `SESSION_ACTIVE`, `SESSION_NOT_FOUND`
- `RECURRENCE_INVALID`, `OCCURRENCE_ALREADY_EXISTS`
- `HABIT_TARGET_INVALID`, `GOAL_INVALID`, `MILESTONE_INVALID`, `PROJECT_INVALID`, `CALENDAR_EVENT_INVALID`
- `IMPORT_INVALID`, `BACKUP_INVALID`
- `DB_ERROR`, `MIGRATION_FAILED`, `IO_ERROR`

Raw SQL text, internal file paths, and stack traces must never be exposed in user-facing error messages.

---

## 7. Security & Tauri Capabilities

- **Capabilities (Least Privilege):**
  - Permitted when needed: `core`, `opener` (external resource links), `dialog` (open/save for import/export/backup), scoped `fs` (strictly limited to approved export/backup/app-data paths).
  - Forbidden: Shell execution plugins, unrestricted `fs`, arbitrary SQL plugins.
- **Content Security Policy:** Replace the starter `"csp": null` in `src-tauri/tauri.conf.json` with a strict CSP before releasing features.
- **SQL Safety:** 100% parameterized queries; no dynamic SQL constructed from user input.

---

## 8. Performance Targets (Initial Goals)

These are target benchmarks to validate during Milestones 9–10, not yet measured:

- **Cold start:** `< 1.5 s` on Apple Silicon Mac
- **Today view query/render:** `< 100 ms` with 200 task occurrences (excluding initial process startup)
- **60-day plan import:** `< 2 s`
- **Recurrence generation:** 1 year of typical schedules without noticeable UI blocking
- **Non-blocking writes:** Zero SQLite locks/queries on the main UI thread

---

## 9. Testing Strategy

1. **Domain Unit Tests (`cargo test`):** Pure tests for task transitions, rollover rules, recurrence math (DST, leap years, month-end), habit frequency/streaks, goal progress, plan progression, logical-day boundaries, and timer calculations.
2. **SQLite Integration Tests (`cargo test`):** Schema migrations, foreign-key enforcement, `CHECK` constraints, partial unique indexes, transaction rollbacks, soft deletion filtering, and online backup/restore.
3. **Service Scenario Tests (`cargo test`):** Full use-case workflows using an in-memory SQLite database and fake `Clock` (covering the 20 critical scenarios in the product/technical plan, including concurrent timer starts, rollover isolation, and DST transitions).
4. **Frontend Tests (Vitest + Testing Library):** UI rendering, keyboard navigation, Quick Capture, calendar views, habit logging, plan table editing, and import validation previews.

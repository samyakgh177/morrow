# Technical Specification — Morrow

**Status:** Gate 0 Complete — Awaiting Final Approval (No extra dependencies installed; no migrations written yet)  
**Target Platform:** macOS desktop first (Apple Silicon & Intel via Tauri 2)  

---

## 1. Baseline & Dependency Compatibility Audit

### 1.1 Existing Starter Baseline (Observed)

- **Toolchain:** `rustc 1.100.1`, `cargo 1.100.1` (Rust edition `2024`), `node v26.13.0`, `pnpm 12.28.0`
- **Tauri / Rust:** `tauri 2.13.0`, `tauri-plugin-opener 2.7.3`, `serde 1.0.230`, `serde_json 1.0.157`, `tauri-build 2`
- **Frontend:** `react 19.3.1`, `react-dom 19.3.1`, `typescript 6.0.3`, `vite 8.4.2`, `@vitejs/plugin-react ^6.0.2`, `@tauri-apps/api ^2`, `@tauri-apps/cli ^2`, `@tauri-apps/plugin-opener ^2`
- **Layout:** Flat root Tauri 2 repository (`src/` and `src-tauri/`).

### 1.2 Rust Crates Compatibility Audit (Read-Only Registry Verification)

All preferred backend crates were checked against `rustc 1.100.1` (edition `2024`) and `tauri 2.13.0`:

| Crate | Recommended Version | Compatibility & Notes |
|---|---|---|
| `rusqlite` | `0.43.0` (`features = ["bundled", "backup"]`) | Edition `2024`, MSRV `1.89.0`. Compatible with `rustc 1.100.1`. `bundled` compiles SQLite cleanly; `backup` enables online backup API. |
| `rusqlite_migration` | `2.9.0` | Depends on `rusqlite ^0.43.0` (MSRV `1.89`). Pairs directly with `rusqlite 0.43.0`. |
| `r2d2` + `r2d2_sqlite` | `r2d2 = "0.8.10"`, `r2d2_sqlite = "0.38.0"` | `r2d2_sqlite 0.38.0` depends on `r2d2 ^0.8` and `rusqlite ^0.43`. Provides the separate read-only connection pool alongside the serialized writer. |
| `uuid` | `1.29.3` (`features = ["v7", "serde"]`) | MSRV `1.89.0`. Native UUIDv7 generation and `serde` support. |
| `chrono` + `chrono-tz` | `chrono = "0.4.45"`, `chrono-tz = "0.10.4"` | MSRV `1.62.0` / `1.65`. Supports UTC instants, timezone conversion, and calendar-aware date arithmetic. |
| `thiserror` | `2.0.21` | MSRV `1.77`. Clean typed error derivation. |
| `tauri-specta` + `specta` + `specta-typescript` | `tauri-specta = "=2.0.0-rc.30"`, `specta = "=2.0.0-rc.29"`, `specta-typescript = "0.0.16"` | **Approved conditionally:** `tauri 2.13.0` requires the `2.0.0-rc.30` stack (edition `2024`, `specta` MSRV `1.95`). Adoption is conditional on passing a compile + binding-generation smoke test at the start of Milestone 1 (fallback: hand-written typed wrappers). |
| `tokio` | Optional / Not needed directly initially | Tauri 2 embeds `tokio` via `tauri::async_runtime::spawn_blocking`. Add `tokio = "1.54.1"` only if standalone async integration tests require it. |

### 1.3 Frontend Packages Compatibility Audit (Read-Only npm Registry Verification)

All preferred frontend packages were checked against `react@19.3.1`, `vite@8.4.2`, and `typescript@6.0.3`:

| Package | Recommended Version | Peer Dependency Verification |
|---|---|---|
| `tailwindcss` + `@tailwindcss/vite` | `4.3.5` | `@tailwindcss/vite@4.3.5` explicitly supports `vite: "^5.2.0 \|\| ^6 \|\| ^7 \|\| ^8"`. |
| `@tanstack/react-query` | `5.108.7` | Supports `react: "^18 \|\| ^19"`, `@types/react: "^18 \|\| ^19"`. |
| `zustand` | `5.1.0` | Supports `react: ">=18.0.0"`. |
| `zod` | `4.6.7` | Latest stable; zero peer conflicts. |
| `react-hook-form` + `@hookform/resolvers` | `7.93.0` + `7.0.12` | `react-hook-form` supports `react ^19`; `@hookform/resolvers@7.0.12` explicitly supports `zod: "^3.25.0 \|\| ^4.0.0"`. |
| `lucide-react` | `1.89.0` | Supports `react: "^19.0.0"`. |
| `date-fns` | `4.4.0` | Framework-agnostic; TypeScript native. |
| `papaparse` (+ `@types/papaparse`) | `5.7.1` (+ `5.5.2`) | Framework-agnostic; needed in Milestone 9 (can defer until then or install in M1/M9). |
| `recharts` | `3.11.3` (defer until Analytics) | Supports `react: "^19.0.0"`. Defer installation until analytics is scheduled. |
| `shadcn` CLI | `4.24.1` (dev/init CLI, copies components into `src/components/ui/`) | Uses `zod ^4.2.0`; verify generated Radix/Base UI primitives against React 19 at Milestone 1 UI setup. |
| `vitest` | `5.1.2` | Explicitly supports `vite: "^6.4.0 \|\| ^7.0.0 \|\| ^8.0.0"` and `@types/node >=24.0.0`. |
| `@testing-library/react` | `16.3.3` | Supports `react: "^19.0.0"`, `react-dom: "^19.0.0"`, `@testing-library/dom: "^10.0.0"`. |
| `@testing-library/jest-dom` | `8.0.0` | Supports `vitest: ">=5 <6"`, `@testing-library/dom: ">=10 <11"`. |
| `@testing-library/user-event` + `jsdom` + `@types/node` | `14.6.14` + `31.0.1` + `26.6.11` | Cleanly aligned (`@types/node` also resolves the `@ts-expect-error` in `vite.config.ts`). |

---

## 2. Backend / Frontend Boundary & Data Flow

Rust owns **all** SQLite access and **all** authoritative business logic. React is strictly a presentation layer.

```text
React Component / Hook
  │  Calls generated typed binding (src/lib/bindings.ts)
  ▼
Tauri IPC Command Handler (thin adapter)
  │  Validates payload & dispatches via tauri::async_runtime::spawn_blocking
  ▼
Application Service / Use Case
  │  Opens ReadRepos (read pool) or WriteRepos (serialized BEGIN IMMEDIATE UoW)
  ▼
Domain Logic (pure rules, state transitions, invariants)
  │  Uses injected Clock & IdGenerator; zero rusqlite/Tauri/React dependencies
  ▼
SQLite Repositories (parameterized SQL + explicit version = version + 1 updates)
  │
  └─► On write commit: Rust emits `data-changed` with affected domain tags
        └─► Frontend TanStack Query invalidates matching query roots
```

### Strict Prohibitions

- **No SQL in React** and **no arbitrary SQL IPC** exposed to the frontend.
- **No authoritative business logic in TypeScript:** Rollover eligibility, recurrence generation, habit streaks/thresholds, goal progress (`milestones`, `project_based`, `numeric`, `manual`), timer elapsed totals, and plan progression live in Rust.
- **No `rusqlite` or `tauri` inside `domain/`:** Enforced by module boundaries and Rust crate structure.
- **Never hand-edit `src/lib/bindings.ts`:** Generated deterministically from `tauri-specta`.

---

## 3. SQLite Connection Management, Unit-of-Work & Concurrency Protection

### 3.1 WAL Mode, Serialized Writer & Separate Read Connections

SQLite is configured on startup and on every opened connection:
- `PRAGMA journal_mode = WAL;` (set once on the writer connection during initialization)
- `PRAGMA synchronous = NORMAL;` (standard safe WAL durability)
- `PRAGMA foreign_keys = ON;` (applied per connection)
- `PRAGMA busy_timeout = 5000;` (applied per connection)

Concurrency split:
1. **Serialized Writer (`WriterConnection`):** One `Mutex<rusqlite::Connection>` opened with read-write flags, used exclusively for write transactions (`TransactionBehavior::Immediate`), migrations (`rusqlite_migration`), and online backups/restores.
2. **Separate Read Connections (`ReadPool`):** An `r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>` initialized with `OpenFlags::SQLITE_OPEN_READ_ONLY` + `PRAGMA query_only = ON` + `PRAGMA foreign_keys = ON`. Concurrent Today/Upcoming/Calendar/History/Notes reads execute without waiting behind normal writes.
3. **Async Runtime Bridge:** Commands execute synchronous SQLite work inside `tauri::async_runtime::spawn_blocking` so neither reads nor writes block the Tauri/UI threads.

### 3.2 Explicit Unit-of-Work Abstraction & Versioning

- `domain::uow` defines `UnitOfWork` with `read(&self, ...)` and `write(&self, ...)` scopes.
- `infrastructure::uow_sqlite::SqliteUnitOfWork` checks out a read-only pooled connection for `read`, and locks `WriterConnection` + starts `BEGIN IMMEDIATE` (`TransactionBehavior::Immediate`) for `write`, committing on `Ok` or rolling back on `Err`/panic.
- **Explicit Version Increments:** All mutable entity `UPDATE` statements explicitly set `updated_at = ?` and `version = version + 1` in Rust repository SQL. SQLite `AFTER UPDATE` triggers are **not** used.

### 3.3 Transactional Overlap Protection for Time Logs

Because SQLite lacks range-exclusion constraints, `TimerService` protects against overlapping timer runs and manual time entries by executing **all** `task_time_logs` writes inside `uow.write` (`BEGIN IMMEDIATE` on the serialized writer):
1. `BEGIN IMMEDIATE` acquires SQLite's write lock before reading existing logs, eliminating read-then-insert races across concurrent commands.
2. Time intervals use half-open `[start_at, end_at)` UTC bounds (`end_at > start_at` for manual entries; `end_at >= start_at` when stopping a timer). Back-to-back touching intervals (e.g., `10:00–10:30` and `10:30–11:00`) are valid and do not overlap.
3. Before inserting/updating `[new_start, new_end]` (with `new_end = now_utc` when starting a live timer):
   - Reject `new_end > now_utc` (`TIME_IN_FUTURE`).
   - Query non-deleted logs (`deleted_at IS NULL AND id != current_id`): reject (`TIME_OVERLAP`) if any closed log satisfies `start_at < new_end AND end_at > new_start`, or if any active running timer (`end_at IS NULL`) satisfies `start_at < new_end`.
4. Database partial unique index `ux_task_time_logs_single_active_timer` provides a second hard invariant preventing more than one open timer globally.

---

## 4. Data, Calendar & Time Conventions

| Concept | Convention | Notes |
|---|---|---|
| Primary Keys | UUIDv7 stored as `TEXT` | Generated in Rust (`uuid::Uuid::now_v7()`) |
| Instants | UTC ISO-8601 (`TEXT`) with ms | e.g., `2026-12-09T12:19:36.000Z` |
| Calendar Dates | Local `YYYY-MM-DD` (`TEXT`) | Never converted to UTC instants |
| All-Day Calendar Events | **Inclusive** `[start_date, end_date]` | Single-day event: `start_date == end_date`; range overlap: `start_date <= range_end AND end_date >= range_start` |
| Timed Calendar Events | Half-open `[start_at, end_at)` UTC | `end_at >= start_at` |
| Wall-Clock Times | Local `HH:MM` (`TEXT`) | Used for `planned_start` / `planned_end` / reminders |
| Booleans | `INTEGER` (`0` or `1`) | Enforced with `CHECK(col IN (0, 1))` |
| Enums | `TEXT` with `CHECK` constraints | Validated in both Rust and SQLite |
| Durations | Whole seconds (`INTEGER`) | Derived from logs where applicable |
| Soft Deletion | Nullable `deleted_at` (`TEXT`) | Excluded from standard queries |
| Record Versioning | `version INTEGER NOT NULL DEFAULT 1` | Incremented explicitly (`version = version + 1`) in Rust SQL |
| Device Identity | One UUID per installation | Generated on first init, stored in `app_settings` |
| Markdown Content | UTF-8 Markdown (`notes.body`) | Rendered safely in React (no raw unsanitized HTML injection) |

### Clock & Logical Day

- All time-dependent domain/application services accept `&dyn Clock` (`now_utc()`, `timezone()`, `day_start_time()`).
- Logical Today = local date of `(current_local_time - configured_day_start)` (default `04:00` local time).
- Unfinished recurring occurrences transition to `missed` (or `skipped`/`ask`) at the `04:00` (configured) logical-day boundary, and may later transition to `done` or `skipped` with full `task_events` logging.

---

## 5. Eventing, State, Errors & Security

- **Events (`data-changed`):** Emitted after commit with affected domain keys: `tasks`, `recurrence`, `habits`, `calendar`, `inbox`, `notes`, `areas`, `goals`, `milestones`, `projects`, `plans`, `timer`, `history`, `settings`.
- **Frontend State:** `TanStack Query` caches backend data and invalidates on `data-changed`; `Zustand` holds ephemeral UI-only state; `react-hook-form` + `Zod` validate forms without replacing Rust authority.
- **Error Handling (`thiserror`):** Typed `AppError` maps cleanly to IPC `{ code, message }` (never leaking SQL, stack traces, or paths):
  `NOT_FOUND`, `VALIDATION`, `INVALID_TRANSITION`, `TIMER_ALREADY_RUNNING`, `TASK_NOT_ACTIVE`, `TIME_OVERLAP`, `TIME_IN_FUTURE`, `PLAN_ALREADY_ACTIVE`, `PLAN_NOT_READY`, `SESSION_ACTIVE`, `SESSION_NOT_FOUND`, `RECURRENCE_INVALID`, `OCCURRENCE_ALREADY_EXISTS`, `HABIT_TARGET_INVALID`, `NOTE_INVALID`, `GOAL_INVALID`, `MILESTONE_INVALID`, `PROJECT_INVALID`, `CALENDAR_EVENT_INVALID`, `IMPORT_INVALID`, `BACKUP_INVALID`, `DB_ERROR`, `MIGRATION_FAILED`, `IO_ERROR`.
- **Backup & Restore:** Uses `rusqlite::backup::Backup` on the serialized writer connection (never raw file copies of WAL files). Restore validates SQLite integrity (`PRAGMA integrity_check`), verifies migration version, creates a safety backup of the live DB, swaps atomically with connections closed/reopened, and refreshes app state.
- **Security:** Replace `"csp": null` in `tauri.conf.json` with a strict CSP in Milestone 1. Enable only required Tauri capabilities (`core`, `opener`, and later scoped `dialog`/`fs` for import/export/backup). Render Markdown notes safely without raw HTML injection. Never enable shell or SQL plugins.

---

## 6. Performance Targets & Testing Strategy

- **Targets (post-implementation benchmarks):** Cold start `< 1.5 s` (Apple Silicon), Today view `< 100 ms` with 200 occurrences, 60-day plan import `< 2 s`, zero blocking SQLite I/O on the UI thread.
- **Tests:**
  - `cargo test` domain unit tests (pure rules, DST/leap-year recurrence, `missed` → `done`/`skipped` transitions, streaks with thresholds/rest days, logical day, rollover, inclusive vs. half-open date/time math)
  - `cargo test` SQLite integration tests:
    - Migrations, FKs, `CHECK` constraints, WAL concurrent reads during writes, explicit `version` increment checks, backup/restore
    - Soft-deleted recurring occurrence idempotency (re-running generator does not duplicate; `restore_task` recovers soft-deleted row)
    - Habit multi-log aggregation (`numeric`/`duration`), `boolean` single-completion enforcement, and single `rest`/`skipped` per day index
    - Concurrent/overlapping manual time-entry rejection (`TIME_OVERLAP`) vs. back-to-back success
    - Composite FK rejection when `plan_day_sessions` attempts to pair an enrollment with a `plan_day` from a different `plan_id`
    - Inclusive all-day `calendar_events` range filtering (`start_date == end_date` and multi-day spans)
  - `cargo test` end-to-end service scenarios (fake `Clock` + SQLite `UnitOfWork`)
  - `vitest` + Testing Library frontend component & interaction tests

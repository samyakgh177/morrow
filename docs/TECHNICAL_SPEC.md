# Technical Specification — Morrow

**Status:** M1–M8 Implemented; M9 Specified
**Target Platform:** macOS desktop first (Apple Silicon & Intel via Tauri 2)  

---

## 1. Baseline & Installed Stack

### 1.1 Existing Starter Baseline

- **Toolchain:** `rustc 1.100.1`, `cargo 1.100.1` (Rust edition `2024`), `node v26.13.0`, `pnpm 12.28.0`
- **Tauri / Rust:** `tauri 2.13.0`, `tauri-plugin-opener 2.7.3`, `serde 1.0.230`, `serde_json 1.0.157`, `tauri-build 2`
- **Frontend:** `react 19.3.1`, `react-dom 19.3.1`, `typescript 6.0.3`, `vite 8.4.2`, `@vitejs/plugin-react ^6.0.2`, `@tauri-apps/api ^2`, `@tauri-apps/cli ^2`, `@tauri-apps/plugin-opener ^2`
- **Layout:** Flat root Tauri 2 repository (`src/` and `src-tauri/`).

### 1.2 Installed Rust Crates (Milestone 1)

| Crate | Installed Version | Notes |
|---|---|---|
| `rusqlite` | `0.43.0` (`features = ["bundled", "backup"]`) | Single-file SQLite persistence and online backup API. |
| `rusqlite_migration` | `2.9.0` | Transactional schema migrations (`0001`–`0006`). |
| `uuid` | `1.29.3` (`features = ["v7", "serde"]`) | Rust-generated UUIDv7 primary keys and `device_id`. |
| `chrono` + `chrono-tz` | `chrono = "0.4.45"`, `chrono-tz = "0.10.4"` | UTC instants, IANA timezones, and calendar-aware date arithmetic. |
| `iana-time-zone` | `0.1.65` | Host local IANA timezone detection on first launch. |
| `thiserror` | `2.0.21` | Typed domain/application error derivation. |
| `tauri-specta` + `specta` + `specta-typescript` | `tauri-specta = "=2.0.0-rc.30"`, `specta = "=2.0.0-rc.29"`, `specta-typescript = "=0.0.16"` | Smoke-tested and generating `src/lib/bindings.ts` cleanly against `tauri 2.13.0` and Rust edition `2024`. |

*(Note: `r2d2` and `r2d2_sqlite` were evaluated during initial Milestone 1 setup and intentionally removed before Milestone 2 in favor of a single WAL-configured `Mutex<Connection>`.)*

### 1.3 Installed & Planned Frontend Packages

| Package | Version / Status | Purpose |
|---|---|---|
| `tailwindcss` + `@tailwindcss/vite` | `4.3.5` (installed) | Utility styling & CSS tokens |
| `@tanstack/react-query` | `5.108.7` (installed) | Backend read caching & `data-changed` invalidation |
| `zustand` | `5.1.0` (installed) | Ephemeral UI-only state |
| `zod` | `4.6.7` (installed) | Form input validation |
| `react-hook-form` + `@hookform/resolvers` | `7.93.0` + `7.0.12` (installed) | Form state & Zod integration |
| `lucide-react` | `1.89.0` (installed) | Desktop iconography |
| `date-fns` | `4.4.0` (installed) | Display date helpers |
| `vitest`, `@testing-library/react`, `@testing-library/jest-dom`, `@testing-library/user-event`, `jsdom`, `@types/node` | `5.1.2`, `16.3.3`, `8.0.0`, `14.6.14`, `31.0.1`, `26.6.11` (installed) | Frontend unit & interaction testing |
| `papaparse` (+ `@types/papaparse`) | Deferred to Milestone 9 | CSV plan import parsing |
| `recharts` | Deferred to Analytics phase | Charts when analytics is scheduled |
| `shadcn/ui` primitives | Deferred to Milestone 2+ | UI component primitives as interactive features are built |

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
  │  Calls db.read(|tx| ...) or db.transaction(|tx| ...) with stateless Clock
  ▼
Domain Logic (pure rules, state transitions, invariants)
  │  Receives ClockConfig / now_utc explicitly; zero rusqlite/Tauri/React dependencies
  ▼
SQLite Repository Modules (parameterized SQL + explicit version = version + 1 updates)
  │
  └─► On write commit: Rust emits `data-changed` with affected domain tags
        └─► Frontend TanStack Query invalidates matching query roots
```

### Strict Prohibitions

- **No SQL in React** and **no arbitrary SQL IPC** exposed to the frontend.
- **No authoritative business logic in TypeScript.**
- **No `rusqlite` or `tauri` inside `domain/`.**
- **Never hand-edit `src/lib/bindings.ts`:** Generated deterministically from `tauri-specta`.

---

## 3. SQLite Persistence, Concurrency & Integrity

### 3.1 Single WAL Connection (`Database`)

`infrastructure::db::Database` owns one `Mutex<rusqlite::Connection>` configured on startup with:
- `PRAGMA journal_mode = WAL;`
- `PRAGMA synchronous = NORMAL;`
- `PRAGMA foreign_keys = ON;`
- `PRAGMA busy_timeout = 5000;`

Operations on `Database`:
- **`db.read(|tx| ...)`:** Acquires the mutex, sets `PRAGMA query_only = ON` via an RAII drop guard (always restoring `PRAGMA query_only = OFF` on exit), opens a `TransactionBehavior::Deferred` read transaction so multi-query reads observe a single consistent SQLite snapshot, and runs `f(&tx)`.
- **`db.transaction(|tx| ...)`:** Acquires the mutex, opens `TransactionBehavior::Immediate` (`BEGIN IMMEDIATE`), commits only when `f(&tx)` returns `Ok`, and rolls back on `Err` or stack unwind.
- **Locking & poisoning rules:** Callers must never re-enter `Database` methods from inside a `read` or `transaction` closure (no nested locking). If a panic ever poisons the mutex, subsequent `Database` calls return `Err(AppError::DbError)` explicitly.
- **Async runtime bridge:** Commands execute synchronous `Database` calls inside `tauri::async_runtime::spawn_blocking` so UI/IPC threads never block.
- **Explicit Version Increments:** All mutable entity `UPDATE` statements explicitly set `updated_at = ?` and `version = version + 1` in repository SQL. SQLite `AFTER UPDATE` triggers are not used.

### 3.2 Transactional Overlap Protection for Time Logs (Milestone 3+)

Because SQLite lacks range-exclusion constraints, `TimerService` protects against overlapping timer runs and manual time entries by executing all `task_time_logs` writes inside `db.transaction` (`BEGIN IMMEDIATE`):
1. `BEGIN IMMEDIATE` acquires the write lock before reading existing logs.
2. Intervals use half-open `[start_at, end_at)` UTC bounds (`end_at > start_at` for manual entries; `end_at >= start_at` when stopping a timer). Back-to-back touching intervals (`10:00–10:30` and `10:30–11:00`) are valid.
3. Conflicts (`start_at < new_end AND (end_at IS NULL OR end_at > new_start)`) reject with `TIME_OVERLAP`, alongside partial unique index `ux_task_time_logs_single_active_timer`.

---

## 4. Data, Calendar & Time Conventions

| Concept | Convention | Notes |
|---|---|---|
| Primary Keys | UUIDv7 stored as `TEXT` | Generated in Rust (`uuid::Uuid::now_v7()`) |
| Instants | UTC ISO-8601 (`TEXT`) with ms | e.g., `2026-12-09T12:19:36.000Z` |
| Calendar Dates | Local `YYYY-MM-DD` (`TEXT`) | Never converted to UTC instants |
| All-Day Calendar Events | **Inclusive** `[start_date, end_date]` | Single-day event: `start_date == end_date` |
| Timed Calendar Events | Half-open `[start_at, end_at)` UTC | `end_at >= start_at` |
| Wall-Clock Times | Local `HH:MM` (`TEXT`) | Used for `planned_start` / `planned_end` / reminders |
| Booleans | `INTEGER` (`0` or `1`) | Enforced with `CHECK(col IN (0, 1))` |
| Enums | `TEXT` with `CHECK` constraints | Validated in both Rust and SQLite |
| Durations | Whole seconds (`INTEGER`) | Derived from logs where applicable |
| Soft Deletion | Nullable `deleted_at` (`TEXT`) | Excluded from standard queries |
| Record Versioning | `version INTEGER NOT NULL DEFAULT 1` | Incremented explicitly (`version = version + 1`) in Rust SQL |
| Device Identity | One UUID per installation | Generated on first init, stored in `app_settings` |
| Markdown Content | UTF-8 Markdown (`notes.body`) | Rendered safely in React (no raw unsanitized HTML) |

### Stateless `Clock` & Pure Logical Day

- `domain::clock::Clock` is stateless and exposes only `now_utc(&self) -> DateTime<Utc>` (`SystemClock` in production, `FakeClock` in tests).
- `ClockConfig { timezone, day_start_time }` is loaded from SQLite `app_settings` once per relevant use case/transaction and passed into pure domain functions (`ClockConfig::logical_day(now_utc)` / `compute_logical_day`).
- Logical Today = local date of `(current_local_time - configured_day_start)` (default `04:00` local time).

---

## 5. Eventing, State, Errors & Security

- **Events (`data-changed`):** Emitted after commit with affected domain keys (`settings` active in Milestone 1; `tasks`, `recurrence`, `habits`, `calendar`, `inbox`, `notes`, `areas`, `goals`, `milestones`, `projects`, `plans`, `timer`, `history` added with their features).
- **Frontend State:** `TanStack Query` caches backend data and invalidates on `data-changed`; `Zustand` holds ephemeral UI-only state; `react-hook-form` + `Zod` validate forms without replacing Rust authority.
- **Error Handling (`thiserror`):** Active Milestone 1 `ErrorCode` variants: `NOT_FOUND`, `VALIDATION`, `BACKUP_INVALID`, `DB_ERROR`, `MIGRATION_FAILED`, `IO_ERROR`. Feature-specific error codes (`INVALID_TRANSITION`, `TIME_OVERLAP`, `TIMER_ALREADY_RUNNING`, etc.) will be added alongside their respective milestones. Raw SQL, internal paths, and stack traces are never exposed in `ErrorPayload`.
- **Backup & Restore (M9.1):**
  - Uses `rusqlite::backup::Backup` under `Database`'s `Mutex<Connection>` (never raw copies of WAL files) and validates `PRAGMA integrity_check == 'ok'`.
  - Categories and filename prefixes in `app_data_dir/backups/`: `manual-*`, `auto-*`, `pre-migration-*`, `pre-import-*`, `pre-restore-*`.
  - Scheduled `auto-*` runs at most once per logical local day on app launch when `auto_backup_enabled = true` (no OS daemon).
  - Retention: `manual-*` never auto-deleted; `auto-*` pruned to `backup_retention_count`; `pre-migration-*`, `pre-import-*`, and `pre-restore-*` each keep bounded counts and protect the newest safety backup.
  - Restore validates SQLite format, integrity, core schema, and schema version `<=` supported migrations; warns if an active timer or in-progress work exists; creates a `pre-restore-*` backup; replaces the live connection in-place under lock; reconfigures pragmas; runs forward migrations if restoring an older supported DB; verifies post-restore integrity; and emits `data-changed` across all domains.
- **Plan Import/Export (M9.2):**
  - JSON envelope: `{ schemaVersion: 1, exportedAt, plan }`; unsupported versions fail with actionable errors.
  - CSV: flat row-per-task (`plan_title`, `plan_description`, `day_number`, `phase_title`, `phase_order`, `day_title`, `day_description`, `task_title`, `task_description`, `priority`, `estimated_minutes`, `task_notes`, `resources`) where `resources` is a JSON array string and empty days export one row with blank `task_title`.
  - Authoritative Rust validation shared by preview (line-numbered CSV / path-based JSON errors) and transactional commit; `pre-import` backup precedes write; imported plans default to `draft`; normalized title conflicts offer copy-with-editable-title or cancel (never silent overwrite).
- **Journal & History (M9.3–M9.4):**
  - Journal (`daily_reviews` + linked `notes` via `0012`) keys by logical local `YYYY-MM-DD`, enforces `expected_version` optimistic concurrency, and preserves notes on unlink or review soft-delete.
  - History aggregates bounded date-range queries across operational tables and `activity_events` with `limit`/`offset` pagination, domain/status filters, and stable-key deduplication.
- **Security:** Strict CSP enabled in `src-tauri/tauri.conf.json`. Only required capabilities (`core`, `opener`, and later scoped `dialog`/`fs`) enabled. Never enable shell or SQL plugins.

---

## 6. Performance Targets & Testing Strategy

- **Targets (post-implementation benchmarks):** Cold start `< 1.5 s` (Apple Silicon), Today view `< 100 ms` with 200 occurrences, 60-day plan import `< 2 s`, zero blocking SQLite I/O on the UI thread.
- **Tests:**
  - `cargo test` domain unit tests (logical-day DST/boundary rules, settings validation, error-payload sanitization)
  - `cargo test` SQLite integration tests (migrations, FKs, `CHECK` constraints, partial unique indexes, read-only snapshot enforcement, rollback on error, mutex poisoning handling, first-launch IANA timezone initialization & preservation, concurrent serialized writes & snapshot reads, online backup & integrity check)
  - `cargo clippy --all-targets -- -D warnings`
  - `pnpm build` (`tsc && vite build`) and `vitest` + Testing Library frontend tests

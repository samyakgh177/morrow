# AGENTS.md — Morrow Engineering & Agent Instructions

This document defines the permanent development rules, architectural boundaries, and workflow expectations for all coding agents and contributors working in the **Morrow** repository.

---

## 1. Before You Start (Mandatory Reading)

Before designing or implementing any feature, dependency change, or schema change, read the relevant project documentation:

1. [README.md](./README.md) — Repository overview and current project status.
2. [docs/PRODUCT_SPEC.md](./docs/PRODUCT_SPEC.md) — Product modules, workflows, and confirmed vs. pending behavioural requirements.
3. [docs/TECHNICAL_SPEC.md](./docs/TECHNICAL_SPEC.md) — Intended tech stack, data conventions, backend/frontend boundary, and constraints.
4. [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) — Layered architecture and proposed directory layout.
5. [docs/DATABASE_DESIGN.md](./docs/DATABASE_DESIGN.md) — Relational planning model and review/approval gate before migrations.
6. [docs/DEVELOPMENT_ROADMAP.md](./docs/DEVELOPMENT_ROADMAP.md) — Phased implementation milestones.
7. [docs/DECISIONS.md](./docs/DECISIONS.md) — Confirmed decisions and unresolved questions awaiting user approval.

**Rule:** Never guess or invent product behaviour, schema details, or architectural patterns when a requirement is marked as unapproved or unresolved in `docs/DECISIONS.md` or `docs/PRODUCT_SPEC.md`. Ask the user before proceeding.

---

## 2. Product Overview

**Morrow** is a local-first, offline-first personal productivity desktop application for macOS.

Core capabilities include:

- Daily planning and the **Today** dashboard
- One-time tasks (with explicit rollover policies) and recurring tasks
- Habits and frequency-aware progress/streak tracking
- Calendar (day, week, month) and standalone calendar events
- Quick Capture / Inbox
- Areas of life, goals, milestones, and projects
- Structured learning plans (phases, days, tasks, resources, independent sessions)
- Focus timers (one global active timer) and manual time tracking
- Daily reviews and immutable activity history
- Data import/export and safe SQLite backup/restore

The app must feel calm, polished, fast, and dependable—prioritizing clarity and practical daily execution over excessive gamification.

---

## 3. Technology Stack

### Current Repository Baseline

The starter repository currently contains:

- **Desktop shell:** Tauri 2 (`src-tauri/`)
- **Backend:** Rust (edition 2024) with `tauri`, `tauri-plugin-opener`, `serde`, `serde_json`
- **Frontend:** React 19, TypeScript, Vite, pnpm

### Intended Future Stack (Pending Compatibility Review & Approval)

- **Persistence:** SQLite via `rusqlite` (bundled) + `rusqlite_migration`
- **Identifiers & Time:** UUIDv7 (`uuid`), UTC instants and timezone-aware calendar dates (`chrono`, `chrono-tz`)
- **Errors & Typing:** `thiserror`, `tauri-specta` + `specta` for generated TypeScript bindings
- **Frontend Data & State:** TanStack Query (backend data), Zustand (UI-only state), Zod + `react-hook-form`
- **UI & Styling:** Tailwind CSS, shadcn/ui, Lucide icons
- **Utilities & Testing:** `date-fns`, Papa Parse, Recharts (analytics phase), `cargo test`, Vitest + Testing Library

Do **not** install new dependencies without following the Dependency Approval Rules below.

---

## 4. Architectural Boundaries (Non-Negotiable)

Morrow uses a **modular monolith** with strict separation of concerns:

```text
React Presentation (UI)
  ↓ (Generated TypeScript bindings)
Thin Tauri Command Handlers
  ↓
Application Services / Use Cases (Transactions & Orchestration)
  ↓
Domain Layer (Entities, Value Objects, Pure Business Rules, Repository Traits)
  ↓
Infrastructure Layer (SQLite Repositories, Migrations, Clock, UUID, Backups, FS)
```

### Mandatory Rules

1. **Keep layers separate:** Domain, application, infrastructure, Tauri interface, and React presentation must remain cleanly decoupled.
2. **Rust owns all SQLite access:** Never put SQL queries in React components, hooks, or frontend services. Never open SQLite from the frontend.
3. **Never expose arbitrary SQL execution** (e.g., no generic SQL plugin or raw query command) to the frontend.
4. **No business rules in the UI:** Task rollover, recurrence generation, habit streak/target evaluation, goal progress derivation, timer rules, and plan progression live in Rust domain/application layers—not in React.
5. **Thin Tauri commands:** Command handlers only deserialize/validate inputs, invoke an application service, and return typed, user-safe results.
6. **Use parameterized SQL queries:** Never interpolate user input into SQL strings.
7. **Transactions for multi-record mutations:** Any operation modifying multiple related records must run atomically inside one application-service transaction.
8. **Preserve historical records:** Editing recurring rules, habits, or learning plans must never rewrite historical execution snapshots or past logs.
9. **Prefer archival or soft deletion (`deleted_at`)** over hard cascading deletes whenever deleting a record would destroy history.
10. **Timestamps and dates:** Store instants as UTC ISO-8601 strings (millisecond precision) and calendar dates as local `YYYY-MM-DD` strings. Never convert pure calendar dates into UTC timestamps.
11. **Injectable `Clock` abstraction:** All time-dependent domain/application logic must accept an injected `Clock` (providing current UTC instant and configured timezone). Never call `Utc::now()` or system clocks directly inside domain logic.
12. **Idempotent generation:** Recurrence occurrence generation and plan day/task generation must be idempotent and protected by unique constraints.
13. **Distinct domain concepts:** Keep recurring tasks separate from habits, calendar events separate from tasks, and goals separate from projects.
14. **Independent plan progression:** Learning plan progression must never advance automatically just because calendar days pass.
15. **Local-only initial scope:** Do not introduce cloud services, user accounts, authentication, Next.js, PostgreSQL, or active synchronization in the MVP. Keep repository traits and schema boundaries clean for potential future sync compatibility.
16. **Avoid premature abstraction:** Do not introduce unnecessary frameworks, layers, or dependencies.
17. **Never silently alter requirements:** Ask before changing established product behaviour or architectural constraints.
18. **Keep docs synchronized:** Update `docs/` whenever an approved architectural or product decision changes.

---

## 5. Product Behaviour Constraints

Every implementation must uphold these invariants:

- **Tasks:** A task execution is either `manual`, `plan`, or `recurring`—never both plan and recurring.
- **Rollover isolation:** Normal task rollover applies only to eligible unfinished tasks according to policy (`carry_forward`, `ask`, `never`). It must **never** roll over recurring task occurrences or habit logs.
- **Global single timer:** Only one active running timer is allowed across the entire database (enforced by a partial unique index).
- **Restart resilience:** Timer state is persisted in SQLite (`task_time_logs`) and survives app restarts; the frontend only renders elapsed time.
- **Time logs:** Manual time entries are supported and must not overlap any other non-deleted time entry.
- **Logical-day boundary:** Default is `04:00` local time and must be user-configurable. Logical Today = local date of `(current local time - configured day start)`.
- **Recurrence invariants:** Occurrences must never duplicate for the same definition and scheduled date; editing a rule preserves completed/historical occurrences.
- **Habits:** Support `boolean`, `numeric`, and `duration` tracking. Streaks must reflect the habit's configured frequency and rest days, not naive consecutive calendar days.
- **Learning plans:** Missing a calendar day never auto-advances a plan. Editing a plan does not alter historical task execution snapshots.
- **Safe backups:** Backups must use SQLite's online backup API (or an equally safe transactional mechanism)—never a raw filesystem copy of an active WAL-mode database.

---

## 6. Coding Conventions

### Rust (`src-tauri/`)

- **Error handling:** Use `thiserror` with a shared typed application error enum. Map internal DB/IO errors safely; never leak raw SQL, file paths, or secrets to the UI.
- **Concurrency & blocking:** Run synchronous SQLite work off the UI/async runtime thread (e.g., via `tokio::task::spawn_blocking` / Tauri async commands).
- **Commands:** Use `snake_case` in Rust (`camelCase` in generated TS bindings via `tauri-specta`). Never hand-edit generated binding files.
- **Domain purity:** Domain modules must have zero dependencies on Tauri, SQLite, filesystem APIs, or wall-clock singletons.
- **IDs:** Generate UUIDv7 identifiers in Rust application/infrastructure code, never SQLite `AUTOINCREMENT` IDs.

### TypeScript / React (`src/`)

- **Strict TypeScript:** Keep `"strict": true`, `noUnusedLocals`, and `noUnusedParameters` enabled. Avoid `any`.
- **State boundaries:** Use TanStack Query for backend data invalidated by backend `data-changed` events; use Zustand strictly for ephemeral UI state (selected date, open drawer, filters).
- **Validation:** Use Zod schemas for form/UI input validation (`react-hook-form`), while treating Rust validation as authoritative.
- **Formatting & clarity:** Keep components focused on presentation, accessibility, and keyboard-friendly UX.

### SQL & Migrations

- All schema changes require versioned, transactional SQL migrations.
- Never modify an already-released migration; add a new migration instead.
- Enforce integrity in SQLite with `PRAGMA foreign_keys = ON`, `CHECK` constraints, and partial unique indexes.
- Soft-deleted rows (`deleted_at IS NOT NULL`) must be excluded from standard queries.

---

## 7. Testing Expectations

- **Domain unit tests (`cargo test`):** Required for status transitions, rollover eligibility, recurrence math (including DST, leap years, month-end), habit streaks, goal progress, plan progression, logical-day calculation, and timer math.
- **Infrastructure integration tests (`cargo test`):** Required for migrations, foreign keys, unique indexes, CHECK constraints, transaction rollbacks, soft deletion, and backup/restore.
- **Service scenario tests (`cargo test`):** End-to-end use-case tests using an injected fake `Clock` and in-memory SQLite covering all critical scenarios listed in `docs/TECHNICAL_SPEC.md`.
- **Frontend tests (Vitest + Testing Library):** Component and interaction tests for task rows, Quick Capture, calendar navigation, habit logging, plan editing, and keyboard flows.
- **Regression rule:** Every bug fix must include a test that fails before the fix and passes after it.

---

## 8. Security Requirements

- **Least-privilege Tauri capabilities:** Enable only required capabilities (`core`, scoped `dialog`, scoped `fs`, `opener` for external URLs).
- **Forbidden capabilities:** Do **not** enable shell execution plugins, arbitrary SQL plugins, or unrestricted filesystem access.
- **CSP:** Configure and maintain a strict Content Security Policy in `tauri.conf.json` before shipping features (replace the starter `"csp": null`).
- **Input validation:** Validate all command payloads in Rust regardless of frontend Zod validation.
- **Safe error messages:** Return typed error codes and user-friendly messages without exposing internal stack traces or raw SQLite errors.

---

## 9. Dependency Approval Rules

1. **Ask before adding dependencies:** Do not install Cargo crates or npm/pnpm packages without reviewing compatibility and getting user approval (especially given React 19, Vite 8, TypeScript 6, and Rust edition 2024 in the starter repo).
2. **Justify every addition:** State why an existing standard library or approved dependency cannot cover the need.
3. **Check bundle and offline impact:** Reject dependencies requiring network calls at runtime, telemetry, or heavy unrequested runtimes (e.g., Next.js, Postgres clients).

---

## 10. Git & Change-Management Rules

1. **Inspect before editing:** Always inspect affected files and existing conventions before making changes.
2. **Scope discipline:** Keep changes focused on the approved milestone or task. Do not bundle unrelated refactors or unrequested features.
3. **Ask before changing architecture or product behaviour:** Any deviation from `docs/PRODUCT_SPEC.md`, `docs/ARCHITECTURE.md`, or `docs/DATABASE_DESIGN.md` requires explicit user approval and a corresponding update to `docs/DECISIONS.md`.
4. **Migration safety:** Do not create or run SQL migrations until `docs/DATABASE_DESIGN.md` is reviewed and approved. Never alter applied migrations once released.
5. **Preserve existing comments and unrelated working code** unless explicitly asked to change them.
6. **Verify before reporting:** Run the relevant checks (`cargo test`, `pnpm build`, Vitest) after edits and report exact observed results without exaggeration.

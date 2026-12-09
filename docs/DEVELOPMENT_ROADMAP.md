# Development Roadmap — Morrow

This roadmap defines an incremental, milestone-driven build order. **Implementation must not begin until the Pre-Implementation Gate (Gate 0) is approved.**

---

## Gate 0 — Specification, Dependency & Schema Approval (Current Phase)

- [x] Establish permanent agent rules and foundational docs (`AGENTS.md`, `README.md`, `docs/*`)
- [ ] Resolve open product & architectural questions in [docs/DECISIONS.md](./DECISIONS.md)
- [ ] Complete compatibility review and approve Rust/npm dependencies (React 19, Vite 8, TypeScript 6, Rust 2024)
- [ ] Review and approve the complete SQLite relational schema (including all un-drafted tables in [docs/DATABASE_DESIGN.md](./DATABASE_DESIGN.md))

**Exit Criteria:** Approved architecture layout, dependency list, and complete SQL schema ready for initial migrations.

---

## Milestone 1 — Foundation & Database Setup

- Configure approved Rust & frontend dependencies (`rusqlite` bundled, `rusqlite_migration`, `uuid`, `chrono`, `chrono-tz`, `thiserror`, `tauri-specta`, Tailwind, `shadcn/ui`, TanStack Query, Zustand, Zod, Vitest)
- Implement strict CSP in `src-tauri/tauri.conf.json` and review Tauri capabilities
- Implement `Clock` trait (system clock + fake test clock), `IdGenerator` (UUIDv7), and `AppError`
- Author and test consolidated initial SQLite migrations (`PRAGMA foreign_keys = ON`, `WAL` mode, versioned triggers/indexes)
- Establish repository traits, SQLite repository pattern, `spawn_blocking` runner, and `data-changed` event plumbing
- Generate initial TypeScript command bindings (`tauri-specta`) and build the calm application shell + design tokens

**Exit Criteria:** App launches cleanly on macOS with a tested SQLite database, working migrations, typed IPC bindings, and navigation shell.

---

## Milestone 2 — Core Tasks, Today Dashboard & Inbox

- Implement `TaskService`, `RolloverService`, and `InboxService`
- Manual task CRUD, validated status transitions (`todo`, `in_progress`, `done`, `cancelled`), priorities, scheduling, and soft deletion
- Immutable `task_events` audit logging (`rescheduled`, `carried_over`, `carry_dismissed`, etc.)
- Configurable logical-day boundary (default `04:00` local time) and explicit manual task rollover (`carry_forward`, `ask`, `never`)
- Quick Capture / Inbox capture, triage, and conversion into tasks with preserved capture history
- **Today** dashboard primary view (carrying forward, scheduled timeline, unscheduled tasks, quick add)

**Exit Criteria:** Morrow is usable end-to-end for daily one-time task management and quick capture.

---

## Milestone 3 — Focus Timer & Time Tracking

- Implement `TimerService` and `task_time_logs` repository
- Enforce single global active timer via partial unique index and transactional checks
- Auto-transition `todo` tasks to `in_progress` on timer start; auto-stop timer on task completion or cancellation
- Pause (close log) and resume (open new log) workflows
- Manual time entry creation/editing with strict non-overlap validation
- Running timer UI (display-only clock refreshed from persisted `start_at`) and restart recovery tests

**Exit Criteria:** Time tracking is accurate, overlap-free, and survives app restarts/crashes.

---

## Milestone 4 — Recurring Tasks

- Implement `RecurrenceService` and pure domain recurrence engine (`daily`, `weekly`, `monthly`, `yearly`, `interval`)
- Deterministic, timezone-aware occurrence generation across DST boundaries, leap years, and month-ends (30-day rolling horizon)
- Idempotency guarantees via partial unique index
- Series lifecycle (`active`, `paused`, `ended`)
- Missed-occurrence handling (`keep_as_missed`, `skip`, `ask`)—strictly isolated from normal task rollover
- Scoped rule edits (*this occurrence*, *this & future*, *entire series future only*) preserving completed/historical occurrences
- Dedicated visual distinction in Today and recurring management views

**Exit Criteria:** Recurring tasks generate reliably without duplicates, never leak into ordinary rollover, and preserve history on edits.

---

## Milestone 5 — Calendar & Events

- Implement `CalendarService` and `calendar_events` repository
- Standalone calendar events (all-day and timed, colour, location, optional links, explicit event-to-task conversion)
- Calendar Day, Week, and Month views displaying manual tasks, recurring occurrences, plan tasks, events, and habit indicators
- Drag/move and reschedule interactions updating existing occurrences cleanly (no duplicates)

**Exit Criteria:** Tasks and standalone events can be viewed and scheduled across Day, Week, and Month views.

---

## Milestone 6 — Habits

- Implement `HabitService`, `habits`, and `habit_logs` repositories
- Support `boolean`, `numeric`, and `duration` tracking types with multiple logs per day aggregated into daily summaries
- Support daily, selected weekday, X-per-week, X-per-month, and custom intervals with targets and rest days
- Frequency-aware streak calculation in pure domain code (never naive consecutive-day math, never rolled over)
- Habits view and Today dashboard habit checklist integration

**Exit Criteria:** Daily and weekly habits track accurately and independently from tasks.

---

## Milestone 7 — Areas, Goals, Milestones & Projects

- Implement `AreaService`, `GoalService`, `MilestoneService`, and `ProjectService`
- Area CRUD & non-destructive archival
- Goal CRUD, statuses, milestones (`todo`..`cancelled`), and derived progress calculation
- Project CRUD and many-to-many `goal_projects` links
- Task, recurring task, habit, and event linking to areas, goals, and projects
- Dedicated Areas, Goals, and Projects screens

**Exit Criteria:** Daily work connects cleanly to long-term goals and life areas without clutter or mandatory hierarchy.

---

## Milestone 8 — Structured Learning Plans

- Implement `PlanService` and `PlanExecutionService`
- Plan CRUD (metadata, phases, ordered days, plan tasks, multiple resources per task)
- Concurrent plan enrollments and explicit day session lifecycle (`active` → `closed` → user advances)
- Plan-to-task execution generation with full historical snapshots on `task_executions`
- Plan editing scopes (*plan only*, *plan + open session*) leaving historical snapshots untouched
- Plan editor UI and active plan progression views

**Exit Criteria:** Multiple structured learning plans run independently and integrate seamlessly into Today.

---

## Milestone 9 — Import, History, Daily Review & Backups

- CSV (Papa Parse + Zod preview) and JSON plan import/export
- History view combining completed/unfinished tasks, carried-forward items, missed/skipped recurrences, habit logs, events, and time tracked
- Daily Review workflow (*What went well?*, *What should change?*, notes)
- Safe online SQLite backup (`rusqlite::backup::Backup`), automatic backup triggers (pre-migration, pre-import, pre-restore, scheduled), integrity-checked restore flow, and portable JSON export/import
- Comprehensive scenario test suite covering all 20 critical automated scenarios

**Exit Criteria:** User data is auditable, portable, and protected by verified online backup and restore.

---

## Milestone 10 — Polish & macOS Release Preparation

- Comprehensive keyboard shortcuts & command palette polish
- Accessibility audit and calm UI/motion refinement
- Performance profiling against targets (cold start `< 1.5s`, Today `< 100ms`, 60-day import `< 2s`)
- Scoped Tauri capabilities audit & final CSP verification
- macOS application bundling, signing/notarization setup (if distributing), and sustained daily dogfooding

**Exit Criteria:** Release-ready macOS desktop MVP meeting all acceptance criteria.

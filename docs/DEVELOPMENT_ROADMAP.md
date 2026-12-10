# Development Roadmap — Morrow

This roadmap defines an incremental, milestone-driven build order. **M1–M8 are completed; M9 is specified and next for implementation.**

---

## Gate 0 — Final Documentation, Schema & Compatibility Review (Approved)

- [x] Establish permanent agent rules and foundational docs (`AGENTS.md`, `README.md`, `docs/*`)
- [x] **Gate 0A:** Record all Milestone 1 decisions in [docs/DECISIONS.md](./DECISIONS.md) (no unresolved blockers for Milestone 1)
- [x] **Gate 0B:** Complete and integrity-review the 26-table relational model in [docs/DATABASE_DESIGN.md](./DATABASE_DESIGN.md)
- [x] **Gate 0C:** Complete read-only Rust/npm dependency compatibility audit in [docs/TECHNICAL_SPEC.md](./TECHNICAL_SPEC.md)
- [x] **Final User Approval:** Signed off to begin Milestone 1

**Exit Criteria:** Approved 26-table schema, dependency list, and architecture ready for Milestone 1.

---

## Milestone 1 — Foundation & Database Setup (Completed)

- Install approved Milestone 1 Rust & frontend dependencies (`rusqlite` 0.43.0 bundled+backup, `rusqlite_migration` 2.9.0, `r2d2` + `r2d2_sqlite`, `uuid` 1.29.3, `chrono`, `chrono-tz`, `thiserror`, `tauri-specta = "=2.0.0-rc.30"` + `specta = "=2.0.0-rc.29"` + `specta-typescript = "0.0.16"`, Tailwind v4, `shadcn/ui`, TanStack Query, Zustand, Zod, `react-hook-form`, Vitest)
- Run compile + TypeScript binding-generation smoke test for `tauri-specta 2.0.0-rc.30` (if it fails, apply the approved fallback to hand-written typed IPC wrappers)
- Configure strict CSP in `src-tauri/tauri.conf.json` and update window metadata (`Morrow`)
- Implement `Clock` trait (system + fake clock), `IdGenerator` (UUIDv7), and `AppError`
- Implement SQLite WAL manager (serialized `BEGIN IMMEDIATE` writer + separate read-only `r2d2_sqlite` pool), `spawn_blocking` bridge, explicit `UnitOfWork` transaction abstraction, and explicit `version = version + 1` repository update pattern
- Author and test consolidated initial SQLite migrations (`0001`–`0006`) covering all 26 tables + `app_settings` seed, including constraint/FK/index integration tests
- Wire `data-changed` invalidation and build the calm React application shell

**Exit Criteria:** App launches cleanly on macOS with a tested 26-table SQLite database, WAL reader/writer separation, verified IPC bindings, and navigation shell.

---

## Milestone 2 — Core Tasks, Today Dashboard, Upcoming, Inbox & Notes (Completed)

- Implement `TaskService`, `RolloverService`, `InboxService`, and `NoteService`
- Manual task CRUD, validated status transitions (`todo`, `in_progress`, `done`, `cancelled`), priorities, scheduling, and soft deletion
- Immutable `task_events` audit logging (`rescheduled`, `carried_over`, `carry_dismissed`, etc.)
- Configurable logical-day boundary (default `04:00` local time) and explicit manual task rollover (`carry_forward`, `ask`, `never`)
- Quick Capture / Inbox capture, triage, and conversion into tasks or Markdown notes with preserved capture history
- Dedicated **Notes** view (safe Markdown rendering, pinning, archival) and contextual Notes access in Inbox
- **Today** dashboard (`timeline` and `grouped_by_plan` layout foundations) and **Upcoming** forward-looking view

**Exit Criteria:** Morrow is usable end-to-end for daily one-time tasks, upcoming schedule, quick capture, and Markdown notes.

---

## Milestone 3 — Focus Timer & Time Tracking (Completed)

- Implement `TimerService` and `task_time_logs` repository
- Enforce single global active timer via partial unique index and serialized `BEGIN IMMEDIATE` transactions
- Auto-transition `todo` tasks to `in_progress` on timer start; auto-stop timer on task completion or cancellation
- Pause (close log) and resume (open new log) workflows
- Manual time entry creation/editing using half-open `[start_at, end_at)` intervals with strict transactional non-overlap validation
- Running timer UI (display-only clock refreshed from persisted `start_at`) and restart/concurrency recovery tests

**Exit Criteria:** Time tracking is accurate, overlap-free under concurrency, and survives app restarts/crashes.

---

## Milestone 4 — Recurring Tasks (Completed)

- Implement `RecurrenceService` and pure domain recurrence engine (`daily`, `weekly`, `monthly`, `yearly`, `interval`)
- Deterministic, timezone-aware occurrence generation across DST boundaries, leap years, and month-ends (30-day rolling horizon)
- Idempotency guarantees via `ux_task_executions_recurring_origin` on `(recurring_task_id, original_date)` across both active and soft-deleted rows (plus `restore_task` recovery)
- Series lifecycle (`active`, `paused`, `ended`)
- Missed-occurrence handling (`keep_as_missed`, `skip`, `ask`) evaluated at the `04:00` (configured day-start) logical-day boundary, with recovery transitions (`missed` → `done` or `skipped`) recorded in `task_events`
- Scoped rule edits (*this occurrence*, *this & future*, *entire series future only*) preserving completed/historical occurrences
- Dedicated visual distinction in Today and Upcoming views

**Exit Criteria:** Recurring tasks generate reliably without duplicates (even after soft deletion), never leak into ordinary rollover, and preserve history.

---

## Milestone 5 — Calendar & Events (Completed)

- Implement `CalendarService` and `calendar_events` repository (supporting timed UTC `[start_at, end_at)` events and **inclusive** `[start_date, end_date]` local-date all-day events)
- Standalone calendar events (all-day and timed, colour, location, optional links, explicit event-to-task conversion)
- Calendar Day, Week, and Month views displaying manual tasks, recurring occurrences, plan tasks, events, and habit indicators
- Drag/move and reschedule interactions updating existing occurrences cleanly (no duplicates)

**Exit Criteria:** Tasks and standalone events can be viewed and scheduled across Day, Week, and Month views without off-by-one all-day bugs.

---

## Milestone 6 — Habits (Completed)

- Implement `HabitService`, `habits`, and `habit_logs` repositories
- Support `boolean`, `numeric`, and `duration` tracking types with multiple `'completed'` logs per day for `numeric`/`duration` aggregated against targets and `min_threshold`, while enforcing single `boolean` completion and `ux_habit_logs_single_skip_or_rest` per day
- Support daily, selected weekday, X-per-week, X-per-month, and custom intervals with `rest_days_json`, explicit `completed`/`skipped`/`rest` logs, and optional `area`/`goal`/`project` links
- Frequency-aware streak calculation in pure domain code (never naive consecutive-day math, never rolled over)
- Habits view and Today dashboard habit checklist integration

**Exit Criteria:** Daily and weekly habits track accurately and independently from tasks.

---

## Milestone 7 — Areas, Goals, Milestones & Projects (Completed)

- Implement `AreaService`, `GoalService`, `MilestoneService`, and `ProjectService`
- Area CRUD & non-destructive archival
- Goal CRUD, statuses, milestones (`todo`..`cancelled`), and derived progress (`milestones`, `project_based`, `numeric`, `manual`)
- Project CRUD and many-to-many `goal_projects` links
- Linking tasks, recurring tasks, habits, events, and contextual Markdown notes to areas, goals, and projects
- Dedicated Areas, Goals, and Projects screens

**Exit Criteria:** Daily work and notes connect cleanly to long-term goals and life areas without clutter or mandatory hierarchy.

---

## Milestone 8 — Structured Learning Plans (Completed)

- Implement `PlanService` and `PlanExecutionService`
- Greenfield plan CRUD (metadata, `phase_title`/`phase_order` on `plan_days`, ordered days, plan tasks, multiple resources per task)
- Concurrent plan enrollments and explicit day session lifecycle (`active` → `closed` → user advances), enforced structurally via composite `(id, plan_id)` foreign keys on `plan_day_sessions`
- Plan-to-task execution generation with full historical snapshots on `task_executions`; unfinished plan tasks stay associated with their original plan day in the active **Plan Session** panel (not auto-surfaced in **Today**)
- Plan editing scopes (*plan only*, *plan + open session*) leaving historical snapshots untouched
- Plan editor UI, active Plan Session panel, and Today `grouped_by_plan` integration

**Exit Criteria:** Multiple structured learning plans run independently with cross-plan DB integrity and snapshot isolation.

---

## Milestone 9 — Import, History, Journal & Backups (Completed; see [docs/M9_PLAN.md](./M9_PLAN.md))

- **M9.1 — Backup & Restore:** Manual, once-per-logical-day scheduled (`auto-*`), `pre-migration-*`, `pre-import-*`, and `pre-restore-*` online SQLite backups (`rusqlite::backup::Backup`) in `app_data_dir/backups/`, category-scoped retention pruning, integrity & schema-version validation, safe in-place WAL restore with active-timer warning, and Settings UI.
- **M9.2 — Plan Import & Export:** Versioned JSON (`schemaVersion: 1`) and flat row-per-task CSV (with JSON-array `resources` cells) plan import/export, shared Rust preview/commit validation, normalized duplicate-title copy/cancel resolution, `draft` default, and pre-import backup.
- **M9.3 — Journal:** Logical-day reflection view backed by `daily_reviews` + linked Markdown `notes` (`0012_journal_note_links.sql`), optimistic concurrency, and note link/unlink without deleting notes.
- **M9.4 — History:** Read-only chronological operational archive with bounded date-range queries, domain/status filters, deduplicated events, pagination, and source navigation.
- **Explicit M9 Exclusions:** No cloud sync, third-party app imports, full-workspace JSON export/import, merge-in-place plan import, custom project weighting, or OS backup daemon.

**Exit Criteria:** User data is auditable, plans are portable via CSV/JSON, daily reflection is linked to Markdown notes, and workspace recovery is protected by verified online backup and restore.

---

## Milestone 10 — Polish & macOS Release Preparation (M10A–M10E Local Packaging Complete; Signing & Manual GUI QA Pending)

- **M10A:** Release readiness audit completed.
- **M10B:** Performance benchmarks verified (`docs/M10_PERFORMANCE.md`).
- **M10C:** Shared `Dialog`/`Drawer` focus trapping & `PlanImportModal` accessibility completed (`docs/M10_ACCESSIBILITY_CHECKLIST.md`).
- **M10D:** `Cargo.toml`, `tauri.conf.json`, `Entitlements.plist`, and `docs/MACOS_RELEASE.md` configured for Apple Silicon (`minimumSystemVersion: "13.0"`).
- **M10E:** Unsigned local `Morrow.app` (`11.01 MiB`) and `Morrow_0.1.0_aarch64.dmg` (`4.68 MiB`) built and verified (cold-start median `262.2 ms`, worst `895.7 ms`). Signing/notarization and interactive GUI smoke/VoiceOver walkthroughs remain before public distribution.

**Exit Criteria:** Release-ready macOS desktop MVP meeting all acceptance criteria.

---

## Milestone 11 — Visual Design & Experience Polish (Completed — M11A–M11E)

- **M11A–M11E:** Semantic light/dark CSS token system, shared UI primitives, feature-wide visual redesign, GPU-composited motion with `prefers-reduced-motion` support, global shortcuts & Command Palette (`⌘K`), and route-level lazy loading.
# Product Specification — Morrow

**Status:** M1–M8 Implemented; M9 Specified (Ready for Implementation)
**Target Platform:** macOS desktop first  
**Data Strategy:** Local-first, offline-first, single-device initially  

---

## 1. Product Vision & Principles

**Morrow** is a calm, fast, dependable personal productivity desktop application for macOS. It is a greenfield application unifying daily execution, recurring responsibilities, habits, calendars, quick capture, Markdown notes, projects, long-term goals, structured learning plans, time tracking, and daily reflection in one offline-first workspace.

### Core Product Principles

1. **Daily-first:** **Today** is the primary landing experience—showing immediately what matters today without visual clutter.
2. **Clarity over gamification:** Practical daily execution takes priority over badges, XP, or noisy rewards.
3. **Local-first & offline-capable:** Every workflow functions with zero internet connectivity.
4. **One source of truth:** Completing or rescheduling a task in Today, Calendar, Project, or Plan views reflects the exact same state everywhere.
5. **Distinct domain concepts:** One-time tasks, recurring tasks, habits, calendar events, notes, goals, projects, areas, and learning plans remain distinct entities rather than being flattened into one overloaded model.
6. **Explicit rollover:** Unfinished tasks follow explicit, predictable rollover policies—never silent surprises.
7. **Independent plan progression:** Learning plans advance only when the user closes/advances sessions, never automatically because calendar days pass.
8. **History preservation:** Editing a plan, recurrence rule, or habit must never rewrite historical execution snapshots or past logs.
9. **Reliable time tracking:** Timers survive app restarts and never rely on a frontend clock.

---

## 2. Scope

### 2.1 Initial Release Scope (Confirmed)

- **Today Dashboard:** Daily command center combining scheduled timeline, unscheduled tasks, carried-forward items, recurring tasks due today, active-session plan tasks, habits, calendar events, active focus timer, and daily review entry. Supports `timeline` and `grouped_by_plan` layouts.
- **Upcoming:** Forward-looking chronological view of scheduled manual tasks, generated upcoming recurring occurrences (within the rolling horizon), and upcoming calendar events beyond Today.
- **Tasks:** One-time manual tasks with statuses (`todo`, `in_progress`, `done`, `cancelled`), priorities (`low`, `medium`, `high`, `urgent`), scheduling, estimates, notes, and configurable rollover policies (`carry_forward`, `ask`, `never`).
- **Recurring Tasks:** First-class series definitions and rules (`daily`, `weekly`, `monthly`, `yearly`, `interval`) generating independent, non-duplicating occurrences (`(recurring_task_id, original_date)` across active and soft-deleted rows) with configurable missed-occurrence policies (`keep_as_missed`, `skip`, `ask`) evaluated at the `04:00` (configurable) logical-day boundary.
- **Calendar:** Day, Week, and Month views displaying scheduled tasks, recurring occurrences, plan tasks, standalone calendar events (including inclusive local-date all-day events), and habit indicators.
- **Habits:** Behaviour tracking (`boolean`, `numeric`, `duration`) across daily, selected-weekday, weekly/monthly target, and custom-interval frequencies, with minimum completion thresholds, rest days, frequency-aware streaks, multiple daily entries for `numeric`/`duration`, and optional links to an `area`, `goal`, or `project`.
- **Quick Capture & Inbox:** Frictionless capture (`task`, `idea`, `note`, `reminder`) with later triage and traceable conversion into tasks, projects, goals, notes, or calendar events.
- **Notes:** Dedicated **Notes** view plus contextual access from Inbox, Areas, Projects, and Goals, storing Markdown content (`body`) with pinning, archival, and soft deletion.
- **Areas, Goals, Milestones & Projects:** Hierarchical and cross-linked long-term organization without forcing every task to belong to a hierarchy. Goals support `milestones`, `project_based`, `numeric`, and `manual` progress tracking.
- **Structured Learning Plans:** Multi-day, multi-phase (`phase_title` and `phase_order` on `plan_days`) plans designed cleanly from scratch with tasks and multiple resources per task, independent enrollments/sessions, and CSV/JSON import/export.
- **Focus Timer & Time Tracking:** Single global active timer across the app, restart recovery, and non-overlapping manual time entries.
- **History & Journal:**
  - **History:** Full cross-entity chronological operational audit view of past days (completed/unfinished tasks, carried-forward items, missed/skipped recurrences, habit logs, calendar events, time tracked, and daily reviews).
  - **Journal:** Focused daily reflection view centered on `daily_reviews` (*What went well?*, *What should change?*, reflection notes) and linked Markdown notes per logical day.
- **Settings & Data Safety:** Logical-day boundary configuration (default `04:00` local time), themes, online SQLite backup/restore (manual, scheduled daily, pre-migration, pre-import, pre-restore), and CSV/JSON learning-plan import/export.

### 2.2 Explicitly Out of Scope Initially (Confirmed)

- Web application (e.g., Next.js) or mobile applications
- Cloud synchronization, multi-device sync, user accounts, or authentication
- Remote databases (e.g., PostgreSQL)
- AI plan conversion or AI task classification
- External calendar sync (Google/Apple Calendar)
- Shared projects or multi-user collaboration
- Push notifications
- Advanced analytics dashboards (deferred past MVP)
- Automatic financial tracking

---

## 3. Product Modules & Behavioural Requirements

### 3.1 Logical Day & Time Semantics

- **Default logical-day boundary:** `04:00` local time (user-configurable in Settings).
- **Logical Today:** `local date of (current local time - configured day start)`. For example, at `01:30` on Tuesday with a `04:00` boundary, logical Today is still Monday.
- **Calendar date integrity:** Calendar dates (including all-day calendar events) are stored and computed as local `YYYY-MM-DD` dates, never converted to UTC instants, and date arithmetic uses calendar-day operations to handle Daylight Saving Time transitions cleanly.

### 3.2 Today Dashboard & Upcoming

The **Today** landing screen surfaces:
1. Current logical date and daily progress summary.
2. Carried-forward tasks (or pending `ask` rollover prompts).
3. Scheduled task timeline.
4. Unscheduled tasks assigned to Today.
5. Recurring tasks due today.
6. Habit checklist and target progress.
7. Calendar events for today.
8. Active global focus timer.
9. Daily review entry point.

- **Layout modes (`today_layout`):**
  - `timeline`: Orders timed items chronologically alongside unscheduled Today items, habits, and events.
  - `grouped_by_plan`: Groups Today's active plan-sourced tasks under their respective Plan / Day Session header while rendering manual tasks, recurring tasks due today, habits, and calendar events in their own distinct sections.
- **Visual distinction rule:** Normal tasks, recurring task occurrences, plan tasks, habit indicators, and calendar events must remain visually distinct and must not be flattened into identical rows.
- **Upcoming view:** Displays future-scheduled manual tasks, generated upcoming recurring occurrences across the rolling horizon (e.g., 30 days), and future calendar events beyond logical Today.

### 3.3 Tasks & Rollover

- **Statuses:** `todo`, `in_progress`, `done`, `cancelled` (plus `missed` and `skipped` exclusively for recurring occurrences). Completed tasks can be reopened. Completing or cancelling a task stops any running timer on it.
- **Priorities:** `low`, `medium`, `high`, `urgent`.
- **Sources:** Exactly one of `manual`, `plan`, or `recurring` per task occurrence.
- **Rollover policies:** `carry_forward` (default for ordinary manual tasks), `ask`, `never`.
  - `auto_rollover_enabled` (`true` by default): when `false`, automatic rollover does not automatically carry forward `carry_forward` tasks, while pending `ask` prompts (and `carry_forward` prompts when `ask_before_carry_forward` is `true`) continue to surface and explicit user confirmation still carries tasks forward.
  - `ask_before_carry_forward` (`false` by default): tasks with `ask` always prompt; when `ask_before_carry_forward` is `true`, overdue `carry_forward` tasks also prompt instead of moving automatically.
  - `carry_forward`: moves eligible unfinished manual occurrences to logical Today while preserving `original_date`, clearing `planned_start`/`planned_end`, appending `sort_order` to the end of logical Today, and recording a `carried_over` audit event.
  - `ask`: leaves the occurrence on its original date until the user confirms carrying it forward (same move + `carried_over` event) or dismisses it (`carry_dismissed` event scoped to `(task_id, overdue_scheduled_date)`, suppressing re-prompts for that overdue date unless manually rescheduled to another date).
  - `never`: retains the occurrence on its original date without prompting.
  - Manual date changes record a `rescheduled` event, not `carried_over`.
  - Future-scheduled tasks never roll backward.
- **Critical rollover exception:** Rollover applies only to ordinary `manual` tasks; recurring task occurrences, plan tasks, and habit logs are **never** eligible for normal task rollover.

### 3.4 Recurring Tasks

- **Structure:** Separate reusable `recurring_task` definition, `recurrence_rule`, and generated `task_execution` occurrences.
- **Frequencies:** `daily`, `weekly`, `monthly`, `yearly`, `interval` (supporting weekdays, selected weekdays, every N days/weeks/months, specific day of month, last day of month, end date, and max occurrence count).
- **Series lifecycle:** `active`, `paused`, `ended`. Paused and ended series generate no new occurrences; existing occurrences remain intact.
  - **End series:** Marks the series definition `ended`, records a lifecycle audit event, stops future occurrence generation, and preserves **all** existing occurrences (past and future), time logs, and audit history unchanged.
  - **Delete series:** Soft-deletes the series definition, records a lifecycle audit event, stops future occurrence generation, preserves all past occurrences (`original_date < logical_today`), and atomically soft-deletes (with `deleted` task audit events) only future occurrences (`original_date >= logical_today`) whose status is `todo` and that have **no** `task_time_logs` records whatsoever (including soft-deleted time logs). All other future occurrences (`in_progress`, `done`, `skipped`, `missed`, `cancelled`, or any occurrence with time-log records) are preserved. Past vs. future classification uses `original_date`, not `scheduled_date`.
- **Idempotent generation:** Rolling horizon (initially 30 days) runs on launch, logical-day change, rule creation/edit, and Calendar/Upcoming inspection. Uniqueness is enforced on `(recurring_task_id, original_date)` across **all** rows (including soft-deleted rows) so deleting an occurrence never causes duplicate regeneration; restoring a soft-deleted occurrence recovers the existing row.
- **Missed occurrences:** Governed by `missed_policy` (`keep_as_missed` default, `skip`, `ask`), evaluated when the `04:00` (configured day-start) logical-day boundary passes. None of these policies moves the missed occurrence to the next day.
- **Missed occurrence recovery:** An occurrence marked `missed` can later be completed (`done`) or explicitly marked `skipped`, with every transition recorded immutably in `task_events`.
- **Editing rules:** Supports scoping edits (*this occurrence only*, *this and future occurrences*, *entire series future only*) while never rewriting completed or historical occurrences.
- **Time tracking:** Each occurrence tracks its own time logs independently.

### 3.5 Habits

- **Tracking types:** `boolean` (done/not done), `numeric` (e.g., 2.5 L water), `duration` (e.g., 15 min meditation).
- **Frequencies:** Daily, selected weekdays, X times per week, X times per month, custom interval, with optional target count/value, unit, minimum completion threshold (`min_threshold`), reminder time, and rest days (`rest_days_json`).
- **Associations:** Optional links to an `area`, `goal`, or `project`.
- **Daily log rules:** Multiple `'completed'` logs on the same `log_date` are allowed for `numeric` and `duration` habits (aggregated into a daily summary against the target/threshold). `boolean` habits permit at most one active log per `(habit_id, log_date)`. Explicit `rest` and `skipped` markers are persisted and visible in history (at most one `rest`/`skipped` marker per `(habit_id, log_date)`).
- **Streak accuracy:** Streaks evaluate against the habit's actual frequency requirements and rest days (e.g., 3x/week evaluates successful weeks, not consecutive calendar days).
- **No rollover:** Missed habit days never roll over.

### 3.6 Calendar & Calendar Events

- **Views:** Day (detailed timeline), Week (7-day schedule), Month (high-level overview).
- **Contents:** Scheduled manual tasks, plan task occurrences, recurring occurrences, standalone calendar events, and habit schedule indicators.
- **Calendar events:** Standalone records storing either timed UTC bounds (`[start_at, end_at)`) or **inclusive** all-day local calendar dates (`[start_date, end_date]`, where a single-day event has `start_date == end_date`), plus location, colour, optional reminder, and optional area/project/goal links. Events do not automatically create tasks, though a user can explicitly convert an event into a task.
- **Task rescheduling:** Moving a task on the calendar updates its scheduled date/time on the existing occurrence rather than duplicating it.

### 3.7 Quick Capture, Inbox & Markdown Notes

- **Inbox item types:** `task`, `idea`, `note`, `reminder`.
- **Inbox states:** `inbox`, `processed`, `archived`.
- **Capture behaviour:** Minimal-friction capture via in-app shortcut and command palette (title/body required; optional date/priority; no forced project/area/goal). Global OS-wide shortcut is deferred past MVP.
- **Conversion:** Items can be converted into manual tasks, projects, goals, notes, or calendar events while retaining audit history of the original capture (`converted_entity_type`, `converted_entity_id`).
- **Notes (MVP):**
  - Dedicated **Notes** navigation view (search/filter, pinned notes, active/archived) plus contextual access inside Inbox, Areas, Projects, and Goals.
  - Supports **Markdown** content in `body` (rendered safely in React without raw unsanitized HTML injection), `is_pinned`, `status` (`active`, `archived`), optional `area`, `project`, `goal`, and `inbox_item` links, and soft deletion (`deleted_at`).

### 3.8 Areas, Goals, Milestones & Projects

- **Areas of Life:** Ongoing life domains (e.g., Career, Health, Learning) with name, description, colour, icon, sort order, and `active`/`archived` status. Archiving preserves linked history.
- **Goals:** Outcomes with status (`not_started`, `active`, `completed`, `paused`, `abandoned`), optional area, start/target dates, and derived progress via one of four explicit modes: `milestones`, `project_based` (equal-weight `completed / eligible` linked projects, excluding archived/soft-deleted), `numeric`, or `manual`.
- **Milestones:** Ordered checkpoints (`todo`, `in_progress`, `done`, `cancelled`) belonging to a goal.
- **Projects:** Collections of related work (`planned`, `active`, `on_hold`, `completed`, `archived`) with priority, dates, optional area, and optional many-to-many links to goals (`goal_projects`). Projects can exist independently of goals.

### 3.9 Structured Learning Plans

- **Structure:** Plan metadata (`draft`, `ready`, `archived`), ordered `plan_days` with `phase_title` and `phase_order` grouping fields, `plan_tasks`, and multiple `plan_task_resources` per task, plus optional area/goal/project links. Designed as a clean greenfield implementation.
- **Enrollments & Sessions:** Enrollment statuses (`active`, `paused`, `completed`, `abandoned`); session statuses (`active`, `closed`).
- **Independent progression:** Multiple plans can be active concurrently. Advancing to the next plan day happens only when the current session is closed and the user explicitly advances—missed calendar days do not advance the plan.
- **Open session task visibility:** Unfinished learning-plan tasks remain associated with their original plan day inside the active **Plan Session** panel and do **not** automatically appear in **Today** across subsequent days.
- **Snapshot isolation:** Generated plan task occurrences snapshot title, description, plan name, day number, phase title, priority, planned times, and estimate. Plan edits (`update plan only` or `update plan and current open session`) never rewrite past execution snapshots.
- **Import/Export:** Flat row-per-task CSV (with JSON-array `resources` cells) and versioned JSON (`schemaVersion: 1`) plan import/export. Imports preview parsed curriculum, report line-numbered CSV and JSON validation errors, detect duplicate titles (allowing copy with editable title or cancel, never overwriting), default imported plans to `draft`, and create a `pre-import` backup before transactional commit.

### 3.10 Focus Timer & Time Tracking

- **Single active timer:** At most one running timer globally across all tasks. Starting a timer on a `todo` task transitions it to `in_progress`.
- **Pause/Resume & Stop:** Pausing closes the active time log; resuming opens a new log. Completing or cancelling a task stops its running timer.
- **Manual time entries:** Supported, using half-open `[start_at, end_at)` intervals validated inside serialized `BEGIN IMMEDIATE` transactions so they never overlap any other non-deleted time log or running timer.
- **Derived totals:** Actual tracked duration equals the sum of closed logs plus elapsed time on any open log.

### 3.11 History, Journal & Data Safety

- **History view:** Read-only operational archive answering *"What happened in Morrow?"*—chronological, bounded-date timeline with domain/status filters, pagination, deduplicated events (completed/unfinished/carried-forward tasks, missed/skipped recurring occurrences, habit logs, plan enrollments & sessions with preserved snapshots, calendar events, time tracked, daily reviews, and `activity_events`), and navigation to source views.
- **Journal view:** Personal reflection workspace answering *"What did I think, reflect on, and write about?"*—centered on `daily_reviews` (*What went well?*, *What could be improved?*, reflection notes) per logical date (`YYYY-MM-DD`, defaulting to `logicalToday`), with linked Markdown notes (create, link, unlink without deleting notes, preserved if a review is deleted).
- **Backup & Restore:** Manual (`manual-*`), once-per-logical-day scheduled launch (`auto-*`), `pre-migration-*`, `pre-import-*`, and `pre-restore-*` online SQLite backups in `app_data_dir/backups/`. Manual backups are never auto-deleted; automatic categories use bounded retention. Restore validates SQLite integrity and schema compatibility, warns on active timers/in-progress work, creates a `pre-restore` backup, and replaces the live database safely under lock. Full-workspace portable JSON export/import is deferred.

---

## 4. Resolved Downstream Items

Previously open items (`Q-001`–`Q-003`) are resolved in [docs/DECISIONS.md](./DECISIONS.md) (`D-029`–`D-035`) and [docs/M9_PLAN.md](./M9_PLAN.md).

# Product Specification — Morrow

**Status:** Draft Specification (Implementation has not started)  
**Target Platform:** macOS desktop first  
**Data Strategy:** Local-first, offline-first, single-device initially  

---

## 1. Product Vision & Principles

**Morrow** is a calm, fast, dependable personal productivity desktop application for macOS. It unifies daily execution, recurring responsibilities, habits, calendars, quick capture, projects, long-term goals, structured learning plans, time tracking, and daily reflection in one offline-first workspace.

### Core Product Principles

1. **Daily-first:** **Today** is the primary landing experience—showing immediately what matters today without visual clutter.
2. **Clarity over gamification:** Practical daily execution takes priority over badges, XP, or noisy rewards.
3. **Local-first & offline-capable:** Every workflow functions with zero internet connectivity.
4. **One source of truth:** Completing or rescheduling a task in Today, Calendar, Project, or Plan views reflects the exact same state everywhere.
5. **Distinct domain concepts:** One-time tasks, recurring tasks, habits, calendar events, goals, projects, areas, and learning plans remain distinct entities rather than being flattened into one overloaded table or row style.
6. **Explicit rollover:** Unfinished tasks follow explicit, predictable rollover policies—never silent surprises.
7. **Independent plan progression:** Learning plans advance only when the user closes/advances sessions, never automatically because calendar days pass.
8. **History preservation:** Editing a plan, recurrence rule, or habit must never rewrite historical execution snapshots or past logs.
9. **Reliable time tracking:** Timers survive app restarts and never rely on a frontend clock.

---

## 2. Scope

### 2.1 Initial Release Scope (Confirmed)

- **Today Dashboard:** Daily command center combining scheduled timeline, unscheduled tasks, carried-forward items, recurring tasks due today, habits, calendar events, active focus timer, and daily review.
- **Tasks:** One-time manual tasks with statuses (`todo`, `in_progress`, `done`, `cancelled`), priorities (`low`, `medium`, `high`, `urgent`), scheduling, estimates, notes, and configurable rollover policies (`carry_forward`, `ask`, `never`).
- **Recurring Tasks:** First-class series definitions and rules (`daily`, `weekly`, `monthly`, `yearly`, `interval`) generating independent, non-duplicating occurrences with configurable missed-occurrence policies (`keep_as_missed`, `skip`, `ask`).
- **Calendar:** Day, Week, and Month views displaying scheduled tasks, recurring occurrences, plan tasks, standalone calendar events, and habit indicators.
- **Habits:** Behaviour tracking (`boolean`, `numeric`, `duration`) across daily, selected-weekday, weekly/monthly target, and custom-interval frequencies, with rest days and frequency-aware streaks.
- **Quick Capture & Inbox:** Frictionless capture (`task`, `idea`, `note`, `reminder`) with later triage and traceable conversion into tasks, projects, goals, notes, or calendar events.
- **Areas, Goals, Milestones & Projects:** Hierarchical and cross-linked long-term organization without forcing every task to belong to a hierarchy.
- **Structured Learning Plans:** Multi-day, multi-phase plans with tasks and multiple resources per task, independent enrollments/sessions, and CSV/JSON import/export.
- **Focus Timer & Time Tracking:** Single global active timer across the app, restart recovery, and non-overlapping manual time entries.
- **History & Daily Review:** Chronological record of completed/unfinished tasks, missed/skipped recurrences, habit logs, time tracked, and daily reflection prompts.
- **Settings & Data Safety:** Logical-day boundary configuration (default `04:00` local time), themes, online SQLite backup/restore, and portable JSON export/import.

### 2.2 Explicitly Out of Scope Initially (Confirmed)

- Web application (e.g., Next.js) or mobile applications
- Cloud synchronization, multi-device sync, user accounts, or authentication
- Remote databases (e.g., PostgreSQL)
- AI plan conversion or AI task classification
- External calendar sync (Google/Apple Calendar)
- Shared projects or multi-user collaboration
- Push notifications
- Advanced analytics dashboards
- Automatic financial tracking

---

## 3. Product Modules & Behavioural Requirements

### 3.1 Logical Day & Time Semantics (Confirmed)

- **Default logical-day boundary:** `04:00` local time (user-configurable in Settings).
- **Logical Today:** `local date of (current local time - configured day start)`. For example, at `01:30` on Tuesday with a `04:00` boundary, logical Today is still Monday.
- **Calendar date integrity:** Calendar dates are treated as local `YYYY-MM-DD` dates, never converted to UTC instants, and date math uses calendar-day arithmetic to handle Daylight Saving Time transitions cleanly.

### 3.2 Today Dashboard (Confirmed)

The primary screen surfaces:
1. Current logical date and daily progress summary.
2. Carried-forward tasks (or pending `ask` rollover prompts).
3. Scheduled task timeline.
4. Unscheduled tasks assigned to Today.
5. Recurring tasks due today.
6. Habit checklist and target progress.
7. Calendar events for today.
8. Active global focus timer.
9. Daily review entry point.

**Visual distinction rule:** Normal tasks, recurring task occurrences, plan tasks, habit indicators, and calendar events must remain visually distinct and must not be flattened into identical rows.

### 3.3 Tasks & Rollover (Confirmed)

- **Statuses:** `todo`, `in_progress`, `done`, `cancelled`. Completed tasks can be reopened. Completing or cancelling a task stops any running timer on it.
- **Priorities:** `low`, `medium`, `high`, `urgent`.
- **Sources:** Exactly one of `manual`, `plan`, or `recurring` per task occurrence.
- **Rollover policies:** `carry_forward` (default for ordinary manual tasks), `ask`, `never`.
  - `carry_forward`: moves eligible unfinished occurrences to logical Today while preserving `original_date` and recording a `carried_over` audit event.
  - `ask`: leaves the occurrence on its original date until the user confirms carrying it forward or dismissing it (`carry_dismissed`).
  - `never`: retains the occurrence on its original date.
  - Manual date changes record a `rescheduled` event, not `carried_over`.
  - Future-scheduled tasks never roll backward.
- **Critical rollover exception:** Recurring task occurrences and habit logs are **never** eligible for normal task rollover.

### 3.4 Recurring Tasks (Confirmed)

- **Structure:** Separate reusable `recurring_task` definition, `recurrence_rule`, and generated `task_execution` occurrences.
- **Frequencies:** `daily`, `weekly`, `monthly`, `yearly`, `interval` (supporting weekdays, selected weekdays, every N days/weeks/months, specific day of month, last day of month, end date, and max occurrence count).
- **Series lifecycle:** `active`, `paused`, `ended`. Paused and ended series generate no new occurrences; existing occurrences remain intact.
- **Idempotent generation:** Rolling horizon (initially 30 days) runs on launch, logical-day change, rule creation/edit, and Calendar/Upcoming inspection. Duplicate occurrences for the same series and date are forbidden.
- **Missed occurrences:** Governed by `missed_policy` (`keep_as_missed` default, `skip`, `ask`). None of these moves the missed occurrence to the next day.
- **Editing rules:** Supports scoping edits (*this occurrence only*, *this and future occurrences*, *entire series future only*) while never rewriting completed or historical occurrences.
- **Time tracking:** Each occurrence tracks its own time logs independently.

### 3.5 Habits (Confirmed)

- **Tracking types:** `boolean` (done/not done), `numeric` (e.g., 2.5 L water), `duration` (e.g., 15 min meditation).
- **Frequencies:** Daily, selected weekdays, X times per week, X times per month, custom interval, with optional target value, unit, minimum threshold, reminder time, and rest days.
- **Multiple logs per day:** Allowed when the tracking type supports incremental logging; daily completion is derived from the aggregated logs.
- **Streak accuracy:** Streaks evaluate against the habit's actual frequency requirements and rest days (e.g., 3x/week evaluates successful weeks, not consecutive calendar days).
- **No rollover:** Missed habit days never roll over; explicit rest/skip markers remain visible in history.

### 3.6 Calendar & Calendar Events (Confirmed)

- **Views:** Day (detailed timeline), Week (7-day schedule), Month (high-level overview).
- **Contents:** Scheduled manual tasks, plan task occurrences, recurring occurrences, standalone calendar events, and habit schedule indicators.
- **Calendar events:** Standalone records (title, description, start/end timestamps, all-day flag, location, colour, optional area/project/goal links). They do not automatically create tasks, though a user can explicitly convert an event into a task.
- **Task rescheduling:** Moving a task on the calendar updates its scheduled date/time on the existing occurrence rather than duplicating it.

### 3.7 Quick Capture & Inbox (Confirmed)

- **Item types:** `task`, `idea`, `note`, `reminder`.
- **States:** `inbox`, `processed`, `archived`.
- **Behaviour:** Minimal-friction capture via in-app shortcut and command palette (title/body required; optional date/priority; no forced project/area/goal).
- **Conversion:** Items can be converted into manual tasks, projects, goals, notes, or calendar events while retaining audit history of the original capture.

### 3.8 Areas, Goals, Milestones & Projects (Confirmed)

- **Areas of Life:** Ongoing life domains (e.g., Career, Health, Learning) with name, description, colour, icon, sort order, and `active`/`archived` status. Archiving preserves linked history.
- **Goals:** Outcomes with status (`not_started`, `active`, `completed`, `paused`, `abandoned`), optional area, start/target dates, and derived progress.
- **Milestones:** Ordered checkpoints (`todo`, `in_progress`, `done`, `cancelled`) belonging to a goal.
- **Projects:** Collections of related work (`planned`, `active`, `on_hold`, `completed`, `archived`) with priority, dates, optional area, and optional many-to-many links to goals. Projects can exist independently of goals.

### 3.9 Structured Learning Plans (Confirmed)

- **Structure:** Plan metadata (`draft`, `ready`, `archived`), phases, ordered plan days, plan tasks, and multiple resources per task, plus optional area/goal/project links.
- **Enrollments & Sessions:** Enrollment statuses (`active`, `paused`, `completed`, `abandoned`); session statuses (`active`, `closed`).
- **Independent progression:** Multiple plans can be active concurrently. Advancing to the next plan day happens only when the current session is closed and the user explicitly advances—missed calendar days do not advance the plan.
- **Snapshot isolation:** Generated plan task occurrences snapshot title, description, plan name, day number, phase, priority, planned times, and estimate. Plan edits (`update plan only` or `update plan and current open session`) never rewrite past execution snapshots.
- **Import/Export:** CSV and JSON plan import with preview/validation, plus export.

### 3.10 Focus Timer & Time Tracking (Confirmed)

- **Single active timer:** At most one running timer globally across all tasks. Starting a timer on a `todo` task transitions it to `in_progress`.
- **Pause/Resume & Stop:** Pausing closes the active time log; resuming opens a new log. Completing or cancelling a task stops its running timer.
- **Manual time entries:** Supported, validated so they never overlap any other non-deleted time log.
- **Derived totals:** Actual tracked duration equals the sum of closed logs plus elapsed time on any open log.

### 3.11 History, Daily Review & Data Safety (Confirmed)

- **History view:** Shows completed tasks, unfinished tasks, carried-forward tasks, missed/skipped recurring occurrences, habit logs, calendar events, time tracked, and daily reviews.
- **Daily reviews:** Prompted reflection (*What went well?*, *What should change?*, optional notes).
- **Backup & Restore:** Manual and automatic online SQLite backups (plus pre-migration, pre-import, pre-restore backups) with integrity verification, safe replacement, and portable JSON export/import.

---

## 4. Decisions & Open Questions Requiring Approval

The following items come from reviewing the attached draft specification against the freshly generated `morrow` repository and require explicit product confirmation before implementation begins (tracked in [docs/DECISIONS.md](./DECISIONS.md)):

1. **Product Name Alignment:** Confirm **Morrow** as the canonical product name (the attached reference specification used the working title **DAYFLOW**).
2. **Goal Progress Modes:** The text mentions four progress modes (`milestones`, `project-based`, `numeric`, `manual`), whereas the draft SQL constraint only includes `('milestones', 'numeric', 'manual')`. Confirm whether `project_based` should be included in the initial MVP.
3. **Plan Task Rollover vs. Session Closure:** Confirm exact rules for unfinished plan task occurrences across logical days when an active plan day session remains open (e.g., whether plan tasks follow `carry_forward`/`ask`/`never` within an open session until the user closes the session).
4. **Habit-to-Project Linking:** Confirm whether habits can link only to `area` and `goal` (as drafted) or also optionally to a `project`.
5. **Inbox-to-Note Conversion Target:** Quick Capture lists `Note` as a conversion target alongside Task, Project, Goal, and Calendar Event, and Projects can contain Notes, yet no `notes` entity/table is currently modeled. Confirm whether standalone `notes` are part of MVP or deferred.
6. **Prior Prototype References:** The draft specification includes phrasing like *"preserve the existing plan model"* and *"spreadsheet-inspired plan editor and existing import wizard"*. Since this repository is a clean Tauri starter with no pre-existing plan implementation, confirm that all plan UI/backend modules will be designed fresh to match these specifications.
7. **Global macOS Quick-Capture Shortcut & Menu Bar:** Confirm whether global OS-level shortcut / tray quick capture is strictly post-MVP (initial version uses in-app shortcut + command palette).
8. **Recurring Task Window Expiration:** Clarify when a missed recurring occurrence transitions to `missed` (at the logical-day rollover boundary `04:00` local time, or at a task's planned end time).

# Morrow — Milestone 5: Calendar & Standalone Events Implementation Plan

**Status:** Final Approved Plan (Planning Only — Pre-Implementation)  
**Prerequisites Completed:** M1 Foundation, M2 Core Tasks, M3 Focus Timer, M4 Recurring Tasks

---

## 1. Current Implementation Audit

Inspection of the repository confirms that core database, time/timezone, activity audit, and task/recurrence foundations for M5 already exist, while calendar-specific domain/application/UI layers are not yet implemented.

### 1.1 Existing Backend Foundations

- **Database schema (`src-tauri/migrations/0005_habits_calendar_inbox.sql`):**
  - `calendar_events` table is already present with all approved columns: `id`, `title`, `description`, `all_day`, `start_at`, `end_at`, `start_date`, `end_date`, `location`, `color`, `reminder_minutes`, `area_id`, `project_id`, `goal_id`, `created_at`, `updated_at`, `deleted_at`, `version`.
  - Structural `CHECK` constraints enforce:
    - `all_day = 0`: `start_at IS NOT NULL`, `end_at IS NOT NULL`, `end_at >= start_at`, `start_date IS NULL`, `end_date IS NULL`.
    - `all_day = 1`: `start_date IS NOT NULL`, `end_date IS NOT NULL`, `end_date >= start_date`, `start_at IS NULL`, `end_at IS NULL`.
    - `length(trim(title)) > 0`, `reminder_minutes IS NULL OR reminder_minutes >= 0`, `version >= 1`.
  - Partial indexes already exist:
    - `idx_calendar_events_timed ON calendar_events(start_at, end_at) WHERE all_day = 0 AND deleted_at IS NULL`
    - `idx_calendar_events_all_day ON calendar_events(start_date, end_date) WHERE all_day = 1 AND deleted_at IS NULL`
  - **No new SQL migration is required** for `calendar_events` or `activity_events`.
- **Activity History (`src-tauri/src/domain/activity.rs`, `activity_event_repo.rs`, `0006`, `0008`):**
  - `activity_events` is immutable (protected by `trg_activity_events_no_update` and `trg_activity_events_no_delete` in `0008`) and has no `CHECK` constraint restricting `entity_type` or `event_type`.
  - `note_service.rs` and `inbox_service.rs` insert `"created"`, `"updated"`, `"deleted"`, `"restored"` events inside the same transaction via `activity_event_repo::insert` and query them via `activity_event_repo::list_for_entity`.
  - Extending `ActivityEntityType` with `CalendarEvent` (`"calendar_event"`) requires zero SQL migrations.
- **Settings (`src-tauri/src/domain/settings.rs`, `0001_core_settings.sql`):**
  - `AppSettings` already provides `default_calendar_view` (`day | week | month`, default `week`), `week_starts_on` (`monday | sunday | saturday`, default `monday`), `default_event_duration_minutes` (default `60`), `time_format` (`12h | 24h`), `timezone`, and `day_start_time`.
- **Clock & Time (`src-tauri/src/domain/clock.rs`):**
  - Stateless `Clock` (`now_utc`, `now_utc_iso`), `ClockConfig` (`timezone`, `day_start_time`, `logical_day`), `parse_and_normalize_utc`, `format_utc_ms`, and `FakeClock` are available.
- **Tasks & Recurrence (`src-tauri/src/application/task_service.rs`, `recurrence_service.rs`, `task_repo.rs`):**
  - `TaskService::reschedule_task(RescheduleTaskInput)` reschedules `manual` tasks, preserves `original_date`, increments `version`, and logs `TaskEventType::Rescheduled`.
  - `RecurrenceService::update_recurring_occurrence(UpdateRecurringOccurrenceInput)` updates/reschedules `recurring` occurrences while preserving `original_date` and `recurring_task_id`, incrementing `version`, and logging `TaskEventType::Rescheduled` / `Updated`.
  - **Gap:** `TaskFilter` in `domain/task.rs` / `task_repo::list` currently supports only an exact `scheduled_date` match (no bounded date-range filter `scheduled_date_from` / `scheduled_date_to`).
- **IPC Events (`src-tauri/src/commands/events.rs`):**
  - `DataDomain::Calendar` is already defined in `DataChanged`.
- **Missing Backend Modules:**
  - `domain/calendar.rs`
  - `infrastructure/sqlite_repos/calendar_repo.rs`
  - `application/calendar_service.rs`
  - `commands/calendar.rs` + registration in `AppState` and `specta_builder()` in `src-tauri/src/lib.rs`.

### 1.2 Existing Frontend Foundations

- **Navigation (`src/app/navigation/nav-items.ts`, `src/App.tsx`):**
  - `"calendar"` route is already in `NAV_ITEMS` and currently renders `<ModulePlaceholder />`.
- **Timezone & Date Utilities (`src/features/timer/time-format.ts`):**
  - `utcIsoToLocalDateTimeInput` and `localDateTimeInputToUtcIso` convert UTC ISO-8601 (`ms`) to/from Morrow's configured IANA timezone without OS-local `Date` parsing, handle DST folds (earliest instant) and gaps (explicit rejection), and preserve millisecond precision.
  - `advanceCalendarDate` performs pure `YYYY-MM-DD` calendar-day arithmetic.
- **UI State & Modals (`src/stores/ui-store.ts`, `src/features/timer/useModalFocusTrap.ts`):**
  - `useUiStore` enforces bidirectional single-active-modal exclusivity with `QuickCaptureModal`, `TaskTimeLogsDrawer`, `SwitchTimerModal`, `RecurringSeriesFormModal`, and occurrence edit modals.
  - `useModalFocusTrap` provides Escape handling, focus trapping, and focus restoration.
- **Query Keys & Lifecycle (`src/lib/query-keys.ts`, `src/features/rollover/useRolloverLifecycle.ts`):**
  - `queryRootsForDomain` currently falls back to `[[domain]]` for `"calendar"`; adding an explicit `queryKeys.calendar` root keeps invalidation consistent.
  - `useManualRolloverTrigger` provides shared, coalesced rollover + recurrence evaluation.

---

## 2. Confirmed Decisions & Scope

### 2.1 Approved Product & Technical Decisions

1. **Event Type Editing (`allDay` Fixed on Edit):**
   - For M5, `allDay` is immutable once a `calendar_events` record is created.
   - All-day events remain all-day; timed events remain timed.
   - `UpdateCalendarEventInput` omits `allDay` (or rejects attempts to change it), never silently converting between representations.
   - `EventFormModal` clearly displays whether the event being edited is **All-Day** or **Timed** without an all-day/timed toggle in edit mode.
2. **Activity History (`activity_events`):**
   - Calendar events record immutable `activity_events` entries using `ActivityEntityType::CalendarEvent` (`"calendar_event"`) inside the same `Database::transaction` as the mutation:
     - `"created"` on create
     - `"updated"` on update (with old/new snapshots when fields change)
     - `"deleted"` on soft delete
     - `"restored"` on restore
   - Expose `list_calendar_event_activity` via `activity_event_repo::list_for_entity`.
3. **Explicit Conversions Deferred:**
   - Both calendar-event-to-task and inbox-item-to-calendar-event conversions are deferred out of M5.
   - Calendar events and task executions remain strictly separate; no implicit conversions.
4. **Reminders & Relationships:**
   - M5 supports storing and editing `reminder_minutes` as event metadata; OS notifications and scheduled reminder delivery are not implemented in M5.
   - `area_id`, `project_id`, and `goal_id` remain nullable in the backend (`Option<String>`) and are omitted from M5 UI pickers until M7.
5. **Non-Negotiable Constraints:**
   - Zero SQL migrations unless an actual schema gap is demonstrated.
   - Rust owns all SQLite access; React is presentation-only.
   - Reuse existing `TaskService`, `RecurrenceService`, `Clock`, `activity_event_repo`, and `time-format.ts` DST helpers.
   - Preserve UTC instant (`[start_at, end_at)`) vs local calendar-date (`[start_date, end_date]` inclusive) rules.
   - Use bounded calendar date-range queries rather than loading unbounded task history.

### 2.2 Confirmed M5 Scope

- **Calendar Navigation:** Day, Week, and Month views (initializing from `settings.defaultCalendarView`); Previous/Next navigation; Today shortcut (`logicalToday`); clear date/date-range indicator; clicking a date opens its Day view; Week/Month grids respect `settings.weekStartsOn`.
- **Standalone Calendar Events:** Create, Read, List (bounded range), Edit (with `allDay` fixed), Soft Delete, Restore, Event Details, and Activity History (`activity_events`).
- **Calendar Contents:** Visually distinct rendering of scheduled manual tasks, recurring task occurrences, and standalone calendar events.
- **Task Scheduling Interactions:** Create manual tasks from a calendar date/time; move/reschedule manual tasks and recurring occurrences via existing services while preserving identity, `original_date`, and recurrence rules.

---

## 3. Existing Functionality to Reuse

- **Rust:**
  - `domain::clock::{Clock, ClockConfig, parse_and_normalize_utc, format_utc_ms}`
  - `domain::task::{deserialize_patch_field, validate_title, validate_optional_date}`
  - `domain::activity::{ActivityEntityType, ActivityEvent}`
  - `infrastructure::sqlite_repos::activity_event_repo::{insert, list_for_entity}`
  - `TaskService::{create_task, reschedule_task, update_task}`
  - `RecurrenceService::update_recurring_occurrence`
  - `infrastructure::db::Database::{read, transaction}`
  - `commands::events::{DataChanged, DataDomain::Calendar}`
- **Frontend:**
  - `src/features/timer/time-format.ts` (`localDateTimeInputToUtcIso`, `utcIsoToLocalDateTimeInput`, `advanceCalendarDate`)
  - `src/features/timer/useModalFocusTrap.ts`, `src/stores/ui-store.ts` (`hasOtherModalOpen` exclusivity)
  - `src/features/tasks/task-queries.ts` (`useCreateTaskMutation`, `useRescheduleTaskMutation`, `useTasksQuery`, `useLogicalTodayQuery`)
  - `src/features/recurrence/recurrence-queries.ts` (`useUpdateRecurringOccurrenceMutation`)
  - `src/features/rollover/useRolloverLifecycle.ts` (`useManualRolloverTrigger`)

---

## 4. Backend & Frontend Responsibilities

### 4.1 Backend (`src-tauri/src/`)

- **`domain/calendar.rs`:**
  - `CalendarEvent` entity (`#[serde(rename_all = "camelCase")]`, `Type`) mapped to `calendar_events`.
  - `CreateCalendarEventInput` (`all_day: bool`, `start_at`/`end_at` for timed, `start_date`/`end_date` for all-day, `title`, `description`, `location`, `color`, `reminder_minutes`, `area_id`, `project_id`, `goal_id`).
  - `UpdateCalendarEventInput` (no `all_day` field—`allDay` cannot be changed on edit; `deserialize_patch_field` for nullable patchable fields: `description`, `location`, `color`, `reminder_minutes`, `area_id`, `project_id`, `goal_id`).
  - Pure validation: trimmed non-empty `title`, `YYYY-MM-DD` validation and `end_date >= start_date` for all-day, `parse_and_normalize_utc` and `end_at >= start_at` for timed, `reminder_minutes >= 0` when present, mutual exclusion of timed vs all-day fields.
- **`domain/activity.rs`:**
  - Add `ActivityEntityType::CalendarEvent` (`"calendar_event"`).
- **`infrastructure/sqlite_repos/calendar_repo.rs`:**
  - Parameterized SQL: `insert`, `get(id, include_deleted)`, `list_in_range(range_start_date, range_end_date, range_start_utc, range_end_utc, include_deleted)` covering inclusive all-day overlap (`start_date <= ?end_date AND end_date >= ?start_date`) and timed overlap (`(start_at < ?end_utc AND end_at > ?start_utc) OR (start_at = end_at AND start_at >= ?start_utc AND start_at < ?end_utc)`), `update` (`version = version + 1`), `soft_delete` (`version = version + 1`), `restore` (`version = version + 1`).
- **`application/calendar_service.rs`:**
  - Coordinates `Database::read` / `Database::transaction`, captures `clock.now_utc_iso()` inside the transaction, computes local-date range UTC bounds from `settings.timezone` (`chrono_tz::Tz`) for accurate DST-aware timed event queries, and records `"created"`, `"updated"`, `"deleted"`, `"restored"` in `activity_events` atomically.
- **`commands/calendar.rs` & `lib.rs`:**
  - Thin async Tauri commands (`create_calendar_event`, `get_calendar_event`, `list_calendar_events_in_range`, `update_calendar_event`, `delete_calendar_event`, `restore_calendar_event`, `list_calendar_event_activity`) emitting `DataChanged { domains: vec![DataDomain::Calendar] }` after committed mutations.
- **Task Range Filter (`domain/task.rs`, `task_repo.rs`):**
  - Add optional `scheduled_date_from: Option<String>` and `scheduled_date_to: Option<String>` to `TaskFilter` so Calendar queries only the visible date window.

### 4.2 Frontend (`src/`)

- **Presentation & State:**
  - `src/lib/query-keys.ts`: `queryKeys.calendar`, `queryKeys.calendarRange(startDate, endDate)`, `queryKeys.calendarActivity(id)`, and `case "calendar": return [queryKeys.calendar]`.
  - `src/features/calendar/calendar-queries.ts`: Typed hooks wrapping calendar commands and invalidating `queryKeys.calendar`.
  - `src/stores/ui-store.ts`: Calendar event modal state guarded by `hasOtherModalOpen` for bidirectional exclusivity with Quick Capture and Timer modals.
  - `src/features/calendar/calendar-dates.ts`: Pure `YYYY-MM-DD` helpers for week/month grids (`weekStartsOn`), period navigation across month/year boundaries, and local-day overlap checks.
  - `src/features/calendar/CalendarPage.tsx`, `CalendarDayView.tsx`, `CalendarWeekView.tsx`, `CalendarMonthView.tsx`, `EventFormModal.tsx`: Pure presentation components using `time-format.ts` for configured-timezone timed conversion and inclusive local-date handling for all-day events.

---

## 5. Proposed Implementation Gates

### Gate 5A — Calendar Events Backend + Day View
- **User-Visible Outcome:** Users can open **Calendar**, step Day-by-Day (Prev/Next/Today), create/edit/soft-delete/restore standalone all-day and timed events (with `allDay` fixed on edit and activity history recorded), and view them alongside scheduled tasks on that day.
- **Backend Work:** `domain/calendar.rs`, `domain/activity.rs` (`CalendarEvent`), `calendar_repo.rs`, `calendar_service.rs`, `commands/calendar.rs`, `app_state.rs`, `lib.rs` command registration, `bindings.ts` regeneration.
- **Frontend Work:** `query-keys.ts`, `calendar-queries.ts`, `calendar-dates.ts`, `ui-store.ts`, `CalendarPage.tsx` (Day view), `CalendarDayView.tsx`, `EventFormModal.tsx`, wire `"calendar"` in `App.tsx`.
- **Files Likely to Change:**
  - `src-tauri/src/domain/{mod.rs,activity.rs,calendar.rs}`
  - `src-tauri/src/infrastructure/sqlite_repos/{mod.rs,calendar_repo.rs}`
  - `src-tauri/src/application/{mod.rs,calendar_service.rs}`
  - `src-tauri/src/commands/{mod.rs,calendar.rs}`
  - `src-tauri/src/{app_state.rs,lib.rs}`, `src-tauri/tests/calendar_backend.rs`
  - `src/lib/{bindings.ts,query-keys.ts}`, `src/stores/ui-store.ts`, `src/App.tsx`
  - `src/features/calendar/{calendar-queries.ts,calendar-dates.ts,CalendarPage.tsx,CalendarDayView.tsx,EventFormModal.tsx,CalendarPage.test.tsx}`
- **Database Changes:** None.
- **Acceptance Criteria:**
  1. Single-day (`startDate == endDate`) and multi-day inclusive all-day events render on every covered date with no off-by-one errors.
  2. Timed events store UTC ISO-8601 ms (`[startAt, endAt)`) and display/edit in `settings.timezone` with DST gap/fold handling.
  3. Editing an existing event keeps `allDay` fixed and clearly indicates the event type in the UI.
  4. Create, update, soft delete, and restore record immutable `activity_events` rows atomically and increment `version`.
  5. Soft-deleted events are excluded from standard queries and reappear on restore.
  6. Standalone events and tasks render with distinct visual treatment; creating an event never creates a task.

### Gate 5B — Week and Month Views
- **User-Visible Outcome:** Users can switch between Day, Week, and Month views (initializing from `settings.defaultCalendarView`), navigate across month and year boundaries, see multi-day inclusive all-day spans, and click any date to open its Day view.
- **Backend Work:** Integration tests verifying `list_calendar_events_in_range` across week/month/year boundaries and non-UTC midnight/DST transitions.
- **Frontend Work:** `CalendarWeekView.tsx`, `CalendarMonthView.tsx`, view switcher and range header in `CalendarPage.tsx`.
- **Files Likely to Change:**
  - `src/features/calendar/{CalendarPage.tsx,CalendarWeekView.tsx,CalendarMonthView.tsx,calendar-dates.ts,CalendarPage.test.tsx}`
  - `src-tauri/tests/calendar_backend.rs`
- **Database Changes:** None.
- **Acceptance Criteria:**
  1. Week and Month grids respect `settings.weekStartsOn` (`monday | sunday | saturday`).
  2. Prev/Next navigation crosses month and year boundaries accurately (including leap-year February).
  3. Multi-day inclusive all-day events appear on every day within the visible week/month window.
  4. Clicking any date in Week or Month view opens Day view for that exact `YYYY-MM-DD`.

### Gate 5C — Task Scheduling and Integration
- **User-Visible Outcome:** Calendar uses bounded date-range task queries, lets users create manual tasks from a calendar date/time, move/reschedule manual tasks and recurring occurrences without duplicates or identity corruption, and keeps Today and Upcoming synchronized.
- **Backend Work:** Add `scheduled_date_from` / `scheduled_date_to` to `TaskFilter` (`domain/task.rs`, `task_repo.rs`), regenerate `bindings.ts`, add integration tests for bounded task queries and rescheduling manual tasks / recurring occurrences.
- **Frontend Work:** Bounded `useTasksQuery({ scheduledDateFrom, scheduledDateTo })` in Calendar, quick manual task creation pre-filled from calendar date/time, reschedule/time-edit workflow calling `rescheduleTask` (for `manual`) or `updateRecurringOccurrence` (for `recurring`), `TaskRow` / `TaskTimeLogsDrawer` integration, and query invalidation across `calendar`, `tasks`, and `recurrence`.
- **Files Likely to Change:**
  - `src-tauri/src/domain/task.rs`, `src-tauri/src/infrastructure/sqlite_repos/task_repo.rs`, `src-tauri/tests/calendar_backend.rs`
  - `src/lib/bindings.ts`
  - `src/features/calendar/{CalendarPage.tsx,CalendarDayView.tsx,CalendarWeekView.tsx,CalendarTaskModal.tsx,CalendarPage.test.tsx}`
- **Database Changes:** None.
- **Acceptance Criteria:**
  1. Calendar queries only the visible date range for tasks (no unbounded full-table task fetch).
  2. Creating a task from a calendar date/time creates a `manual` `TaskExecution` via `TaskService::create_task`.
  3. Moving a manual task calls `reschedule_task`, updates the existing row, preserves `original_date`, and creates no duplicate.
  4. Moving a recurring occurrence calls `update_recurring_occurrence`, updates only that occurrence, and preserves `original_date`, `recurring_task_id`, and series history.
  5. Today and Upcoming reflect calendar event and task scheduling edits immediately via query invalidation and `DataChanged`.

---

## 6. Test Strategy

- **Rust Unit & Integration Tests (`cargo test`):**
  - Domain validation (`domain/calendar.rs`): empty title rejection, `end_date >= start_date`, `end_at >= start_at`, `reminder_minutes >= 0`, timed vs all-day field exclusion.
  - SQLite integration (`tests/calendar_backend.rs`):
    - Single-day and multi-day inclusive all-day range overlap (`[2026-12-10, 2026-12-12]`).
    - Timed event UTC storage, half-open `[range_start, range_end)` overlap, zero-duration boundary.
    - DST transitions (`America/New_York`, `Australia/Lord_Howe`) around local midnight.
    - Edit preserving `all_day`, incrementing `version`, and recording `activity_events` (`created`, `updated`, `deleted`, `restored`).
    - Soft delete exclusion and restore recovery.
    - Bounded `TaskFilter` date-range queries and `reschedule_task` / `update_recurring_occurrence` identity preservation.
- **Frontend Tests (`vitest`):**
  - Pure date/timezone math: month/year boundary navigation, `weekStartsOn` grids, DST gap rejection & fold resolution.
  - UI & Integration (`CalendarPage.test.tsx`): all-day single/multi-day & timed events together with manual tasks and recurring occurrences; editing without changing event type; soft delete & restore; creating and moving manual tasks & recurring occurrences without duplicates; query invalidation keeping Today/Upcoming consistent; bidirectional modal exclusivity with `Cmd/Ctrl+K`.

---

## 7. Remaining Risks

1. **Bounded Window & Unscheduled/Time-Range Edge Cases:**
   - Timed events spanning across local midnight in non-UTC timezones must have their UTC query bounds derived from `[range_start_date, range_end_date]` in `settings.timezone` on the backend so late-night events are never clipped at UTC midnight.
2. **Concurrent Edits & Cache Consistency:**
   - Rescheduling a task from Calendar must invalidate `queryKeys.tasks` (and `queryKeys.recurrence` when moving a recurring occurrence) so Today and Upcoming never show stale dates.
3. **DST Ambiguity on Timed Event Creation/Edit:**
   - Reusing `localDateTimeInputToUtcIso` ensures nonexistent gap times are rejected inline and fall-back fold times resolve deterministically to the earliest UTC instant.

---

## 8. Explicitly Deferred Functionality

- **Event-Type Conversion:** Converting an existing event between `all_day` and `timed`.
- **Cross-Entity Conversions:** Explicit calendar-event-to-task and inbox-item-to-calendar-event conversions.
- **OS Notifications:** Scheduled reminder delivery for `reminder_minutes` (stored as metadata only in M5).
- **Relationship Pickers:** Area, Project, and Goal selection UI on events (deferred to M7).
- **Future Milestones & External Sync:** M6 Habits / habit indicators, M8 Structured Learning Plans, Google/Apple/CalDAV external calendar sync, and cloud synchronization.

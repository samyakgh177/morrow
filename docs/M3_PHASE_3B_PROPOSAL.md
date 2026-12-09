# Morrow — M3 Gate 3B: Focus Timer UI Proposal

> **Status:** Planning Proposal Only (Revision 4 — Millisecond Precision Preservation & Complete Modal Exclusivity Tests)  
> **Backend Source of Truth:** Gate 3A implementation (`src-tauri/src/commands/timer.rs`, `src/lib/bindings.ts`)

---

## 1. Current Frontend Architecture & Relevant Components

- **Application Providers (`src/app/providers/AppProviders.tsx`):**
  - Configures TanStack Query (`QueryClient` with `retry: false`, `staleTime: 30_000`).
  - Mounts `DataChangedSubscriber`, which listens to Tauri `events.dataChanged` and invalidates every key returned by `queryRootsForDomain(domain)`.
- **Query Keys (`src/lib/query-keys.ts`):**
  - Centralizes query roots (`settings`, `logicalToday`, `tasks`, `pendingRollover`, `inbox`, `notes`).
  - `queryRootsForDomain("timer")` currently falls through to `default: return [[domain]]` (`[["timer"]]`), which naturally matches any `["timer", ...]` prefix.
- **Ephemeral UI Store (`src/stores/ui-store.ts`):**
  - Zustand store strictly for UI state (`activeRoute`, `sidebarCollapsed`, `quickCaptureOpen`, `rolloverRunning`, `rolloverError`). Never persists entities or business rules.
- **Layout Shell (`src/app/layout/AppShell.tsx`):**
  - Flex `h-screen w-screen` layout with collapsible `<aside>` navigation (`Primary Navigation`) and `<main className="flex-1 overflow-y-auto p-8">{children}</main>`, plus `<QuickCaptureModal />`.
- **Task Presentation & Queries (`src/features/tasks/TaskRow.tsx`, `src/features/tasks/task-queries.ts`):**
  - `TaskRow` renders manual, recurring, and plan `TaskExecution` rows with status toggles, inline edit, reschedule today, and delete. Note: `TaskRow` already uses `Play` icon from `lucide-react` for `todo <-> in_progress` manual status toggling — Gate 3B must keep status control distinct from Focus Timer start/stop!
  - `useSetTaskStatusMutation` and `useDeleteTaskMutation` currently invalidate only `[...queryKeys.tasks]` in `onSuccess`.
- **Error Handling & Focus Patterns (`src/lib/errors.ts`, `src/features/inbox/QuickCaptureModal.tsx`):**
  - `isErrorPayload` / `getErrorMessage` extract typed `ErrorPayload { code, message }` from Tauri IPC errors.
  - `QuickCaptureModal` establishes the project's accessible dialog pattern (capturing `previousFocusRef`, trapping `Tab`/`Shift+Tab`, closing on `Escape`, and restoring focus on close).
- **Generated IPC Bindings (`src/lib/bindings.ts`):**
  - Exposes `commands.startTimer`, `stopActiveTimer`, `switchTimer`, `getActiveTimer`, `createManualTimeLog`, `updateManualTimeLog`, `deleteManualTimeLog`, `listTaskTimeLogs`, and `getTaskTimeSummary`.

---

## 2. Proposed UI Structure & Component Responsibilities

Create a focused `src/features/timer/` module:

1. **`timer-queries.ts`**:
   - TanStack Query hooks (`useActiveTimerQuery`, `useTaskTimeSummaryQuery`) and mutation hooks (`useStartTimerMutation`, `useStopActiveTimerMutation`, `useSwitchTimerMutation`, `useCreateManualTimeLogMutation`, `useUpdateManualTimeLogMutation`, `useDeleteManualTimeLogMutation`).
2. **`time-format.ts`**:
   - Pure display-only formatting helpers (`formatElapsedDuration(seconds)`, `computeElapsedSeconds(startAtIso, nowMs, serverOffsetMs)` clamped `>= 0`) and `Intl.DateTimeFormat`-based conversion between UTC ISO timestamps and Morrow's configured `settings.timezone` (`utcIsoToConfiguredLocalInput`, `configuredLocalInputToUtcIso` with DST gap rejection and deterministic fold handling).
3. **`GlobalTimerBar.tsx`**:
   - Persistent top bar inside `AppShell` showing the running timer's task title, source/status context, live session elapsed clock, current session vs accumulated closed duration, Stop button, and a quick button to open that task's time-log drawer.
4. **`SwitchTimerModal.tsx`**:
   - Accessible confirmation dialog triggered when a user starts a timer on task B while task A's timer is already running.
5. **`TaskTimeLogsDrawer.tsx`**:
   - Slide-over/modal panel for a selected task (`timeLogsTaskId` in `useUiStore`) displaying:
     - Active session duration (if running on this task) **separately** from accumulated closed duration (`accumulatedClosedSeconds`).
     - List of closed and active `TaskTimeLog` entries (`timer` vs `manual` badge, start/end times, duration, note).
     - Manual time-entry creation form + inline edit (including explicit "Clear note" / empty note -> `null`) and delete action for `manual` entries only.

---

## 3. Global Timer Bar Placement & Behavior

- **Placement (`src/app/layout/AppShell.tsx`):**
  - Wrap `<main>` in a right-hand column `<div className="flex min-w-0 flex-1 flex-col overflow-hidden">` and render `<GlobalTimerBar />` above `<main>` so it remains visible across **all** routes (`Today`, `Upcoming`, `Inbox`, `Notes`, `Settings`, etc.) without scrolling out of view.
- **Visibility:**
  - When `getActiveTimer` returns `null` (idle), render either a compact unobtrusive status strip (`No active focus timer`) or collapse cleanly — recommended: collapse cleanly when idle (height `0` / hidden) so calm workspace density is preserved, and appear immediately when a timer is active or loading/errored on stop.
- **Elapsed Time Calculation & Restart Recovery:**
  - On app launch, reload, or window focus, `useActiveTimerQuery` fetches `ActiveTimerView` (`timeLog.startAt`, `serverNowUtc`, `accumulatedClosedSeconds`).
  - A `1000ms` `setInterval` in `GlobalTimerBar` **only triggers a local React tick** (`nowMs = Date.now()`) to re-render the elapsed display from persisted `timeLog.startAt` (`Math.max(0, Math.floor((nowMs - Date.parse(startAt)) / 1000))`).
  - **Zero persistence in JS intervals** and **zero repeated DB polling** during the session.
  - If system time is earlier than `startAt`, `Math.max(0, ...)` clamps displayed session elapsed time to `00:00:00`.
  - **Session vs Accumulated Display:** Shows e.g. `Session 00:14:32` and `Task total 1h 20m` (or `Total 0m` if no closed logs yet) as two clearly labeled values.
- **Actions:**
  - **Stop:** Calls `stopActiveTimer(null)` with disabled/pending state while in flight; surfaces any `ErrorPayload` inline.
  - **View Logs:** Opens `TaskTimeLogsDrawer` for `activeTimer.timeLog.taskExecutionId`.

---

## 4. Task-Row Interaction Design (`TaskRow.tsx`)

- **Eligibility:**
  - Timer controls and time-log drawer trigger are enabled for non-deleted, non-terminal **`manual`**, **`recurring`**, and **`plan`** task executions (`status === "todo" || status === "in_progress"`).
  - Disabled/hidden for `done`, `cancelled`, `missed`, and `skipped` tasks (time logs remain viewable in read-only history via the Time Logs button if desired, while Start Timer and Create Manual Entry are disabled).
- **Controls on `TaskRow`:**
  - **Focus Timer button** (distinct icon/label from `todo <-> in_progress` manual status toggle, e.g., `Timer` / `Square` icon with `aria-label="Start focus timer"` or `"Stop focus timer"`):
    - If **this task** is the active timer: shows active indicator badge + live/running state and clicking triggers `stopActiveTimer(null)`.
    - If **no timer** is running: clicking calls `startTimer(task.id, null)` directly.
    - If **another task** is currently running: clicking opens `SwitchTimerModal` (stored in `useUiStore` as `pendingTimerSwitchTarget: { taskId, title }`) instead of calling `startTimer` or `switchTimer` immediately.
  - **Time Logs button** (`Clock` / `History` icon, `aria-label="Time logs"`): opens `TaskTimeLogsDrawer` for `task.id`.
- **Distinct Status vs Timer Controls:**
  - Keep existing manual-task `Play` (`Start task` / `Pause task` status toggle) clearly labeled (`Mark in progress` / `Move to todo`) or replaced/distinguished cleanly with `aria-label` so users never confuse status toggling with starting the global Focus Timer.

---

## 5. Timer-Switch Confirmation Design (`SwitchTimerModal.tsx`)

- **Trigger:** Clicking Start Timer on task B while `activeTimer` is running on task A (`activeTimer.timeLog.taskExecutionId !== task.id`).
- **Dialog Content:**
  - Displays the currently running task title (A) + live session elapsed time, and the target task title (B).
  - Explains clearly: *"Stopping '<Task A>' and starting a focus timer on '<Task B>'."*
  - Optional short stop-note input (`noteForStopped`) for the closing session on Task A.
  - Actions: **Cancel** (secondary, closes modal, restores focus) and **Switch Timer** (primary, calls `commands.switchTimer(targetTaskId, noteForStopped)`).
- **Safety & Error Handling:**
  - Disables buttons while `switchTimer` is pending.
  - If `switchTimer` fails (e.g., `TimeOverlap` or `InvalidTransition`), displays the backend `ErrorPayload.message` inside the dialog without closing or losing context; refreshes `activeTimer` query so UI never diverges from SQLite.

---

## 6. Manual Time-Entry Interaction Design (`TaskTimeLogsDrawer.tsx`)

- **Header:** Task title, task status badge, and separate summary pills:
  - `Current session`: live `HH:MM:SS` if `activeTimer` matches this task (else `Not running`).
  - `Logged total`: formatted `accumulatedClosedSeconds` (`SUM` of closed logs).
- **Configured Application Timezone Convention (Mandatory):**
  - All `datetime-local` inputs and displayed time-log timestamps use **Morrow's configured application timezone (`settings.timezone` from `queryKeys.settings`)**, never the operating system timezone and never `new Date(localStr)` OS-local parsing.
  - Reuse standard `Intl.DateTimeFormat` (`timeZone: settings.timezone`, `hourCycle: "h23"`, `fractionalSecondDigits: 3`, `formatToParts`) with zero new npm dependencies:
    - **UTC -> Configured Local (`utcIsoToConfiguredLocalInput`):** Formats a persisted UTC ISO timestamp into `YYYY-MM-DDTHH:mm:ss.SSS` (preserving millisecond precision, matching the backend's canonical `format_utc_ms`) in `settings.timezone` for display and edit form prefill (`step="0.001"` on edit `datetime-local` inputs).
    - **Configured Local -> UTC (`configuredLocalInputToUtcIso`):**
      1. Parse `(year, month, day, hour, minute, second, millisecond)` numerically from `datetime-local` (defaulting omitted `millisecond` to `0`) without OS-local `Date` parsing.
      2. Compute `approxUtcMs = Date.UTC(year, month - 1, day, hour, minute, second, millisecond)`.
      3. Sample probes across `[approxUtcMs - 15h, approxUtcMs + 15h]` (covering all IANA UTC offsets from `UTC-12:00` to `UTC+14:00` with margin) in 15-minute (`900_000 ms`) steps. For each probe `p`, format `p` in `settings.timezone` to observe its local offset `observedOffsetMs = Date.UTC(probeLocalParts) - p`, yielding exact candidate `candidateUtcMs = approxUtcMs - observedOffsetMs` (deduplicated via a `Set<number>`). This handles any offset or DST shift (including 30-minute and 45-minute zones) without assuming whole-hour transitions.
      4. Format every candidate `candidateUtcMs` back into `settings.timezone` with `Intl.DateTimeFormat` and compare all `(year, month, day, hour, minute, second, millisecond)` components against the requested local components; retain only exact matches.
      5. **If `matches.length === 0` (Nonexistent DST Local Time / Spring-Forward Gap, e.g. `2026-03-08T02:30` in `America/New_York`):** Reject with a clear validation message (*"Selected time does not exist in <timezone> due to a daylight-saving time transition."*) before calling Rust.
      6. **If `matches.length > 1` (Ambiguous DST Local Time / Fall-Back Fold, e.g. `2026-11-01T01:30` in `America/New_York` or `2026-04-05T01:30` in `Australia/Lord_Howe`):** Deterministically select `Math.min(...matches)` (the earliest UTC instant), formatting as canonical `YYYY-MM-DDTHH:mm:ss.SSSZ` (e.g. `2026-12-09T10:30:45.347Z` round-trips identically).
- **Create Manual Entry Form:**
  - Inputs: `Start` (`datetime-local`), `End` (`datetime-local`), `Note` (optional text).
  - Client-side pre-checks (UX convenience; Rust remains authoritative): required start/end, valid non-gap local time in `settings.timezone`, `end > start`, duration `>= 1s`, `start <= now` & `end <= now`.
  - Converts validated `settings.timezone` local inputs to canonical UTC ISO strings before calling `commands.createManualTimeLog`.
- **Time-Log List:**
  - Renders `summary.logs` ordered newest-first, distinguishing `Timer` vs `Manual` entries with badges, start/end timestamps formatted in `settings.timezone`, duration, and note.
  - **`manual` entries:**
    - **Edit:** Inline edit form prefilled via `utcIsoToConfiguredLocalInput(log, settings.timezone)` (`YYYY-MM-DDTHH:mm:ss.SSS`) plus an explicit **"Clear note"** action or empty-string handling mapped via the Gate 3A three-state patch contract (`note: null` clears, omitted preserves, non-empty string replaces) with `expectedVersion: log.version`. When a `datetime-local` field is unchanged from its prefilled value, preserve its original canonical UTC timestamp (or omit `startAt`/`endAt` from the patch) so editing only a note never alters timestamps.
    - **Delete:** Calls `commands.deleteManualTimeLog(log.id, log.version)`.
  - **`timer` entries:** Read-only in manual edit/delete UI (matches Gate 3A backend rule rejecting edits/deletes on `entry_type = 'timer'`).

---

## 7. Query Keys, Invalidation & Event Synchronization

### Query Keys (`src/lib/query-keys.ts`)
- Add:
  - `timer: ["timer"] as const`
  - `activeTimer: ["timer", "active"] as const`
  - `taskTimeSummary: (taskId: string) => ["timer", "task", taskId] as const`
- Update `queryRootsForDomain(domain)`:
  - `case "timer": return [queryKeys.timer];` (invalidates both `activeTimer` and every `taskTimeSummary(taskId)`).

### Invalidation & `DataChanged` Synchronization
- **Backend `DataChanged` (`AppProviders.tsx`):**
  - `start_timer` / `switch_timer` emit `["timer"]` (and `["timer", "tasks"]` when `todo -> in_progress`).
  - `stop_active_timer`, `create_manual_time_log`, `update_manual_time_log`, `delete_manual_time_log` emit `["timer"]`.
  - `set_task_status` (`done`/`cancelled`) and `delete_task` emit `["tasks", "timer"]` whenever an active timer was auto-stopped.
- **Mutation `onSuccess` Invalidation (Belt-and-Suspenders for Non-Tauri / Test Runtimes):**
  - Timer mutations invalidate `[...queryKeys.timer]` (and `[...queryKeys.tasks]` when `taskStatusChanged` is true on `startTimer` / `switchTimer`).
  - Update `useSetTaskStatusMutation` and `useDeleteTaskMutation` in `task-queries.ts` to invalidate **both** `[...queryKeys.tasks]` and `[...queryKeys.timer]` in `onSuccess`, guaranteeing no stale active timer remains in Vitest or non-event runtimes when a task is completed, cancelled, or deleted.
  - **No optimistic updates** on timer state: all timer transitions wait for authoritative Rust responses.

---

## 8. Loading, Error & Empty States

- **Loading:**
  - `GlobalTimerBar`: silent/non-jarring initial load (`getActiveTimer`); action buttons show pending state (`Stopping...`, `Switching...`).
  - `TaskTimeLogsDrawer`: loading skeleton/text while `getTaskTimeSummary` loads.
- **Error Handling (`ErrorCode` mapping):**
  - `TIMER_ALREADY_RUNNING`: Surface clear message and prompt user to stop or switch the active timer, while invalidating `queryKeys.activeTimer` to resync UI if stale.
  - `TIME_OVERLAP`: Surface inline validation/conflict alert inside `TaskTimeLogsDrawer` or `SwitchTimerModal` without clearing the user's form inputs.
  - `VALIDATION` / `INVALID_TRANSITION` / `NOT_FOUND` / `DB_ERROR`: Display `getErrorMessage(err, fallback)` inline in the active component (`TaskRow`, `GlobalTimerBar`, `SwitchTimerModal`, or `TaskTimeLogsDrawer`).
- **Empty State:**
  - `TaskTimeLogsDrawer` with `logs.length === 0`: clear calm message (*"No time logged for this task yet. Start a focus timer or add a manual entry."*).

---

## 9. Accessibility & Native macOS Testing Strategy

- **Accessibility, Focus Management & Bidirectional Modal Exclusivity:**
  - **Single Active Modal Invariant (Enforced at Store-Action Level):** Only one focus-trapping dialog (`QuickCaptureModal`, `SwitchTimerModal`, or `TaskTimeLogsDrawer`) may be active at a time, enforced bidirectionally in `ui-store.ts` without introducing a global modal manager:
    - `openQuickCapture`: refuses to open while `pendingTimerSwitchTarget !== null || timeLogsTaskId !== null`.
    - `openTimerSwitchModal(target)`: refuses to open while `quickCaptureOpen === true || timeLogsTaskId !== null`.
    - `openTaskTimeLogs(taskId)`: refuses to open while `quickCaptureOpen === true || pendingTimerSwitchTarget !== null`.
    - In `QuickCaptureModal.tsx`, also suppress the `Cmd/Ctrl+K` `window` `keydown` handler while `pendingTimerSwitchTarget !== null || timeLogsTaskId !== null` (preserving normal `Cmd/Ctrl+K` toggle behavior when no conflicting surface is active).
  - `SwitchTimerModal` and `TaskTimeLogsDrawer` reuse the `QuickCaptureModal` focus-management pattern: capture `document.activeElement` on open, focus initial control, trap `Tab`/`Shift+Tab`, close on `Escape` (when not submitting), and restore focus to the invoking control on close.
  - `GlobalTimerBar` uses `aria-live="off"` on the 1-second ticking clock (avoiding screen-reader announcement spam every second) and clear `aria-label`s on Stop / View Logs buttons.
  - All task-row timer controls are native `<button type="button">` elements with descriptive `aria-label`s.
- **Native macOS Interaction Testing (Gate 3B Verification):**
  - Run `pnpm tauri dev` on macOS and manually verify:
    1. Start timer -> quit/relaunch app -> active timer recovers with accurate elapsed time.
    2. Start timer on task B while A is running -> confirmation modal appears -> switch updates both bar and task statuses.
    3. Complete/cancel/delete active task -> global timer bar clears immediately.
    4. Create, edit (including clearing note), and delete manual time entry, plus `TIME_OVERLAP` error feedback.

---

## 10. Files Expected to Be Created or Modified

- **Create:**
  - `src/features/timer/timer-queries.ts`
  - `src/features/timer/time-format.ts`
  - `src/features/timer/GlobalTimerBar.tsx`
  - `src/features/timer/SwitchTimerModal.tsx`
  - `src/features/timer/TaskTimeLogsDrawer.tsx`
  - `src/features/timer/TimerFlow.test.tsx` (Vitest + Testing Library integration tests)
- **Modify:**
  - `src/lib/query-keys.ts` (add `timer`, `activeTimer`, `taskTimeSummary` + `queryRootsForDomain("timer")`)
  - `src/stores/ui-store.ts` (add `timeLogsTaskId`, `pendingTimerSwitchTarget`, and bidirectional exclusivity guards on `openQuickCapture`, `openTimerSwitchModal`, and `openTaskTimeLogs`)
  - `src/features/inbox/QuickCaptureModal.tsx` (suppress `Cmd/Ctrl+K` while `SwitchTimerModal` or `TaskTimeLogsDrawer` is active)
  - `src/app/layout/AppShell.tsx` (mount `GlobalTimerBar`, `SwitchTimerModal`, `TaskTimeLogsDrawer`)
  - `src/features/tasks/task-queries.ts` (invalidate `queryKeys.timer` in `useSetTaskStatusMutation` & `useDeleteTaskMutation`)
  - `src/features/tasks/TaskRow.tsx` (add Start/Stop/Switch timer button + Time Logs button)
  - `src/features/today/TodayPage.test.tsx` / `src/app/layout/AppShell.test.tsx` (update/mock `getActiveTimer` where `AppShell` renders)

---

## 11. Implementation Sequence (Small Steps)

1. **Query keys, Zustand UI state, formatting & query hooks:** Update `query-keys.ts`, `ui-store.ts`, `task-queries.ts`, and create `time-format.ts` + `timer-queries.ts`.
2. **Global Timer Bar & AppShell integration:** Create `GlobalTimerBar.tsx`, mount in `AppShell.tsx`, verify live tick, zero-clamp, stop, and restart recovery.
3. **Task-row timer controls & Switch Confirmation Modal:** Create `SwitchTimerModal.tsx` with focus trap/restore, wire `TaskRow.tsx` start/stop/switch + Time Logs trigger.
4. **Manual Time-Entry Drawer:** Create `TaskTimeLogsDrawer.tsx` with session vs accumulated display, create, inline edit (with note clearing), delete, and error handling.
5. **Frontend tests & native macOS verification:** Add comprehensive Vitest tests, run `pnpm build` and `pnpm test`, and run manual `pnpm tauri dev` macOS checks.

---

## 12. Acceptance Criteria & Test Plan

- **Acceptance Criteria:**
  1. `GlobalTimerBar` displays active task, live session duration (separate from accumulated closed duration), Stop button, and recovers across app restarts without DB polling.
  2. `TaskRow` supports Start/Stop/Switch for non-terminal `manual`, `recurring`, and `plan` tasks and blocks invalid states.
  3. Switching active timers always prompts via `SwitchTimerModal` before invoking `switchTimer`.
  4. `TaskTimeLogsDrawer` supports manual create, edit (including clearing note to `null`), and delete, while keeping `timer` logs read-only.
  5. `DataChanged` and mutation `onSuccess` keep timer + task queries synchronized when starting, stopping, switching, completing, cancelling, or deleting tasks.
  6. `TIMER_ALREADY_RUNNING`, `TIME_OVERLAP`, and validation errors display cleanly without optimistic state corruption.
  7. Bidirectional modal exclusivity: store actions (`openQuickCapture`, `openTimerSwitchModal`, `openTaskTimeLogs`) and `Cmd/Ctrl+K` enforce that at most one modal/drawer is open at a time, keeping focus contained inside the active dialog.
  8. Configured-timezone `datetime-local` conversion handles non-OS timezones, 30-minute and 60-minute DST folds (selecting the earliest UTC instant), and nonexistent DST gaps accurately.
  9. `pnpm build` and `pnpm test` pass with zero TypeScript/test errors.
- **Test Plan (Vitest + Testing Library):**
  - `GlobalTimerBar`: renders active timer, ticks elapsed time using fake timers, clamps negative elapsed (`now < start_at`) to `00:00:00`, stops timer, displays session vs accumulated totals separately.
  - `TaskRow` + `SwitchTimerModal`: starts timer when idle, opens confirmation modal when another timer is active, traps `Tab`/`Shift+Tab` and restores focus on close, calls `switchTimer` on confirm, surfaces `TIME_OVERLAP` on error.
  - `Bidirectional modal exclusivity`:
    - `openQuickCapture` store action blocked while `SwitchTimerModal` is open.
    - `openQuickCapture` store action blocked while `TaskTimeLogsDrawer` is open.
    - `openTimerSwitchModal` store action blocked while Quick Capture is open.
    - `openTaskTimeLogs` store action blocked while Quick Capture is open.
    - `openTimerSwitchModal` store action blocked while `timeLogsTaskId` is active.
    - `openTaskTimeLogs` store action blocked while `pendingTimerSwitchTarget` is active.
    - `Cmd/Ctrl+K` suppressed while `SwitchTimerModal` is open and while `TaskTimeLogsDrawer` is open, with focus remaining contained in the currently active dialog.
  - `Configured timezone, millisecond precision & DST (time-format.ts & TaskTimeLogsDrawer)`:
    - Configured `settings.timezone` differing from the OS timezone (e.g., `"America/New_York"`), normal local-to-UTC and UTC-to-local conversions.
    - Round-trip a timestamp with nonzero milliseconds (`2026-12-09T10:30:45.347Z`) and verify exact millisecond preservation.
    - Edit only a manual-entry note in `TaskTimeLogsDrawer` and verify `startAt` and `endAt` remain unchanged; verify an actual time edit still normalizes and validates correctly.
    - Ambiguous DST fall-back in `"America/New_York"` (`2026-11-01T01:30` -> earliest UTC instant `2026-11-01T05:30:00.000Z`).
    - Ambiguous 30-minute DST fall-back in `"Australia/Lord_Howe"` (`2026-04-05T01:30` -> earliest UTC instant `2026-04-04T14:30:00.000Z`).
    - Nonexistent DST spring-forward in `"America/New_York"` (`2026-03-08T02:30` -> rejected with clear validation message).
  - `TaskTimeLogsDrawer`: creates manual entry, edits entry and clears note (`note: null`), deletes entry, renders `TIME_OVERLAP` and sub-second validation errors without wiping form input.
  - Lifecycle sync: completing/deleting an active task invalidates `queryKeys.timer` and clears `GlobalTimerBar`.

---

## 13. Assumptions & Unresolved Decisions

- **No backend defects or missing commands identified:** Gate 3A (`src/lib/bindings.ts`) covers every required Gate 3B operation.
- **Confirmed UX defaults (confirmable before Gate 3B authorization if different):**
  1. `GlobalTimerBar` collapses when no timer is active rather than occupying permanent vertical space while idle.
  2. `TaskTimeLogsDrawer` opens via a dedicated `Time logs` button on `TaskRow` (keeping `TodayPage` and `UpcomingPage` uncluttered).
  3. Non-manual (`recurring` / `plan`) task rows that appear in future milestones will automatically inherit `TaskRow` timer controls.

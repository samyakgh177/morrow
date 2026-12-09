# Morrow — M4 Gate 4B: Recurring Tasks UI Implementation Plan

> **Status:** Implementation Plan (Planning Only — No code, tests, or bindings modified)  
> **Backend Source of Truth:** Gate 4A (`src-tauri/src/commands/recurrence.rs`, `src/lib/bindings.ts`)

---

## 1. User Workflows

1. **Manage Recurring Series (`RecurringPage`):**
   - View active, paused, ended, and archived/deleted recurring task series with frequency/schedule summary, `missed_policy`, and next/horizon status.
   - Create a new recurring task with title, description, priority, planned times, estimate, notes, `missed_policy` (`keep_as_missed` | `skip` | `ask`), frequency (`daily` | `weekly` | `monthly` | `yearly` | `interval`), `interval_value`, weekdays, `month_day` / `month_last_day`, `timezone`, `start_date`, `end_date`, and `max_occurrences`.
   - Pause, resume, end, or soft-delete a series, and edit a series with `entire_series_future_only`.
2. **Today & Upcoming Execution (`TodayPage`, `UpcomingPage`, `TaskRow`):**
   - View recurring occurrences visually distinct from manual tasks (`Recurring` badge, status badges for `missed` and `skipped`, non-rollover indicator).
   - Complete, reopen, skip, or delete recurring occurrences, and start/stop/switch Focus Timer + inspect Time Logs (using existing Gate 3B controls).
   - Edit a recurring occurrence via a scope-picker modal: **This occurrence only**, **This and future occurrences**, or **Entire series, future only**.
3. **Missed-Occurrence Prompts (`ask` Policy):**
   - When `evaluateRecurrence` returns `pendingMissedPrompts`, render `PendingMissedPanel` at the top of `TodayPage` allowing the user to **Complete**, **Keep Missed**, or **Skip** each overdue `ask` occurrence via `setRecurringOccurrenceStatus`.
4. **Automatic Launch & Focus Lifecycle:**
   - Run `evaluateRecurrence` alongside `runRollover` on app launch, window focus regain, and Today/Upcoming mount/refresh, coalesced to prevent overlapping runs.

---

## 2. UI Components & Responsibilities

- **`src/features/recurrence/recurrence-queries.ts`**:
  - TanStack Query hooks (`useRecurringSeriesListQuery`, `useRecurringSeriesQuery`, `useSeriesOccurrencesQuery`) and mutations (`useCreateRecurringTaskMutation`, `useUpdateRecurringSeriesMutation`, `useUpdateRecurringOccurrenceMutation`, `useSetRecurringOccurrenceStatusMutation`, `usePauseSeriesMutation`, `useResumeSeriesMutation`, `useEndSeriesMutation`, `useDeleteSeriesMutation`, `useDeleteOccurrenceMutation`, `useRestoreOccurrenceMutation`).
- **`src/features/recurrence/RecurringPage.tsx`**:
  - Dedicated route (`"recurring"` in `NAV_ITEMS` under `Daily`) listing recurring series, status filter (`active` / `paused` / `ended`), Pause/Resume/End/Delete actions, and opening `RecurringSeriesFormModal`.
- **`src/features/recurrence/RecurringSeriesFormModal.tsx`**:
  - Accessible modal for creating a new recurring series or editing an existing series (`entire_series_future_only` / `this_and_future`), supporting all 5 frequencies and schedule fields (`weekdays`, `month_day` vs `month_last_day`, `interval_value`, `start_date`, `end_date`, `max_occurrences`, `timezone`, `missed_policy`). Reuses `useModalFocusTrap` and enforces bidirectional modal exclusivity in `useUiStore`.
- **`src/features/recurrence/RecurringEditScopeModal.tsx`**:
  - Triggered when editing a recurring occurrence from `TaskRow`: lets the user choose **This occurrence only** (`updateRecurringOccurrence`), **This and future** (`updateRecurringSeries` with `anchorDate: task.originalDate ?? task.scheduledDate`), or **Entire series, future only** (`updateRecurringSeries`).
- **`src/features/recurrence/PendingMissedPanel.tsx`**:
  - Renders `pendingMissedPrompts` (`ask` policy) on `TodayPage` with **Complete** (`done`), **Keep Missed** (`missed`), and **Skip** (`skipped`) buttons calling `setRecurringOccurrenceStatus`.
- **`src/features/tasks/TaskRow.tsx` (Enhanced for `source === "recurring"`):**
  - Distinct `Recurring` badge + `Missed` / `Skipped` status pills.
  - Checkbox calls `setRecurringOccurrenceStatus` (`done` / `todo`) for recurring tasks (including recovery from `missed`).
  - Quick `Skip` action on `todo`/`in_progress`/`missed` recurring occurrences; `Edit` opens `RecurringEditScopeModal`; `Delete` calls `deleteRecurringOccurrence`.
  - Preserves all existing manual task and Focus Timer / Time Logs behavior.

---

## 3. Existing Commands & Bindings Used (`src/lib/bindings.ts`)

All 14 Gate 4A commands are already generated and typed:
- `commands.createRecurringTask(input)`
- `commands.getRecurringSeries(recurringTaskId)`
- `commands.listRecurringSeries(includeDeleted, statusFilter)`
- `commands.listOccurrencesForSeries(recurringTaskId, includeDeleted)`
- `commands.evaluateRecurrence()`
- `commands.pauseRecurringSeries(recurringTaskId)`
- `commands.resumeRecurringSeries(recurringTaskId)`
- `commands.endRecurringSeries(recurringTaskId)`
- `commands.deleteRecurringSeries(recurringTaskId)`
- `commands.setRecurringOccurrenceStatus(occurrenceId, status)`
- `commands.updateRecurringOccurrence(input)`
- `commands.updateRecurringSeries(input)`
- `commands.deleteRecurringOccurrence(occurrenceId)`
- `commands.restoreRecurringOccurrence(occurrenceId)`

---

## 4. Files Expected to Change

- **Create:**
  - `src/features/recurrence/recurrence-queries.ts`
  - `src/features/recurrence/RecurringPage.tsx`
  - `src/features/recurrence/RecurringSeriesFormModal.tsx`
  - `src/features/recurrence/RecurringEditScopeModal.tsx`
  - `src/features/recurrence/PendingMissedPanel.tsx`
  - `src/features/recurrence/RecurrenceFlow.test.tsx`
- **Modify:**
  - `src/lib/query-keys.ts` (add `recurrence`, `pendingMissedPrompts`, and `queryRootsForDomain("recurrence")`)
  - `src/stores/ui-store.ts` (add `recurringModalOpen` / `editingRecurringOccurrence` with bidirectional exclusivity guards alongside Quick Capture and timer modals)
  - `src/app/navigation/nav-items.ts` & `src/App.tsx` (add `"recurring"` route and render `RecurringPage`)
  - `src/features/rollover/useRolloverLifecycle.ts` (coalesce `commands.evaluateRecurrence()` with `runRollover` on launch, focus regain, and Today/Upcoming refresh)
  - `src/features/tasks/TaskRow.tsx` (enable recurring status transitions, `Missed`/`Skipped` badges, skip, delete, and scoped edit trigger)
  - `src/features/today/TodayPage.tsx` & `src/features/upcoming/UpcomingPage.tsx` (render `PendingMissedPanel` on Today, show recurring occurrences distinctly, and surface `missed` recovery actions)
  - `src/features/inbox/QuickCaptureModal.tsx` (include recurring modal state in `hasBlockingModalOpen`)

---

## 5. Query Invalidation & Lifecycle Integration

- **Query Keys (`src/lib/query-keys.ts`):**
  - `recurrence: ["recurrence"] as const`
  - `pendingMissedPrompts: ["recurrence", "pendingMissed"] as const`
  - `queryRootsForDomain("recurrence")` returns `[queryKeys.recurrence]`.
- **Lifecycle Coalescing (`useRolloverLifecycle.ts`):**
  - Extend the existing launch/focus/manual trigger so `triggerRolloverRun` (or a sibling coalesced `triggerRecurrenceEvaluation` called alongside it with `inFlightRecurrence` + `AUTO_COALESCE_MS = 400`) invokes `commands.evaluateRecurrence()`.
  - On success: writes `queryClient.setQueryData(queryKeys.pendingMissedPrompts, result.pendingMissedPrompts)`, and if `generatedCount > 0 || autoMissedCount > 0 || autoSkippedCount > 0`, invalidates `[...queryKeys.tasks]` and `[...queryKeys.recurrence]`; if `result.stoppedActiveTimer`, also invalidates `[...queryKeys.timer]`.
- **Mutation Invalidations:**
  - `setRecurringOccurrenceStatus` & `deleteRecurringOccurrence` invalidate `[...queryKeys.tasks]`, `[...queryKeys.recurrence]`, and (when `stoppedActiveTimer` or deleting) `[...queryKeys.timer]`.
  - `createRecurringTask`, `updateRecurringSeries`, `updateRecurringOccurrence`, `pause`/`resume`/`end`/`deleteSeries` invalidate `[...queryKeys.recurrence]` and `[...queryKeys.tasks]`.
  - `DataChanged` events from Rust (`Recurrence`, `Tasks`, `Timer`) automatically invalidate matching query roots via `AppProviders.tsx`.

---

## 6. Focused Test Plan (`RecurrenceFlow.test.tsx` + Existing Suites)

1. **Recurring Series Management:** Create daily/weekly/monthly (`month_day` & `month_last_day`)/yearly/interval series via `RecurringSeriesFormModal`, pause, resume, end, and delete series.
2. **Today & Upcoming Integration:** Recurring occurrences display `Recurring` badge, `missed`/`skipped` badges, complete/reopen/skip/delete actions, and `PendingMissedPanel` resolves `ask` prompts (`Complete`, `Keep Missed`, `Skip`).
3. **Three Edit Scopes:** Editing a recurring occurrence opens `RecurringEditScopeModal` and invokes `updateRecurringOccurrence` (`this_occurrence_only`) or `updateRecurringSeries` (`this_and_future` / `entire_series_future_only`).
4. **Lifecycle Integration:** Launch/focus coalescing calls `evaluateRecurrence` without overlapping duplicate IPC calls, populates `pendingMissedPrompts`, and invalidates `tasks`/`timer` when changes occur.
5. **Accessibility & Exclusivity:** Focus trapping/restoration on `RecurringSeriesFormModal` and `RecurringEditScopeModal`, and bidirectional exclusivity with Quick Capture.
6. **Full Checks:** `pnpm test`, `pnpm build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `git diff --check`.

---

## 7. Implementation Sequence (Vertical Slices)

1. **Slice 1 — Query Keys, Lifecycle & Recurring Series Page:** `query-keys.ts`, `recurrence-queries.ts`, `useRolloverLifecycle.ts` (`evaluateRecurrence` coalescing), `nav-items.ts`, `App.tsx`, `RecurringPage.tsx`, `RecurringSeriesFormModal.tsx`.
2. **Slice 2 — TaskRow, Edit Scopes & Missed Prompts:** `ui-store.ts`, `QuickCaptureModal.tsx`, `RecurringEditScopeModal.tsx`, `PendingMissedPanel.tsx`, `TaskRow.tsx`, `TodayPage.tsx`, `UpcomingPage.tsx`.
3. **Slice 3 — Tests & Full Verification:** `RecurrenceFlow.test.tsx`, update any affected existing test mocks (`TodayPage.test.tsx` / `UpcomingPage.test.tsx`), run `pnpm test`, `pnpm build`, `cargo test`, `cargo clippy`, and `git diff --check`.

---

## 8. Blockers

- **None.** All 14 Gate 4A commands and generated TypeScript bindings in `src/lib/bindings.ts` are verified and sufficient for Gate 4B.

import { create } from "zustand";
import type { NavRouteId } from "../app/navigation/nav-items";
import type { Area, Goal, Habit, Plan, Project, TaskExecution } from "../lib/bindings";

export interface PendingTimerSwitchTarget {
  taskId: string;
  title: string;
}

export type RecurringModalState =
  | { mode: "create" }
  | { mode: "edit"; recurringTaskId: string; scope: "entire_series_future_only" | "this_and_future"; anchorDate?: string | null };

export type CalendarEventModalState =
  | { mode: "create"; defaultDate: string }
  | { mode: "edit"; eventId: string };

export type CalendarTaskModalState =
  | { mode: "create"; defaultDate: string }
  | { mode: "reschedule"; task: TaskExecution };

export type HabitModalState =
  | { mode: "create" }
  | { mode: "edit"; habit: Habit };

export type HabitLogModalState = {
  habit: Habit;
  defaultDate: string;
};

export type AreaModalState =
  | { mode: "create" }
  | { mode: "edit"; area: Area };

export type GoalModalState =
  | { mode: "create"; defaultAreaId?: string | null }
  | { mode: "edit"; goal: Goal };

export type ProjectModalState =
  | { mode: "create"; defaultAreaId?: string | null }
  | { mode: "edit"; project: Project };

export type PlanModalState =
  | { mode: "create" }
  | { mode: "edit"; plan: Plan };

export interface JournalReflectionDraft {
  wentWell: string;
  toImprove: string;
  notes: string;
}

export interface JournalNoteDraft {
  title: string;
  body: string;
}

interface UiState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  commandPaletteOpen: boolean;
  quickCaptureOpen: boolean;
  createNoteRequested: boolean;
  timeLogsTaskId: string | null;
  pendingTimerSwitchTarget: PendingTimerSwitchTarget | null;
  recurringModal: RecurringModalState | null;
  editingRecurringOccurrence: TaskExecution | null;
  calendarEventModal: CalendarEventModalState | null;
  calendarTaskModal: CalendarTaskModalState | null;
  habitModal: HabitModalState | null;
  habitLogModal: HabitLogModalState | null;
  habitDetailId: string | null;
  areaModal: AreaModalState | null;
  areaDetailId: string | null;
  goalModal: GoalModalState | null;
  goalDetailId: string | null;
  projectModal: ProjectModalState | null;
  projectDetailId: string | null;
  planModal: PlanModalState | null;
  editingPlanId: string | null;
  planDetailId: string | null;
  planSessionId: string | null;
  rolloverRunning: boolean;
  rolloverError: string | null;
  journalSelectedDate: string;
  journalReflectionDraftsByDate: Record<string, JournalReflectionDraft>;
  journalNoteDraftsById: Record<string, JournalNoteDraft>;
  journalEditingNoteId: string | null;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
  openCommandPalette: () => void;
  closeCommandPalette: () => void;
  toggleCommandPalette: () => void;
  openQuickCapture: () => void;
  closeQuickCapture: () => void;
  requestCreateNote: () => void;
  clearCreateNoteRequest: () => void;
  openTaskTimeLogs: (taskId: string) => void;
  closeTaskTimeLogs: () => void;
  openTimerSwitchModal: (target: PendingTimerSwitchTarget) => void;
  closeTimerSwitchModal: () => void;
  openRecurringModal: (modal: RecurringModalState) => void;
  closeRecurringModal: () => void;
  openRecurringOccurrenceEdit: (occurrence: TaskExecution) => void;
  closeRecurringOccurrenceEdit: () => void;
  openCalendarEventModal: (modal: CalendarEventModalState) => void;
  closeCalendarEventModal: () => void;
  openCalendarTaskModal: (modal: CalendarTaskModalState) => void;
  closeCalendarTaskModal: () => void;
  openHabitModal: (modal: HabitModalState) => void;
  closeHabitModal: () => void;
  openHabitLogModal: (modal: HabitLogModalState) => void;
  closeHabitLogModal: () => void;
  openHabitDetail: (habitId: string) => void;
  closeHabitDetail: () => void;
  openAreaModal: (modal: AreaModalState) => void;
  closeAreaModal: () => void;
  openAreaDetail: (areaId: string) => void;
  closeAreaDetail: () => void;
  openGoalModal: (modal: GoalModalState) => void;
  closeGoalModal: () => void;
  openGoalDetail: (goalId: string) => void;
  closeGoalDetail: () => void;
  openProjectModal: (modal: ProjectModalState) => void;
  closeProjectModal: () => void;
  openProjectDetail: (projectId: string) => void;
  closeProjectDetail: () => void;
  openPlanModal: (modal: PlanModalState) => void;
  closePlanModal: () => void;
  openPlanEditor: (planId: string) => void;
  closePlanEditor: () => void;
  openPlanDetail: (planId: string) => void;
  closePlanDetail: () => void;
  openPlanSession: (sessionId: string) => void;
  closePlanSession: () => void;
  setRolloverStatus: (status: { isRunning: boolean; error: string | null }) => void;
  setJournalSelectedDate: (date: string) => void;
  setJournalReflectionDraft: (date: string, draft: JournalReflectionDraft) => void;
  clearJournalReflectionDraftIfUnchanged: (date: string, submitted: JournalReflectionDraft) => void;
  setJournalNoteDraft: (noteId: string, draft: JournalNoteDraft) => void;
  clearJournalNoteDraftIfUnchanged: (noteId: string, submitted: JournalNoteDraft) => boolean;
  setJournalEditingNoteId: (noteId: string | null) => void;
}

export function hasOtherModalOpen(
  state: UiState,
  except?:
    | "commandPalette"
    | "quickCapture"
    | "timeLogs"
    | "timerSwitch"
    | "recurringModal"
    | "occurrenceEdit"
    | "calendarEventModal"
    | "calendarTaskModal"
    | "habitModal"
    | "habitLogModal"
    | "habitDetail"
    | "areaModal"
    | "areaDetail"
    | "goalModal"
    | "goalDetail"
    | "projectModal"
    | "projectDetail"
    | "planModal"
    | "planDetail"
    | "planSession",
): boolean {
  return (
    (except !== "commandPalette" && state.commandPaletteOpen) ||
    (except !== "quickCapture" && state.quickCaptureOpen) ||
    (except !== "timeLogs" && state.timeLogsTaskId !== null) ||
    (except !== "timerSwitch" && state.pendingTimerSwitchTarget !== null) ||
    (except !== "recurringModal" && state.recurringModal !== null) ||
    (except !== "occurrenceEdit" && state.editingRecurringOccurrence !== null) ||
    (except !== "calendarEventModal" && state.calendarEventModal !== null) ||
    (except !== "calendarTaskModal" && state.calendarTaskModal !== null) ||
    (except !== "habitModal" && state.habitModal !== null) ||
    (except !== "habitLogModal" && state.habitLogModal !== null) ||
    (except !== "habitDetail" && state.habitDetailId !== null) ||
    (except !== "areaModal" && state.areaModal !== null) ||
    (except !== "areaDetail" && state.areaDetailId !== null) ||
    (except !== "goalModal" && state.goalModal !== null) ||
    (except !== "goalDetail" && state.goalDetailId !== null) ||
    (except !== "projectModal" && state.projectModal !== null) ||
    (except !== "projectDetail" && state.projectDetailId !== null) ||
    (except !== "planModal" && state.planModal !== null) ||
    (except !== "planDetail" && except !== "planSession" && state.planDetailId !== null) ||
    (except !== "planSession" &&
      except !== "timerSwitch" &&
      except !== "timeLogs" &&
      state.planSessionId !== null)
  );
}

/**
 * Ephemeral UI-only state store. Never persists backend entities or business rules.
 * Enforces bidirectional single-active-modal exclusivity across all dialogs/drawers.
 */
export const useUiStore = create<UiState>((set) => ({
  activeRoute: "today",
  sidebarCollapsed: false,
  commandPaletteOpen: false,
  quickCaptureOpen: false,
  createNoteRequested: false,
  timeLogsTaskId: null,
  pendingTimerSwitchTarget: null,
  recurringModal: null,
  editingRecurringOccurrence: null,
  calendarEventModal: null,
  calendarTaskModal: null,
  habitModal: null,
  habitLogModal: null,
  habitDetailId: null,
  areaModal: null,
  areaDetailId: null,
  goalModal: null,
  goalDetailId: null,
  projectModal: null,
  projectDetailId: null,
  planModal: null,
  editingPlanId: null,
  planDetailId: null,
  planSessionId: null,
  rolloverRunning: false,
  rolloverError: null,
  journalSelectedDate: "",
  journalReflectionDraftsByDate: {},
  journalNoteDraftsById: {},
  journalEditingNoteId: null,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  setJournalSelectedDate: (journalSelectedDate) => set({ journalSelectedDate }),
  setJournalReflectionDraft: (date, draft) =>
    set((state) => ({
      journalReflectionDraftsByDate: {
        ...state.journalReflectionDraftsByDate,
        [date]: draft,
      },
    })),
  clearJournalReflectionDraftIfUnchanged: (date, submitted) =>
    set((state) => {
      const cur = state.journalReflectionDraftsByDate[date];
      if (
        !cur ||
        cur.wentWell !== submitted.wentWell ||
        cur.toImprove !== submitted.toImprove ||
        cur.notes !== submitted.notes
      ) {
        return state;
      }
      const next = { ...state.journalReflectionDraftsByDate };
      delete next[date];
      return { journalReflectionDraftsByDate: next };
    }),
  setJournalNoteDraft: (noteId, draft) =>
    set((state) => ({
      journalNoteDraftsById: {
        ...state.journalNoteDraftsById,
        [noteId]: draft,
      },
    })),
  clearJournalNoteDraftIfUnchanged: (noteId, submitted) => {
    let cleared = false;
    set((state) => {
      const cur = state.journalNoteDraftsById[noteId];
      if (!cur) {
        cleared = true;
        return state;
      }
      if (cur.title !== submitted.title || cur.body !== submitted.body) {
        return state;
      }
      cleared = true;
      const next = { ...state.journalNoteDraftsById };
      delete next[noteId];
      return { journalNoteDraftsById: next };
    });
    return cleared;
  },
  setJournalEditingNoteId: (journalEditingNoteId) => set({ journalEditingNoteId }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  openCommandPalette: () =>
    set((state) => {
      if (hasOtherModalOpen(state, "commandPalette")) {
        return state;
      }
      return { commandPaletteOpen: true };
    }),
  closeCommandPalette: () => set({ commandPaletteOpen: false }),
  toggleCommandPalette: () =>
    set((state) => {
      if (state.commandPaletteOpen) {
        return { commandPaletteOpen: false };
      }
      if (hasOtherModalOpen(state, "commandPalette")) {
        return state;
      }
      return { commandPaletteOpen: true };
    }),
  openQuickCapture: () =>
    set((state) => {
      if (hasOtherModalOpen(state, "quickCapture")) {
        return state;
      }
      return { quickCaptureOpen: true };
    }),
  closeQuickCapture: () => set({ quickCaptureOpen: false }),
  requestCreateNote: () => set({ activeRoute: "notes", createNoteRequested: true }),
  clearCreateNoteRequest: () => set({ createNoteRequested: false }),
  openTaskTimeLogs: (taskId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "timeLogs")) {
        return state;
      }
      return { timeLogsTaskId: taskId };
    }),
  closeTaskTimeLogs: () => set({ timeLogsTaskId: null }),
  openTimerSwitchModal: (target) =>
    set((state) => {
      if (hasOtherModalOpen(state, "timerSwitch")) {
        return state;
      }
      return { pendingTimerSwitchTarget: target };
    }),
  closeTimerSwitchModal: () => set({ pendingTimerSwitchTarget: null }),
  openRecurringModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "recurringModal")) {
        return state;
      }
      return { recurringModal: modal };
    }),
  closeRecurringModal: () => set({ recurringModal: null }),
  openRecurringOccurrenceEdit: (occurrence) =>
    set((state) => {
      if (hasOtherModalOpen(state, "occurrenceEdit")) {
        return state;
      }
      return { editingRecurringOccurrence: occurrence };
    }),
  closeRecurringOccurrenceEdit: () => set({ editingRecurringOccurrence: null }),
  openCalendarEventModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "calendarEventModal")) {
        return state;
      }
      return { calendarEventModal: modal };
    }),
  closeCalendarEventModal: () => set({ calendarEventModal: null }),
  openCalendarTaskModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "calendarTaskModal")) {
        return state;
      }
      return { calendarTaskModal: modal };
    }),
  closeCalendarTaskModal: () => set({ calendarTaskModal: null }),
  openHabitModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "habitModal")) {
        return state;
      }
      return { habitModal: modal };
    }),
  closeHabitModal: () => set({ habitModal: null }),
  openHabitLogModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "habitLogModal")) {
        return state;
      }
      return { habitLogModal: modal };
    }),
  closeHabitLogModal: () => set({ habitLogModal: null }),
  openHabitDetail: (habitId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "habitDetail")) {
        return state;
      }
      return { habitDetailId: habitId };
    }),
  closeHabitDetail: () => set({ habitDetailId: null }),
  openAreaModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "areaModal")) {
        return state;
      }
      return { areaModal: modal };
    }),
  closeAreaModal: () => set({ areaModal: null }),
  openAreaDetail: (areaId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "areaDetail")) {
        return state;
      }
      return { areaDetailId: areaId };
    }),
  closeAreaDetail: () => set({ areaDetailId: null }),
  openGoalModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "goalModal")) {
        return state;
      }
      return { goalModal: modal };
    }),
  closeGoalModal: () => set({ goalModal: null }),
  openGoalDetail: (goalId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "goalDetail")) {
        return state;
      }
      return { goalDetailId: goalId };
    }),
  closeGoalDetail: () => set({ goalDetailId: null }),
  openProjectModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "projectModal")) {
        return state;
      }
      return { projectModal: modal };
    }),
  closeProjectModal: () => set({ projectModal: null }),
  openProjectDetail: (projectId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "projectDetail")) {
        return state;
      }
      return { projectDetailId: projectId };
    }),
  closeProjectDetail: () => set({ projectDetailId: null }),
  openPlanModal: (modal) =>
    set((state) => {
      if (hasOtherModalOpen(state, "planModal")) {
        return state;
      }
      return { planModal: modal };
    }),
  closePlanModal: () => set({ planModal: null }),
  openPlanEditor: (planId) => set({ editingPlanId: planId }),
  closePlanEditor: () => set({ editingPlanId: null }),
  openPlanDetail: (planId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "planDetail")) {
        return state;
      }
      return { planDetailId: planId };
    }),
  closePlanDetail: () => set({ planDetailId: null }),
  openPlanSession: (sessionId) =>
    set((state) => {
      if (hasOtherModalOpen(state, "planSession")) {
        return state;
      }
      return { planSessionId: sessionId };
    }),
  closePlanSession: () => set({ planSessionId: null }),
  setRolloverStatus: ({ isRunning, error }) =>
    set({ rolloverRunning: isRunning, rolloverError: error }),
}));

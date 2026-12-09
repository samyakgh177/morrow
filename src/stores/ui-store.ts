import { create } from "zustand";
import type { NavRouteId } from "../app/navigation/nav-items";

export interface PendingTimerSwitchTarget {
  taskId: string;
  title: string;
}

interface UiState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  quickCaptureOpen: boolean;
  timeLogsTaskId: string | null;
  pendingTimerSwitchTarget: PendingTimerSwitchTarget | null;
  rolloverRunning: boolean;
  rolloverError: string | null;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
  openQuickCapture: () => void;
  closeQuickCapture: () => void;
  openTaskTimeLogs: (taskId: string) => void;
  closeTaskTimeLogs: () => void;
  openTimerSwitchModal: (target: PendingTimerSwitchTarget) => void;
  closeTimerSwitchModal: () => void;
  setRolloverStatus: (status: { isRunning: boolean; error: string | null }) => void;
}

/**
 * Ephemeral UI-only state store. Never persists backend entities or business rules.
 * Enforces bidirectional single-active-modal exclusivity across Quick Capture,
 * SwitchTimerModal, and TaskTimeLogsDrawer.
 */
export const useUiStore = create<UiState>((set) => ({
  activeRoute: "today",
  sidebarCollapsed: false,
  quickCaptureOpen: false,
  timeLogsTaskId: null,
  pendingTimerSwitchTarget: null,
  rolloverRunning: false,
  rolloverError: null,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  openQuickCapture: () =>
    set((state) => {
      if (state.pendingTimerSwitchTarget !== null || state.timeLogsTaskId !== null) {
        return state;
      }
      return { quickCaptureOpen: true };
    }),
  closeQuickCapture: () => set({ quickCaptureOpen: false }),
  openTaskTimeLogs: (taskId) =>
    set((state) => {
      if (state.quickCaptureOpen || state.pendingTimerSwitchTarget !== null) {
        return state;
      }
      return { timeLogsTaskId: taskId };
    }),
  closeTaskTimeLogs: () => set({ timeLogsTaskId: null }),
  openTimerSwitchModal: (target) =>
    set((state) => {
      if (state.quickCaptureOpen || state.timeLogsTaskId !== null) {
        return state;
      }
      return { pendingTimerSwitchTarget: target };
    }),
  closeTimerSwitchModal: () => set({ pendingTimerSwitchTarget: null }),
  setRolloverStatus: ({ isRunning, error }) =>
    set({ rolloverRunning: isRunning, rolloverError: error }),
}));

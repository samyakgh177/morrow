import { create } from "zustand";
import type { NavRouteId } from "../app/navigation/nav-items";

interface UiState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  quickCaptureOpen: boolean;
  rolloverRunning: boolean;
  rolloverError: string | null;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
  openQuickCapture: () => void;
  closeQuickCapture: () => void;
  setRolloverStatus: (status: { isRunning: boolean; error: string | null }) => void;
}

/**
 * Ephemeral UI-only state store. Never persists backend entities or business rules.
 */
export const useUiStore = create<UiState>((set) => ({
  activeRoute: "today",
  sidebarCollapsed: false,
  quickCaptureOpen: false,
  rolloverRunning: false,
  rolloverError: null,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  openQuickCapture: () => set({ quickCaptureOpen: true }),
  closeQuickCapture: () => set({ quickCaptureOpen: false }),
  setRolloverStatus: ({ isRunning, error }) =>
    set({ rolloverRunning: isRunning, rolloverError: error }),
}));

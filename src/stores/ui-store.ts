import { create } from "zustand";
import type { NavRouteId } from "../app/navigation/nav-items";

interface UiState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  rolloverRunning: boolean;
  rolloverError: string | null;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
  setRolloverStatus: (status: { isRunning: boolean; error: string | null }) => void;
}

/**
 * Ephemeral UI-only state store. Never persists backend entities or business rules.
 */
export const useUiStore = create<UiState>((set) => ({
  activeRoute: "today",
  sidebarCollapsed: false,
  rolloverRunning: false,
  rolloverError: null,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  setRolloverStatus: ({ isRunning, error }) =>
    set({ rolloverRunning: isRunning, rolloverError: error }),
}));

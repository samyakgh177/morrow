import { create } from "zustand";
import type { NavRouteId } from "../app/navigation/nav-items";

interface UiState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
}

/**
 * Ephemeral UI-only state store. Never persists backend entities or business rules.
 */
export const useUiStore = create<UiState>((set) => ({
  activeRoute: "today",
  sidebarCollapsed: false,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
}));

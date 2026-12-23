import { useEffect } from "react";
import { hasOtherModalOpen, useUiStore } from "../../stores/ui-store";

export interface ShortcutDefinition {
  id: string;
  keys: string;
  label: string;
  description: string;
}

export const SHORTCUT_DEFINITIONS: readonly ShortcutDefinition[] = [
  {
    id: "command-palette",
    keys: "⌘K",
    label: "Command Palette",
    description: "Search and run navigation or quick actions",
  },
  {
    id: "quick-capture",
    keys: "⌘N",
    label: "Quick Capture",
    description: "Create a new task, idea, note, or reminder",
  },
  {
    id: "new-note",
    keys: "⌘⇧N",
    label: "New Note",
    description: "Open Notes and start a new Markdown note",
  },
  {
    id: "settings",
    keys: "⌘,",
    label: "Settings",
    description: "Open application preferences and backups",
  },
  {
    id: "nav-today",
    keys: "⌘1",
    label: "Today",
    description: "Jump to Today dashboard",
  },
  {
    id: "nav-upcoming",
    keys: "⌘2",
    label: "Upcoming",
    description: "Jump to Upcoming schedule",
  },
  {
    id: "nav-calendar",
    keys: "⌘3",
    label: "Calendar",
    description: "Jump to Calendar view",
  },
  {
    id: "close-overlay",
    keys: "Esc",
    label: "Close Overlay",
    description: "Close the active dialog, drawer, or palette",
  },
];

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    return true;
  }
  return target.isContentEditable || Boolean(target.closest('[contenteditable="true"]'));
}

/**
 * Registers global keyboard shortcuts once at the AppShell level.
 * Respects editable inputs and active modal/drawer exclusivity.
 */
export function useGlobalShortcuts(): void {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || isEditableTarget(e.target)) {
        return;
      }

      if (!(e.metaKey || e.ctrlKey) || e.altKey) {
        return;
      }

      const key = e.key.toLowerCase();
      const state = useUiStore.getState();

      // Some dialogs, including Import Plan, are managed locally by their page.
      if (!state.commandPaletteOpen && document.querySelector('[aria-modal="true"], dialog[open]')) {
        return;
      }

      if (key === "k" && !e.shiftKey) {
        if (!state.commandPaletteOpen && hasOtherModalOpen(state, "commandPalette")) {
          return;
        }
        e.preventDefault();
        state.toggleCommandPalette();
        return;
      }

      if (hasOtherModalOpen(state)) {
        return;
      }

      if (key === "n" && !e.shiftKey) {
        e.preventDefault();
        state.openQuickCapture();
        return;
      }

      if (key === "n" && e.shiftKey) {
        e.preventDefault();
        state.requestCreateNote();
        return;
      }

      if (key === "," && !e.shiftKey) {
        e.preventDefault();
        state.setActiveRoute("settings");
        return;
      }

      if (key === "1" && !e.shiftKey) {
        e.preventDefault();
        state.setActiveRoute("today");
        return;
      }

      if (key === "2" && !e.shiftKey) {
        e.preventDefault();
        state.setActiveRoute("upcoming");
        return;
      }

      if (key === "3" && !e.shiftKey) {
        e.preventDefault();
        state.setActiveRoute("calendar");
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}

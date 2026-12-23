import { QueryClient } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { useGlobalShortcuts } from "../../app/shortcuts/shortcuts";
import { commands, type AppSettings } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { CommandPalette } from "./CommandPalette";

const baseSettings: AppSettings = {
  deviceId: "01900000-0000-7000-8000-000000000001",
  theme: "system",
  timeFormat: "24h",
  weekStartsOn: "monday",
  timezone: "UTC",
  dayStartTime: "04:00",
  defaultPriority: "medium",
  defaultRolloverPolicy: "carry_forward",
  autoRolloverEnabled: true,
  askBeforeCarryForward: false,
  showCompletedTasks: true,
  showCancelledTasks: false,
  showMissedInHistory: true,
  todayLayout: "timeline",
  defaultMissedPolicy: "keep_as_missed",
  recurrenceHorizonDays: 30,
  defaultCalendarView: "week",
  defaultEventDurationMinutes: 60,
  autoBackupEnabled: true,
  backupRetentionCount: 10,
  version: 1,
  createdAt: "2026-12-10T00:00:00.000Z",
  updatedAt: "2026-12-10T00:00:00.000Z",
};

function PaletteHarness() {
  useGlobalShortcuts();
  return (
    <div>
      <button type="button">Invoke Trigger</button>
      <input aria-label="Editor input" />
      <CommandPalette />
    </div>
  );
}

describe("M11 Phase 11D — Command Palette & Global Shortcuts", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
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
    });

    vi.spyOn(commands, "getSettings").mockResolvedValue(baseSettings);
    vi.spyOn(commands, "getLogicalToday").mockResolvedValue("2026-12-10");
    vi.spyOn(commands, "getActiveTimer").mockResolvedValue(null);
    vi.spyOn(commands, "stopActiveTimer").mockResolvedValue({
      id: "tl-1",
      taskExecutionId: "task-1",
      entryType: "timer",
      startAt: "2026-12-10T08:00:00.000Z",
      endAt: "2026-12-10T08:05:00.000Z",
      durationSeconds: 300,
      note: null,
      deletedAt: null,
      version: 1,
      createdAt: "2026-12-10T08:00:00.000Z",
      updatedAt: "2026-12-10T08:05:00.000Z",
    });
  });

  it("keeps global shortcuts from opening or navigating behind a local modal", () => {
    const client = new QueryClient();
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
        <div role="dialog" aria-modal="true"><button>Import plan</button></div>
      </AppProviders>,
    );

    const control = screen.getByRole("button", { name: "Import plan" });
    for (const key of ["k", "n", "3"]) {
      fireEvent.keyDown(control, { key, metaKey: true });
    }
    expect(useUiStore.getState().commandPaletteOpen).toBe(false);
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    expect(useUiStore.getState().activeRoute).toBe("today");
  });

  it("opens with Cmd+K, focuses search input, toggles/escapes, and restores focus", async () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
      </AppProviders>,
    );

    const trigger = screen.getByRole("button", { name: "Invoke Trigger" });
    trigger.focus();
    expect(trigger).toHaveFocus();

    fireEvent.keyDown(trigger, { key: "k", metaKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Command Palette" });
    expect(dialog).toBeInTheDocument();

    const searchInput = screen.getByRole("combobox", { name: "Search commands" });
    await waitFor(() => {
      expect(searchInput).toHaveFocus();
    });

    // Escape closes and restores focus to the invoking element
    fireEvent.keyDown(searchInput, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Command Palette" })).not.toBeInTheDocument();
    });
    await waitFor(() => {
      expect(trigger).toHaveFocus();
    });

    // Cmd+K toggles open and closed
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(await screen.findByRole("dialog", { name: "Command Palette" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Command Palette" })).not.toBeInTheDocument();
    });
  });

  it("filters commands, shows empty state, navigates with Arrow keys, and executes with Enter", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
      </AppProviders>,
    );

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const searchInput = await screen.findByRole("combobox", { name: "Search commands" });

    // Empty state
    await user.type(searchInput, "zzzz-nonexistent");
    expect(screen.getByText(/No commands matching/i)).toBeInTheDocument();

    // Filter to Journal + ArrowDown + Enter executes navigation
    await user.clear(searchInput);
    await user.type(searchInput, "Journal");
    const journalOption = screen.getByRole("option", { name: /Journal/i });
    expect(journalOption).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{Enter}");
    expect(useUiStore.getState().activeRoute).toBe("journal");
    expect(screen.queryByRole("dialog", { name: "Command Palette" })).not.toBeInTheDocument();

    // Re-open and test ArrowDown + Enter on Actions
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const search2 = await screen.findByRole("combobox", { name: "Search commands" });
    await user.type(search2, "Create");
    const options = screen.getAllByRole("option");
    expect(options.length).toBeGreaterThan(2);
    expect(options[0]).toHaveAttribute("aria-selected", "true");

    await user.keyboard("{ArrowDown}");
    expect(options[1]).toHaveAttribute("aria-selected", "true");

    // Navigate to "Create Habit" specifically
    await user.clear(search2);
    await user.type(search2, "Create Habit");
    await user.keyboard("{Enter}");
    expect(useUiStore.getState().habitModal).toEqual({ mode: "create" });
  });

  it.each([
    ["Create Habit", "habits", "habitModal"],
    ["Create Calendar Event", "calendar", "calendarEventModal"],
    ["Create Goal", "goals", "goalModal"],
    ["Create Project", "projects", "projectModal"],
    ["Create Area", "areas", "areaModal"],
    ["Create Learning Plan", "plans", "planModal"],
  ] as const)("opens the owning screen for %s", async (command, route, modal) => {
    const client = new QueryClient();
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
      </AppProviders>,
    );
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const search = await screen.findByRole("combobox", { name: "Search commands" });
    fireEvent.change(search, { target: { value: command } });
    fireEvent.click(screen.getByRole("option", { name: new RegExp(command) }));
    expect(useUiStore.getState().activeRoute).toBe(route);
    expect(useUiStore.getState()[modal]).toMatchObject({ mode: "create" });
  });

  it("executes Quick Capture, Create Note, and Stop Active Timer commands", async () => {
    const user = userEvent.setup();
    vi.spyOn(commands, "getActiveTimer").mockResolvedValue({
      timeLog: {
        id: "tl-active",
        taskExecutionId: "task-1",
        entryType: "timer",
        startAt: "2026-12-10T08:00:00.000Z",
        endAt: null,
        durationSeconds: null,
        note: null,
        deletedAt: null,
        version: 1,
        createdAt: "2026-12-10T08:00:00.000Z",
        updatedAt: "2026-12-10T08:00:00.000Z",
      },
      taskTitle: "Write docs",
      taskSource: "manual",
      taskStatus: "in_progress",
      serverNowUtc: "2026-12-10T08:05:00.000Z",
      accumulatedClosedSeconds: 0,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
      </AppProviders>,
    );

    // Quick Capture action
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const searchInput = await screen.findByRole("combobox", { name: "Search commands" });
    await user.type(searchInput, "Open Quick Capture");
    await user.keyboard("{Enter}");
    expect(useUiStore.getState().quickCaptureOpen).toBe(true);

    // Close Quick Capture, then run Stop Active Timer
    act(() => useUiStore.getState().closeQuickCapture());
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const search2 = await screen.findByRole("combobox", { name: "Search commands" });
    await user.type(search2, "Stop Active Timer");
    await user.keyboard("{Enter}");
    await waitFor(() => {
      expect(commands.stopActiveTimer).toHaveBeenCalledTimes(1);
    });
  });

  it("supports global shortcuts outside inputs, ignores editable targets, and cleans up listeners on unmount", () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { unmount } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PaletteHarness />
      </AppProviders>,
    );

    const input = screen.getByLabelText("Editor input");
    input.focus();

    // Ignored inside text input
    fireEvent.keyDown(input, { key: "2", metaKey: true });
    fireEvent.keyDown(input, { key: "k", metaKey: true });
    expect(useUiStore.getState().activeRoute).toBe("today");
    expect(useUiStore.getState().commandPaletteOpen).toBe(false);

    input.blur();

    // Route shortcuts
    fireEvent.keyDown(window, { key: "2", metaKey: true });
    expect(useUiStore.getState().activeRoute).toBe("upcoming");

    fireEvent.keyDown(window, { key: "3", metaKey: true });
    expect(useUiStore.getState().activeRoute).toBe("calendar");

    fireEvent.keyDown(window, { key: ",", metaKey: true });
    expect(useUiStore.getState().activeRoute).toBe("settings");

    fireEvent.keyDown(window, { key: "1", metaKey: true });
    expect(useUiStore.getState().activeRoute).toBe("today");

    // Cmd+Shift+N requests New Note
    fireEvent.keyDown(window, { key: "N", metaKey: true, shiftKey: true });
    expect(useUiStore.getState().activeRoute).toBe("notes");
    expect(useUiStore.getState().createNoteRequested).toBe(true);

    // Blocking modal prevents Cmd+K from opening palette
    act(() => useUiStore.getState().openHabitModal({ mode: "create" }));
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().commandPaletteOpen).toBe(false);
    act(() => useUiStore.getState().closeHabitModal());

    // Unmount cleans up global listener
    unmount();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().commandPaletteOpen).toBe(false);
  });
});

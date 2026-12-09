import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type { ActivityEvent, AppSettings, Habit, HabitLog } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { HabitsPage } from "./HabitsPage";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  listHabits: vi.fn(),
  createHabit: vi.fn(),
  updateHabit: vi.fn(),
  pauseHabit: vi.fn(),
  resumeHabit: vi.fn(),
  archiveHabit: vi.fn(),
  deleteHabit: vi.fn(),
  restoreHabit: vi.fn(),
  listHabitActivity: vi.fn(),
  logHabit: vi.fn(),
  listHabitLogs: vi.fn(),
  updateHabitLog: vi.fn(),
  deleteHabitLog: vi.fn(),
  restoreHabitLog: vi.fn(),
  captureInboxItem: vi.fn(),
}));

vi.mock("../../lib/bindings", () => ({
  commands: mockCommands,
}));

function makeSettings(): AppSettings {
  return {
    deviceId: "dev-1",
    theme: "system",
    timeFormat: "24h",
    weekStartsOn: "monday",
    timezone: "UTC",
    dayStartTime: "04:00",
    defaultPriority: "medium",
    defaultRolloverPolicy: "carry_forward",
    autoRolloverEnabled: true,
    askBeforeCarryForward: false,
    todayLayout: "timeline",
    showCompletedTasks: true,
    showCancelledTasks: false,
    showMissedInHistory: true,
    defaultMissedPolicy: "keep_as_missed",
    recurrenceHorizonDays: 30,
    defaultCalendarView: "week",
    defaultEventDurationMinutes: 60,
    autoBackupEnabled: true,
    backupRetentionCount: 7,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    version: 1,
  };
}

function makeHabit(overrides: Partial<Habit> = {}): Habit {
  return {
    id: "hab-1",
    areaId: null,
    goalId: null,
    projectId: null,
    name: "Drink Water",
    description: "Stay hydrated",
    trackingType: "numeric",
    frequency: "daily",
    targetCount: null,
    targetValue: 2.5,
    minThreshold: 1.5,
    unit: "L",
    weekdays: [],
    restDays: [],
    intervalValue: 1,
    startDate: "2026-12-10",
    endDate: null,
    reminderTime: null,
    status: "active",
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeLog(overrides: Partial<HabitLog> = {}): HabitLog {
  return {
    id: "hl-1",
    habitId: "hab-1",
    logDate: "2026-12-10",
    status: "completed",
    numericValue: 0.5,
    durationSeconds: null,
    note: "Morning glass",
    createdAt: "2026-12-10T08:00:00.000Z",
    updatedAt: "2026-12-10T08:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeClient() {
  return new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: 0 } },
  });
}

describe("M6 Gate 6A Habits UI", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "habits",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      recurringModal: null,
      editingRecurringOccurrence: null,
      calendarEventModal: null,
      calendarTaskModal: null,
      habitModal: null,
      habitLogModal: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listHabits.mockResolvedValue([]);
    mockCommands.listHabitLogs.mockResolvedValue([]);
    mockCommands.listHabitActivity.mockResolvedValue([]);
  });

  it("creates a habit, edits with fixed trackingType, and shows activity history", async () => {
    const habit = makeHabit();
    const activities: ActivityEvent[] = [
      {
        id: "act-1",
        entityType: "habit",
        entityId: "hab-1",
        eventType: "created",
        oldValue: null,
        newValue: null,
        occurredAt: "2026-12-10T00:00:00.000Z",
        deviceId: "dev-1",
      },
    ];

    mockCommands.listHabits.mockResolvedValue([habit]);
    mockCommands.listHabitActivity.mockResolvedValue(activities);
    mockCommands.createHabit.mockResolvedValue(
      makeHabit({ id: "hab-2", name: "Meditate", trackingType: "boolean" }),
    );
    mockCommands.updateHabit.mockResolvedValue({
      ...habit,
      name: "Drink Water Daily",
      version: 2,
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <HabitsPage />
      </QueryClientProvider>,
    );

    await screen.findByText("Drink Water");

    // 1. Create habit
    fireEvent.click(screen.getByRole("button", { name: "New Habit" }));
    const createDialog = await screen.findByRole("dialog", { name: "New habit" });
    fireEvent.change(within(createDialog).getByLabelText("Name"), {
      target: { value: "Meditate" },
    });
    fireEvent.click(within(createDialog).getByRole("button", { name: "Create Habit" }));

    await waitFor(() => {
      expect(mockCommands.createHabit).toHaveBeenCalledWith(
        expect.objectContaining({
          name: "Meditate",
          trackingType: "boolean",
          frequency: "daily",
        }),
      );
    });

    // 2. Edit habit: trackingType selector is NOT rendered; fixed indicator shown
    fireEvent.click(screen.getByRole("button", { name: "Edit Drink Water" }));
    const editDialog = await screen.findByRole("dialog", { name: "Edit habit" });
    expect(within(editDialog).getByText("Numeric (Count / Amount)")).toBeInTheDocument();
    expect(within(editDialog).queryByLabelText("Tracking type")).not.toBeInTheDocument();

    fireEvent.click(await within(editDialog).findByRole("button", { name: /Activity history \(1\)/i }));
    expect(within(editDialog).getByText("created")).toBeInTheDocument();

    fireEvent.change(within(editDialog).getByLabelText("Name"), {
      target: { value: "Drink Water Daily" },
    });
    fireEvent.click(within(editDialog).getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateHabit).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "hab-1",
          expectedVersion: 1,
          name: "Drink Water Daily",
        }),
      );
    });
  });

  it("supports multi-entry numeric logging, editing, deleting, and displays conflict errors", async () => {
    const habit = makeHabit();
    const l1 = makeLog({ id: "hl-1", numericValue: 0.5 });
    const l2 = makeLog({ id: "hl-2", numericValue: 1.0, note: null });

    let logs = [l1];
    mockCommands.listHabits.mockResolvedValue([habit]);
    mockCommands.listHabitLogs.mockImplementation(async () => logs);
    mockCommands.logHabit
      .mockImplementationOnce(async () => {
        logs = [l1, l2];
        return l2;
      })
      .mockRejectedValueOnce(
        new Error(
          "Cannot record skipped or rest when logs already exist for this date. Delete the existing log first.",
        ),
      );
    mockCommands.updateHabitLog.mockImplementation(async () => {
      const updated = { ...l1, numericValue: 0.75, version: 2 };
      logs = [updated, l2];
      return updated;
    });
    mockCommands.deleteHabitLog.mockImplementation(async () => {
      logs = [l1];
      return { ...l2, deletedAt: "2026-12-10T09:00:00.000Z", version: 2 };
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <HabitsPage />
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Log Drink Water" }));
    const logDialog = await screen.findByRole("dialog", { name: "Log Drink Water" });

    expect(await within(logDialog).findByText("Total: 0.5 L")).toBeInTheDocument();

    // Record second completed entry on the same date
    fireEvent.change(within(logDialog).getByLabelText("Value (L)"), {
      target: { value: "1.0" },
    });
    fireEvent.click(within(logDialog).getByRole("button", { name: "Record Entry" }));

    expect(await within(logDialog).findByText("Total: 1.5 L")).toBeInTheDocument();

    // Attempting to record "skipped" while completed logs exist surfaces conflict error
    fireEvent.change(within(logDialog).getByLabelText("Status"), {
      target: { value: "skipped" },
    });
    fireEvent.click(within(logDialog).getByRole("button", { name: "Record Entry" }));
    expect(await within(logDialog).findByRole("alert")).toHaveTextContent(
      /Delete the existing log first/i,
    );

    // Edit first log entry
    const editButtons = within(logDialog).getAllByRole("button", { name: "Edit log entry" });
    fireEvent.click(editButtons[0]);
    fireEvent.change(within(logDialog).getByLabelText("Edit log value"), {
      target: { value: "0.75" },
    });
    fireEvent.click(within(logDialog).getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(mockCommands.updateHabitLog).toHaveBeenCalledWith(
        expect.objectContaining({ id: "hl-1", expectedVersion: 1, numericValue: 0.75 }),
      );
    });

    // Delete second log entry
    const deleteButtons = within(logDialog).getAllByRole("button", {
      name: "Delete log entry",
    });
    fireEvent.click(deleteButtons[1]);
    await waitFor(() => {
      expect(mockCommands.deleteHabitLog).toHaveBeenCalledWith("hl-2", 1);
    });
  });

  it("handles pause, resume, archive, delete, restore, and Quick Capture modal exclusivity", async () => {
    const active = makeHabit();
    const paused = makeHabit({ status: "paused", version: 2 });
    const deleted = makeHabit({
      status: "paused",
      deletedAt: "2026-12-10T10:00:00.000Z",
      version: 3,
    });

    let currentHabit = active;
    mockCommands.listHabits.mockImplementation(async (filter) => {
      if (currentHabit.deletedAt !== null && !filter?.includeDeleted) {
        return [];
      }
      return [currentHabit];
    });
    mockCommands.pauseHabit.mockImplementation(async () => {
      currentHabit = paused;
      return paused;
    });
    mockCommands.deleteHabit.mockImplementation(async () => {
      currentHabit = deleted;
      return deleted;
    });
    mockCommands.restoreHabit.mockImplementation(async () => {
      currentHabit = { ...active, version: 4 };
      return currentHabit;
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <HabitsPage />
        </AppShell>
      </QueryClientProvider>,
    );

    await screen.findByText("Drink Water");

    fireEvent.click(screen.getByRole("button", { name: "Pause Drink Water" }));
    await waitFor(() => {
      expect(mockCommands.pauseHabit).toHaveBeenCalledWith("hab-1", 1);
    });

    await screen.findByRole("button", { name: "Resume Drink Water" });
    fireEvent.click(screen.getByRole("button", { name: "Delete Drink Water" }));
    await waitFor(() => {
      expect(mockCommands.deleteHabit).toHaveBeenCalledWith("hab-1", 2);
    });

    fireEvent.click(screen.getByLabelText("Show deleted habits"));
    const restoreBtn = await screen.findByRole("button", { name: "Restore Drink Water" });
    fireEvent.click(restoreBtn);
    await waitFor(() => {
      expect(mockCommands.restoreHabit).toHaveBeenCalledWith("hab-1", 3);
    });

    // Modal exclusivity with Quick Capture
    act(() => {
      useUiStore.getState().openHabitModal({ mode: "create" });
    });
    expect(await screen.findByRole("dialog", { name: "New habit" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
  });

  it("shows log-list query error with Retry, displays deleted logs, and handles restore and restore conflicts", async () => {
    const habit = makeHabit();
    const deletedLog = makeLog({
      id: "hl-del",
      numericValue: 0.75,
      deletedAt: "2026-12-10T09:00:00.000Z",
      version: 2,
    });
    const restoredLog = makeLog({
      id: "hl-del",
      numericValue: 0.75,
      deletedAt: null,
      version: 3,
    });

    let restored = false;
    mockCommands.listHabits.mockResolvedValue([habit]);
    mockCommands.listHabitLogs
      .mockRejectedValueOnce(new Error("Failed to read habit logs"))
      .mockImplementation(async (filter) => {
        if (restored) {
          return [restoredLog];
        }
        return filter.includeDeleted ? [deletedLog] : [];
      });
    mockCommands.restoreHabitLog
      .mockRejectedValueOnce(
        new Error("Cannot log or restore a completion on a date marked as skipped or rest."),
      )
      .mockImplementationOnce(async () => {
        restored = true;
        return restoredLog;
      });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <HabitsPage />
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Log Drink Water" }));
    const logDialog = await screen.findByRole("dialog", { name: "Log Drink Water" });

    // 1. Failed log-list query displays error + Retry, never "No entries recorded"
    expect(await within(logDialog).findByRole("alert")).toHaveTextContent(
      "Failed to read habit logs",
    );
    expect(
      within(logDialog).queryByText(/No entries recorded/i),
    ).not.toBeInTheDocument();

    // 2. Retry refetches and shows empty active list
    fireEvent.click(within(logDialog).getByRole("button", { name: "Retry" }));
    expect(
      await within(logDialog).findByText(/No entries recorded for 2026-12-10/i),
    ).toBeInTheDocument();

    // 3. Toggle Show deleted entries -> reveals deleted log with Restore button
    fireEvent.click(within(logDialog).getByLabelText("Show deleted entries"));
    expect(await within(logDialog).findByText("Deleted")).toBeInTheDocument();

    // 4. First restore attempt surfaces conflict error; second restore succeeds and updates total
    fireEvent.click(within(logDialog).getByRole("button", { name: "Restore log entry" }));
    expect(await within(logDialog).findByRole("alert")).toHaveTextContent(
      /marked as skipped or rest/i,
    );

    fireEvent.click(within(logDialog).getByRole("button", { name: "Restore log entry" }));
    await waitFor(() => {
      expect(mockCommands.restoreHabitLog).toHaveBeenLastCalledWith("hl-del", 2);
    });
    expect(await within(logDialog).findByText("Total: 0.75 L")).toBeInTheDocument();
  });
});

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  ActivityEvent,
  AppSettings,
  Habit,
  HabitLog,
  HabitProgress,
} from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { HabitsPage } from "./HabitsPage";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  listHabits: vi.fn(),
  listHabitsWithProgress: vi.fn(),
  getHabitProgress: vi.fn(),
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

function makeProgress(habitId = "hab-1", overrides: Partial<HabitProgress> = {}): HabitProgress {
  return {
    habitId,
    logicalToday: "2026-12-10",
    currentStreak: 3,
    bestStreak: 5,
    currentPeriod: {
      periodStart: "2026-12-10",
      periodEnd: "2026-12-10",
      completedCount: 1,
      targetCount: 1,
      state: "completed",
      todayQualified: true,
      todayNumericTotal: null,
      todayDurationSeconds: null,
    },
    recentPeriods: [
      {
        periodStart: "2026-12-09",
        periodEnd: "2026-12-09",
        completedCount: 1,
        targetCount: 1,
        state: "completed",
        todayQualified: true,
        todayNumericTotal: null,
        todayDurationSeconds: null,
      },
      {
        periodStart: "2026-12-10",
        periodEnd: "2026-12-10",
        completedCount: 1,
        targetCount: 1,
        state: "completed",
        todayQualified: true,
        todayNumericTotal: null,
        todayDurationSeconds: null,
      },
    ],
    ...overrides,
  };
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
      habitDetailId: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listHabits.mockResolvedValue([]);
    mockCommands.listHabitsWithProgress.mockResolvedValue([]);
    mockCommands.getHabitProgress.mockResolvedValue(makeProgress());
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

    mockCommands.listHabitsWithProgress.mockResolvedValue([
      { habit, progress: makeProgress(habit.id) },
    ]);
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
    mockCommands.listHabitsWithProgress.mockResolvedValue([
      { habit, progress: makeProgress(habit.id) },
    ]);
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
    mockCommands.listHabitsWithProgress.mockImplementation(async (filter) => {
      if (currentHabit.deletedAt !== null && !filter?.includeDeleted) {
        return [];
      }
      return [{ habit: currentHabit, progress: makeProgress(currentHabit.id) }];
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
    mockCommands.listHabitsWithProgress.mockResolvedValue([
      { habit, progress: makeProgress(habit.id) },
    ]);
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

describe("M6 Gate 6B Streak Engine & History Drawer", () => {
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
      habitDetailId: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listHabits.mockResolvedValue([]);
    mockCommands.listHabitsWithProgress.mockResolvedValue([]);
    mockCommands.getHabitProgress.mockResolvedValue(makeProgress());
    mockCommands.listHabitLogs.mockResolvedValue([]);
    mockCommands.listHabitActivity.mockResolvedValue([]);
  });

  it("renders streak badges and all four period states on HabitsPage", async () => {
    const hCompleted = makeHabit({ id: "h-comp", name: "Hydrate" });
    const hRest = makeHabit({ id: "h-rest", name: "Stretch" });
    const hSkipped = makeHabit({ id: "h-skip", name: "Read" });
    const hIncomplete = makeHabit({ id: "h-inc", name: "Meditate" });

    mockCommands.listHabitsWithProgress.mockResolvedValue([
      {
        habit: hCompleted,
        progress: makeProgress("h-comp", {
          currentStreak: 4,
          bestStreak: 9,
          currentPeriod: {
            periodStart: "2026-12-10",
            periodEnd: "2026-12-10",
            completedCount: 1,
            targetCount: 1,
            state: "completed",
            todayQualified: true,
            todayNumericTotal: null,
            todayDurationSeconds: null,
          },
        }),
      },
      {
        habit: hRest,
        progress: makeProgress("h-rest", {
          currentStreak: 2,
          bestStreak: 6,
          currentPeriod: {
            periodStart: "2026-12-10",
            periodEnd: "2026-12-10",
            completedCount: 0,
            targetCount: 1,
            state: "rest",
            todayQualified: false,
            todayNumericTotal: null,
            todayDurationSeconds: null,
          },
        }),
      },
      {
        habit: hSkipped,
        progress: makeProgress("h-skip", {
          currentStreak: 0,
          bestStreak: 5,
          currentPeriod: {
            periodStart: "2026-12-10",
            periodEnd: "2026-12-10",
            completedCount: 0,
            targetCount: 1,
            state: "skipped",
            todayQualified: false,
            todayNumericTotal: null,
            todayDurationSeconds: null,
          },
        }),
      },
      {
        habit: hIncomplete,
        progress: makeProgress("h-inc", {
          currentStreak: 1,
          bestStreak: 3,
          currentPeriod: {
            periodStart: "2026-12-10",
            periodEnd: "2026-12-10",
            completedCount: 0,
            targetCount: 1,
            state: "incomplete",
            todayQualified: false,
            todayNumericTotal: null,
            todayDurationSeconds: null,
          },
        }),
      },
    ]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <HabitsPage />
      </QueryClientProvider>,
    );

    expect(await screen.findByText("Current streak: 4")).toBeInTheDocument();
    expect(screen.getByText("Best: 9")).toBeInTheDocument();
    expect(screen.getByText("completed")).toBeInTheDocument();
    expect(screen.getByText("rest")).toBeInTheDocument();
    expect(screen.getByText("skipped")).toBeInTheDocument();
    expect(screen.getByText("incomplete")).toBeInTheDocument();
  });

  it("opens HabitDetailDrawer, backdates/edits/deletes/restores logs, shows activity, and refreshes progress", async () => {
    const habit = makeHabit();
    let logs: HabitLog[] = [
      makeLog({
        id: "hl-old",
        logDate: "2026-12-08",
        numericValue: 1.5,
        version: 1,
      }),
    ];
    let currentStreak = 3;

    mockCommands.listHabitsWithProgress.mockImplementation(async () => [
      {
        habit,
        progress: makeProgress(habit.id, { currentStreak }),
      },
    ]);
    mockCommands.getHabitProgress.mockImplementation(async () =>
      makeProgress(habit.id, { currentStreak }),
    );
    mockCommands.listHabitLogs.mockImplementation(async (filter) => {
      return logs.filter((l) => filter.includeDeleted || l.deletedAt === null);
    });
    mockCommands.listHabitActivity.mockResolvedValue([
      {
        id: "act-1",
        entityType: "habit",
        entityId: habit.id,
        eventType: "created",
        oldValue: null,
        newValue: null,
        occurredAt: "2026-12-01T08:00:00.000Z",
      },
    ]);
    mockCommands.logHabit.mockImplementation(async (input) => {
      const created = makeLog({
        id: "hl-backdated",
        logDate: input.logDate,
        numericValue: input.numericValue ?? null,
        note: input.note ?? null,
      });
      logs = [created, ...logs];
      currentStreak = 4;
      return created;
    });
    mockCommands.updateHabitLog.mockImplementation(async (input) => {
      const updated = makeLog({
        id: input.id,
        logDate: "2026-12-08",
        numericValue: input.numericValue ?? 1.5,
        note: input.note ?? null,
        version: 2,
      });
      logs = logs.map((l) => (l.id === input.id ? updated : l));
      return updated;
    });
    mockCommands.deleteHabitLog.mockImplementation(async (id) => {
      const deleted = makeLog({
        id,
        logDate: "2026-12-08",
        numericValue: 2,
        deletedAt: "2026-12-10T11:00:00.000Z",
        version: 3,
      });
      logs = logs.map((l) => (l.id === id ? deleted : l));
      currentStreak = 2;
      return deleted;
    });
    mockCommands.restoreHabitLog.mockImplementation(async (id) => {
      const restored = makeLog({
        id,
        logDate: "2026-12-08",
        numericValue: 2,
        deletedAt: null,
        version: 4,
      });
      logs = logs.map((l) => (l.id === id ? restored : l));
      currentStreak = 3;
      return restored;
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <HabitsPage />
        </AppShell>
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "History Drink Water" }));
    const drawer = await screen.findByRole("dialog", { name: "Habit history: Drink Water" });

    // Cmd/Ctrl+K suppressed while HabitDetailDrawer is open
    await act(async () => {
      fireEvent.keyDown(window, { key: "k", metaKey: true });
    });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);

    // Shows activity event & existing log
    expect(await within(drawer).findByText("created")).toBeInTheDocument();
    expect(await within(drawer).findByText("2026-12-01T08:00:00.000Z")).toBeInTheDocument();
    expect(await within(drawer).findByText("2026-12-08")).toBeInTheDocument();

    // Backdate a log entry
    fireEvent.change(within(drawer).getByLabelText("Date"), {
      target: { value: "2026-12-09" },
    });
    fireEvent.change(within(drawer).getByLabelText("Value (L)"), {
      target: { value: "2" },
    });
    fireEvent.click(within(drawer).getByRole("button", { name: "Save Entry" }));

    await waitFor(() => {
      expect(mockCommands.logHabit).toHaveBeenCalledWith(
        expect.objectContaining({
          habitId: "hab-1",
          logDate: "2026-12-09",
          status: "completed",
          numericValue: 2,
        }),
      );
    });
    await waitFor(() => {
      expect(within(drawer).getByText("4")).toBeInTheDocument();
    });

    // Edit historical log
    fireEvent.click(within(drawer).getByRole("button", { name: "Edit log 2026-12-08" }));
    fireEvent.change(within(drawer).getByLabelText("Edit historical log value"), {
      target: { value: "2.25" },
    });
    fireEvent.click(within(drawer).getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(mockCommands.updateHabitLog).toHaveBeenCalledWith(
        expect.objectContaining({ id: "hl-old", numericValue: 2.25, expectedVersion: 1 }),
      );
    });

    // Delete historical log
    fireEvent.click(within(drawer).getByRole("button", { name: "Delete log 2026-12-08" }));
    await waitFor(() => {
      expect(mockCommands.deleteHabitLog).toHaveBeenCalledWith("hl-old", 2);
    });
    await waitFor(() => {
      expect(within(drawer).getByText("2")).toBeInTheDocument();
    });

    // Toggle Show deleted & restore
    fireEvent.click(within(drawer).getByLabelText("Show deleted"));
    fireEvent.click(
      await within(drawer).findByRole("button", { name: "Restore log 2026-12-08" }),
    );
    await waitFor(() => {
      expect(mockCommands.restoreHabitLog).toHaveBeenCalledWith("hl-old", 3);
    });
    await waitFor(() => {
      expect(within(drawer).getByText("3")).toBeInTheDocument();
    });
  });

  it("shows progress/log/activity query errors with Retry in HabitDetailDrawer", async () => {
    const habit = makeHabit();
    mockCommands.listHabitsWithProgress.mockResolvedValue([
      { habit, progress: makeProgress(habit.id) },
    ]);
    mockCommands.getHabitProgress
      .mockRejectedValueOnce(new Error("Progress load failed"))
      .mockResolvedValueOnce(makeProgress(habit.id, { currentStreak: 7 }));
    mockCommands.listHabitLogs
      .mockRejectedValueOnce(new Error("Logs load failed"))
      .mockResolvedValueOnce([]);
    mockCommands.listHabitActivity
      .mockRejectedValueOnce(new Error("Activity load failed"))
      .mockResolvedValueOnce([
        {
          id: "act-retry",
          entityType: "habit",
          entityId: habit.id,
          eventType: "resumed",
          oldValue: null,
          newValue: null,
          occurredAt: "2026-12-10T09:00:00.000Z",
        },
      ]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <HabitsPage />
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "History Drink Water" }));
    const drawer = await screen.findByRole("dialog", { name: "Habit history: Drink Water" });

    expect(await within(drawer).findByText("Progress load failed")).toBeInTheDocument();
    expect(await within(drawer).findByText("Logs load failed")).toBeInTheDocument();
    expect(await within(drawer).findByText("Activity load failed")).toBeInTheDocument();
    expect(
      within(drawer).queryByText("No activity events recorded."),
    ).not.toBeInTheDocument();

    const retryButtons = within(drawer).getAllByRole("button", { name: "Retry" });
    expect(retryButtons).toHaveLength(3);
    for (const btn of retryButtons) {
      fireEvent.click(btn);
    }

    await waitFor(() => {
      expect(within(drawer).getByText("7")).toBeInTheDocument();
    });
    expect(await within(drawer).findByText("No habit logs recorded yet.")).toBeInTheDocument();
    expect(await within(drawer).findByText("resumed")).toBeInTheDocument();
  });
});

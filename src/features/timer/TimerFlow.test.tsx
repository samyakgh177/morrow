import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  ActiveTimerView_Serialize,
  AppSettings,
  TaskExecution,
  TaskTimeLog_Serialize,
  TaskTimeSummary_Serialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { TaskRow } from "../tasks/TaskRow";
import {
  computeElapsedSeconds,
  configuredLocalInputToUtcIso,
  formatElapsedDuration,
  resolveConfiguredDateAndTimeRange,
  utcIsoToConfiguredLocalInput,
} from "./time-format";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getActiveTimer: vi.fn(),
  startTimer: vi.fn(),
  stopActiveTimer: vi.fn(),
  switchTimer: vi.fn(),
  getTaskTimeSummary: vi.fn(),
  getTask: vi.fn(),
  createManualTimeLog: vi.fn(),
  updateManualTimeLog: vi.fn(),
  deleteManualTimeLog: vi.fn(),
  setTaskStatus: vi.fn(),
  deleteTask: vi.fn(),
  updateTask: vi.fn(),
  rescheduleTask: vi.fn(),
  captureInboxItem: vi.fn(),
}));

vi.mock("../../lib/bindings", () => ({
  commands: mockCommands,
}));

function makeSettings(timezone = "America/New_York"): AppSettings {
  return {
    deviceId: "dev-1",
    theme: "system",
    timeFormat: "24h",
    weekStartsOn: "monday",
    timezone,
    dayStartTime: "04:00",
    defaultPriority: "medium",
    defaultRolloverPolicy: "carry_forward",
    autoRolloverEnabled: true,
    askBeforeCarryForward: false,
    showCompletedTasks: false,
    showCancelledTasks: false,
    showMissedInHistory: true,
    todayLayout: "timeline",
    defaultMissedPolicy: "keep_as_missed",
    recurrenceHorizonDays: 14,
    defaultCalendarView: "week",
    defaultEventDurationMinutes: 60,
    autoBackupEnabled: true,
    backupRetentionCount: 7,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    version: 1,
  };
}

function makeTask(overrides: Partial<TaskExecution> = {}): TaskExecution {
  return {
    id: "task-1",
    source: "manual",
    title: "Focus Task",
    description: null,
    status: "todo",
    priority: "medium",
    scheduledDate: "2026-12-09",
    originalDate: "2026-12-09",
    plannedStart: null,
    plannedEnd: null,
    estimatedMinutes: 30,
    notes: null,
    rolloverPolicy: "carry_forward",
    sortOrder: 0,
    recurringTaskId: null,
    planTaskId: null,
    planDaySessionId: null,
    snapshotPlanName: null,
    snapshotDayNumber: null,
    completedAt: null,
    cancelledAt: null,
    createdAt: "2026-12-09T08:00:00.000Z",
    updatedAt: "2026-12-09T08:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeActiveTimer(
  overrides: Partial<ActiveTimerView_Serialize> = {},
): ActiveTimerView_Serialize {
  return {
    timeLog: {
      id: "log-active",
      taskExecutionId: "task-1",
      entryType: "timer",
      startAt: "2026-12-09T11:59:50.000Z",
      endAt: null,
      durationSeconds: null,
      note: null,
      createdAt: "2026-12-09T11:59:50.000Z",
      updatedAt: "2026-12-09T11:59:50.000Z",
      deletedAt: null,
      version: 1,
    },
    taskTitle: "Focus Task",
    taskSource: "manual",
    taskStatus: "in_progress",
    serverNowUtc: "2026-12-09T12:00:00.000Z",
    accumulatedClosedSeconds: 1800,
    ...overrides,
  };
}

function makeTestClient() {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false, staleTime: 0 },
    },
  });
}

describe("time-format configured timezone, millisecond precision & DST", () => {
  it("handles configured timezone conversion, millisecond round-trip, and DST folds/gaps", () => {
    // 1. Millisecond round-trip in America/New_York (UTC-5 in Dec)
    const utcWithMs = "2026-12-09T10:30:45.347Z";
    const localInput = utcIsoToConfiguredLocalInput(utcWithMs, "America/New_York");
    expect(localInput).toBe("2026-12-09T05:30:45.347");
    const roundTripped = configuredLocalInputToUtcIso(localInput, "America/New_York");
    expect(roundTripped).toEqual({ ok: true, utcIso: utcWithMs });

    // 2. Ambiguous DST fall-back in America/New_York (selects earlier EDT UTC-4 -> 05:30Z)
    const nyFold = configuredLocalInputToUtcIso("2026-11-01T01:30", "America/New_York");
    expect(nyFold).toEqual({ ok: true, utcIso: "2026-11-01T05:30:00.000Z" });

    // 3. Ambiguous 30-min DST fall-back in Australia/Lord_Howe (selects earlier +11 -> 14:30Z)
    const lhFold = configuredLocalInputToUtcIso("2026-04-05T01:30", "Australia/Lord_Howe");
    expect(lhFold).toEqual({ ok: true, utcIso: "2026-04-04T14:30:00.000Z" });

    // 4. Nonexistent DST spring-forward in America/New_York
    const nyGap = configuredLocalInputToUtcIso("2026-03-08T02:30", "America/New_York");
    expect(nyGap.ok).toBe(false);
    if (!nyGap.ok) {
      expect(nyGap.error).toContain("America/New_York");
    }

    // 5. Negative elapsed clamping
    expect(
      formatElapsedDuration(computeElapsedSeconds("2026-12-09T12:05:00.000Z", Date.parse("2026-12-09T12:00:00.000Z"))),
    ).toBe("00:00:00");
  });
});

describe("bidirectional modal exclusivity in ui-store and Cmd/Ctrl+K", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "today",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      rolloverRunning: false,
      rolloverError: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings("America/New_York"));
    mockCommands.getActiveTimer.mockResolvedValue(makeActiveTimer());
    mockCommands.getTaskTimeSummary.mockResolvedValue({
      taskExecutionId: "task-1",
      accumulatedClosedSeconds: 0,
      activeTimer: null,
      logs: [],
    });
    mockCommands.getTask.mockResolvedValue(makeTask());
  });

  it("enforces bidirectional modal exclusivity at the store-action level", () => {
    // openQuickCapture blocked while SwitchTimerModal is open
    useUiStore.getState().openTimerSwitchModal({ taskId: "task-2", title: "Task 2" });
    useUiStore.getState().openQuickCapture();
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);

    // openTaskTimeLogs blocked while pendingTimerSwitchTarget is active
    useUiStore.getState().openTaskTimeLogs("task-1");
    expect(useUiStore.getState().timeLogsTaskId).toBeNull();
    useUiStore.getState().closeTimerSwitchModal();

    // openQuickCapture blocked while TaskTimeLogsDrawer is open
    useUiStore.getState().openTaskTimeLogs("task-1");
    useUiStore.getState().openQuickCapture();
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);

    // openTimerSwitchModal blocked while timeLogsTaskId is active
    useUiStore.getState().openTimerSwitchModal({ taskId: "task-2", title: "Task 2" });
    expect(useUiStore.getState().pendingTimerSwitchTarget).toBeNull();
    useUiStore.getState().closeTaskTimeLogs();

    // openTimerSwitchModal and openTaskTimeLogs blocked while Quick Capture is open
    useUiStore.getState().openQuickCapture();
    expect(useUiStore.getState().quickCaptureOpen).toBe(true);
    useUiStore.getState().openTimerSwitchModal({ taskId: "task-2", title: "Task 2" });
    useUiStore.getState().openTaskTimeLogs("task-1");
    expect(useUiStore.getState().pendingTimerSwitchTarget).toBeNull();
    expect(useUiStore.getState().timeLogsTaskId).toBeNull();
  });

  it("suppresses Cmd/Ctrl+K while SwitchTimerModal or TaskTimeLogsDrawer is open", async () => {
    const client = makeTestClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <div>Workspace</div>
        </AppShell>
      </QueryClientProvider>,
    );

    act(() => {
      useUiStore.getState().openTimerSwitchModal({ taskId: "task-2", title: "Target Task" });
    });
    const switchDialog = await screen.findByRole("dialog", { name: /switch focus timer/i });
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    expect(screen.queryByRole("dialog", { name: /quick capture/i })).not.toBeInTheDocument();
    expect(switchDialog).toBeInTheDocument();

    act(() => {
      useUiStore.getState().closeTimerSwitchModal();
      useUiStore.getState().openTaskTimeLogs("task-1");
    });
    const drawerDialog = await screen.findByRole("dialog", { name: /focus task/i });
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    expect(screen.queryByRole("dialog", { name: /quick capture/i })).not.toBeInTheDocument();
    expect(drawerDialog).toBeInTheDocument();
  });
});

describe("GlobalTimerBar, TaskRow switching, TaskTimeLogsDrawer & lifecycle sync", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "today",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      rolloverRunning: false,
      rolloverError: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings("America/New_York"));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("ticks locally without polling DB, separates session vs total, and stops active timer", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-12-09T12:00:00.000Z"));
    mockCommands.getActiveTimer.mockResolvedValue(makeActiveTimer());
    mockCommands.stopActiveTimer.mockResolvedValue({
      ...makeActiveTimer().timeLog,
      endAt: "2026-12-09T12:00:02.000Z",
      durationSeconds: 12,
      version: 2,
    });

    const client = makeTestClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <div>Workspace</div>
        </AppShell>
      </QueryClientProvider>,
    );

    await vi.waitFor(() => {
      expect(screen.getByText("00:00:10")).toBeInTheDocument();
    });
    expect(screen.getByText(/Task logged 30m/i)).toBeInTheDocument();
    expect(mockCommands.getActiveTimer).toHaveBeenCalledTimes(1);

    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(screen.getByText("00:00:12")).toBeInTheDocument();
    expect(mockCommands.getActiveTimer).toHaveBeenCalledTimes(1);

    mockCommands.getActiveTimer.mockResolvedValue(null);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: /stop active focus timer/i }));
    });
    expect(mockCommands.stopActiveTimer).toHaveBeenCalledWith(null);
  });

  it("supports recurring/plan tasks, switch confirmation with focus restore, and TIME_OVERLAP", async () => {
    const active = makeActiveTimer();
    mockCommands.getActiveTimer.mockResolvedValue(active);
    mockCommands.switchTimer.mockRejectedValueOnce({
      code: "TIME_OVERLAP",
      message: "Switched timer overlaps existing entry.",
    });

    const planTask = makeTask({
      id: "task-plan",
      source: "plan",
      title: "Plan Lesson 1",
      snapshotPlanName: "Rust Plan",
    });

    const client = makeTestClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <TaskRow task={planTask} />
        </AppShell>
      </QueryClientProvider>,
    );

    await screen.findByText("Focus Task");
    const startBtn = await screen.findByRole("button", {
      name: /start focus timer for "Plan Lesson 1"/i,
    });
    startBtn.focus();
    fireEvent.click(startBtn);

    const dialog = await screen.findByRole("dialog", { name: /switch focus timer/i });
    expect(dialog).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Switch Timer" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Switched timer overlaps existing entry.",
    );

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: /switch focus timer/i })).not.toBeInTheDocument();
    });
    await waitFor(() => {
      expect(document.activeElement).toBe(startBtn);
    });
  });

  it("handles TIMER_ALREADY_RUNNING and invalidates timer on task completion", async () => {
    mockCommands.getActiveTimer.mockResolvedValueOnce(null).mockResolvedValueOnce(makeActiveTimer());
    mockCommands.startTimer.mockRejectedValueOnce({
      code: "TIMER_ALREADY_RUNNING",
      message: "Another focus timer is already running.",
    });
    const task = makeTask({ id: "task-1", title: "My Task" });
    mockCommands.setTaskStatus.mockResolvedValue({ ...task, status: "done" });

    const client = makeTestClient();
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");
    render(
      <QueryClientProvider client={client}>
        <TaskRow task={task} />
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: /start focus timer for "My Task"/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Another focus timer is already running.",
    );
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.activeTimer] });

    fireEvent.click(screen.getByRole("button", { name: /complete "My Task"/i }));
    await waitFor(() => {
      expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.timer] });
    });
  });

  it("creates manual logs in configured timezone, preserves unchanged timestamps on note edit, and clears note", async () => {
    const manualLog: TaskTimeLog_Serialize = {
      id: "log-1",
      taskExecutionId: "task-1",
      entryType: "manual",
      startAt: "2026-12-09T10:30:45.347Z",
      endAt: "2026-12-09T11:30:45.347Z",
      durationSeconds: 3600,
      note: "Existing note",
      createdAt: "2026-12-09T11:31:00.000Z",
      updatedAt: "2026-12-09T11:31:00.000Z",
      deletedAt: null,
      version: 1,
    };
    const summary: TaskTimeSummary_Serialize = {
      taskExecutionId: "task-1",
      accumulatedClosedSeconds: 3600,
      activeTimer: null,
      logs: [manualLog],
    };

    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.getTaskTimeSummary.mockResolvedValue(summary);
    mockCommands.getTask.mockResolvedValue(makeTask());
    mockCommands.updateManualTimeLog.mockResolvedValue({ ...manualLog, note: "Updated note", version: 2 });
    mockCommands.deleteManualTimeLog.mockResolvedValue(null);

    const client = makeTestClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <div>Workspace</div>
        </AppShell>
      </QueryClientProvider>,
    );

    act(() => {
      useUiStore.getState().openTaskTimeLogs("task-1");
    });

    await screen.findByText(/Times shown in configured timezone:/i);
    expect(screen.getByText("Logged total")).toBeInTheDocument();
    expect((await screen.findAllByText("1h")).length).toBeGreaterThan(0);

    // Edit only the note -> startAt and endAt must remain omitted (unchanged)
    fireEvent.click(screen.getByRole("button", { name: "Edit time log log-1" }));
    const editNoteInput = screen.getByLabelText("Edit Note") as HTMLInputElement;
    fireEvent.change(editNoteInput, { target: { value: "Updated note" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(mockCommands.updateManualTimeLog).toHaveBeenCalledWith({
        id: "log-1",
        expectedVersion: 1,
        note: "Updated note",
      });
    });

    // Clear note explicitly -> note: null
    fireEvent.click(screen.getByRole("button", { name: "Edit time log log-1" }));
    fireEvent.click(screen.getByRole("button", { name: "Clear note" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(mockCommands.updateManualTimeLog).toHaveBeenLastCalledWith({
        id: "log-1",
        expectedVersion: 1,
        note: null,
      });
    });

    // Delete manual log
    fireEvent.click(screen.getByRole("button", { name: "Delete time log log-1" }));
    await waitFor(() => {
      expect(mockCommands.deleteManualTimeLog).toHaveBeenCalledWith("log-1", 1);
    });
  });

  it("focuses End time, pre-fills +30m, updates duration, and handles midnight crossing", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.setSystemTime(new Date("2026-12-10T12:00:00.000Z"));
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.getTaskTimeSummary.mockResolvedValue({
      taskExecutionId: "task-1",
      accumulatedClosedSeconds: 0,
      activeTimer: null,
      logs: [],
    });
    mockCommands.getTask.mockResolvedValue(makeTask());
    mockCommands.createManualTimeLog.mockResolvedValue({
      id: "log-midnight",
      taskExecutionId: "task-1",
      entryType: "manual",
      startAt: "2026-12-10T04:45:00.000Z",
      endAt: "2026-12-10T05:15:00.000Z",
      durationSeconds: 1800,
      note: "Late night",
      createdAt: "2026-12-10T05:16:00.000Z",
      updatedAt: "2026-12-10T05:16:00.000Z",
      deletedAt: null,
      version: 1,
    });

    // Pure range helper unit check for midnight crossing in America/New_York (UTC-5)
    const midnightResolved = resolveConfiguredDateAndTimeRange({
      date: "2026-12-09",
      startTime: "23:45",
      endTime: "00:15",
      timeZone: "America/New_York",
    });
    expect(midnightResolved).toEqual({
      ok: true,
      startUtcIso: "2026-12-10T04:45:00.000Z",
      endUtcIso: "2026-12-10T05:15:00.000Z",
      endDate: "2026-12-10",
      crossesMidnight: true,
      durationSeconds: 1800,
    });

    const client = makeTestClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <div>Workspace</div>
        </AppShell>
      </QueryClientProvider>,
    );

    act(() => {
      useUiStore.getState().openTaskTimeLogs("task-1");
    });

    const dateInput = (await screen.findByLabelText("Date")) as HTMLInputElement;
    const startInput = screen.getByLabelText("Start time") as HTMLInputElement;
    const endInput = screen.getByLabelText("End time") as HTMLInputElement;

    fireEvent.change(dateInput, { target: { value: "2026-12-09" } });
    fireEvent.change(startInput, { target: { value: "23:45" } });

    // Pre-fills End time to +30m (00:15) and focuses End time input automatically
    expect(endInput.value).toBe("00:15");
    expect(document.activeElement).toBe(endInput);
    expect(screen.getByTestId("create-duration-preview")).toHaveTextContent(
      "Duration: 30m (+1 day)",
    );

    // Adjust End time -> duration recalculates live
    fireEvent.change(endInput, { target: { value: "01:00" } });
    expect(screen.getByTestId("create-duration-preview")).toHaveTextContent(
      "Duration: 1h 15m (+1 day)",
    );

    fireEvent.change(endInput, { target: { value: "00:15" } });
    fireEvent.change(screen.getByLabelText("Note (optional)"), {
      target: { value: "Late night" },
    });

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Log Time" }));
    });

    expect(mockCommands.createManualTimeLog).toHaveBeenCalledWith({
      taskExecutionId: "task-1",
      startAt: "2026-12-10T04:45:00.000Z",
      endAt: "2026-12-10T05:15:00.000Z",
      note: "Late night",
    });
  });
});

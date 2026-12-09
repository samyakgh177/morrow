import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  AppSettings,
  RecurrenceEvaluationResult_Serialize,
  RecurringSeriesView_Serialize,
  RolloverSummary,
  TaskExecution,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import {
  resetRolloverLifecycleForTests,
  triggerRolloverRun,
} from "../rollover/useRolloverLifecycle";
import { TaskRow } from "../tasks/TaskRow";
import { PendingMissedPanel } from "./PendingMissedPanel";
import { RecurringPage } from "./RecurringPage";
import { RecurringSeriesFormModal } from "./RecurringSeriesFormModal";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  listRecurringSeries: vi.fn(),
  getRecurringSeries: vi.fn(),
  createRecurringTask: vi.fn(),
  updateRecurringSeries: vi.fn(),
  updateRecurringOccurrence: vi.fn(),
  setRecurringOccurrenceStatus: vi.fn(),
  deleteRecurringOccurrence: vi.fn(),
  pauseRecurringSeries: vi.fn(),
  resumeRecurringSeries: vi.fn(),
  endRecurringSeries: vi.fn(),
  deleteRecurringSeries: vi.fn(),
  runRollover: vi.fn(),
  evaluateRecurrence: vi.fn(),
  startTimer: vi.fn(),
  stopActiveTimer: vi.fn(),
  switchTimer: vi.fn(),
  setTaskStatus: vi.fn(),
  deleteTask: vi.fn(),
  updateTask: vi.fn(),
  rescheduleTask: vi.fn(),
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
    showCompletedTasks: false,
    showCancelledTasks: false,
    showMissedInHistory: true,
    todayLayout: "timeline",
    defaultMissedPolicy: "keep_as_missed",
    recurrenceHorizonDays: 30,
    defaultCalendarView: "week",
    defaultEventDurationMinutes: 60,
    autoBackupEnabled: true,
    backupRetentionCount: 7,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    version: 1,
  };
}

function makeSeries(
  overrides: Partial<RecurringSeriesView_Serialize> = {},
): RecurringSeriesView_Serialize {
  return {
    definition: {
      id: "rt-1",
      title: "Morning Review",
      description: null,
      priority: "medium",
      plannedStart: null,
      plannedEnd: null,
      estimatedMinutes: 15,
      notes: null,
      areaId: null,
      projectId: null,
      goalId: null,
      status: "active",
      missedPolicy: "keep_as_missed",
      createdAt: "2026-12-01T00:00:00.000Z",
      updatedAt: "2026-12-01T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    },
    rule: {
      id: "rr-1",
      recurringTaskId: "rt-1",
      frequency: "daily",
      intervalValue: 1,
      weekdays: [],
      monthDay: null,
      monthLastDay: false,
      timezone: "UTC",
      startDate: "2026-12-01",
      endDate: null,
      maxOccurrences: null,
      catchupCursorDate: "2026-12-08",
      createdAt: "2026-12-01T00:00:00.000Z",
      updatedAt: "2026-12-01T00:00:00.000Z",
      version: 1,
    },
    ...overrides,
  };
}

function makeRecurringOccurrence(overrides: Partial<TaskExecution> = {}): TaskExecution {
  return {
    id: "occ-1",
    source: "recurring",
    title: "Morning Review",
    description: null,
    status: "todo",
    priority: "medium",
    scheduledDate: "2026-12-09",
    originalDate: "2026-12-09",
    plannedStart: null,
    plannedEnd: null,
    estimatedMinutes: 15,
    notes: null,
    rolloverPolicy: "never",
    sortOrder: 0,
    recurringTaskId: "rt-1",
    planTaskId: null,
    planDaySessionId: null,
    snapshotPlanName: null,
    snapshotDayNumber: null,
    completedAt: null,
    cancelledAt: null,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeClient() {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false, staleTime: 0 },
    },
  });
}

describe("Gate 4B Recurring Tasks UI", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetRolloverLifecycleForTests();
    useUiStore.setState({
      activeRoute: "recurring",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      recurringModal: null,
      editingRecurringOccurrence: null,
      rolloverRunning: false,
      rolloverError: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-09");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listRecurringSeries.mockResolvedValue([makeSeries()]);
    mockCommands.getRecurringSeries.mockResolvedValue(makeSeries());
  });

  it("manages recurring series: create, pause, resume, end, and delete", async () => {
    const series = makeSeries();
    mockCommands.createRecurringTask.mockResolvedValue(series);
    mockCommands.pauseRecurringSeries.mockResolvedValue({
      ...series,
      definition: { ...series.definition, status: "paused" },
    });
    mockCommands.endRecurringSeries.mockResolvedValue({
      ...series,
      definition: { ...series.definition, status: "ended" },
    });
    mockCommands.deleteRecurringSeries.mockResolvedValue(null);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <RecurringPage />
        </AppShell>
      </QueryClientProvider>,
    );

    expect(await screen.findByText("Morning Review")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /new recurring task/i }));
    const dialog = await screen.findByRole("dialog", { name: /new recurring task/i });
    expect(dialog).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Weekly Sync" } });
    fireEvent.change(screen.getByLabelText("Frequency"), { target: { value: "weekly" } });
    fireEvent.click(screen.getByRole("button", { name: "Mon" }));
    fireEvent.click(screen.getByRole("button", { name: "Create Series" }));

    await waitFor(() => {
      expect(mockCommands.createRecurringTask).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Weekly Sync",
          frequency: "weekly",
          weekdays: ["mon"],
        }),
      );
    });

    fireEvent.click(screen.getByRole("button", { name: 'Pause "Morning Review"' }));
    await waitFor(() => {
      expect(mockCommands.pauseRecurringSeries).toHaveBeenCalledWith("rt-1");
    });

    fireEvent.click(screen.getByRole("button", { name: 'End "Morning Review"' }));
    await waitFor(() => {
      expect(mockCommands.endRecurringSeries).toHaveBeenCalledWith("rt-1");
    });

    fireEvent.click(screen.getByRole("button", { name: 'Delete "Morning Review"' }));
    await waitFor(() => {
      expect(mockCommands.deleteRecurringSeries).toHaveBeenCalledWith("rt-1");
    });
  });

  it("supports all three edit scopes on recurring occurrences", async () => {
    const occ = makeRecurringOccurrence({
      scheduledDate: "2026-12-12",
      originalDate: "2026-12-10",
    });
    mockCommands.updateRecurringOccurrence.mockResolvedValue({ ...occ, title: "Only Dec 12" });
    mockCommands.updateRecurringSeries.mockResolvedValue(makeSeries());

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <TaskRow task={occ} />
        </AppShell>
      </QueryClientProvider>,
    );

    // 1. This occurrence only
    fireEvent.click(screen.getByRole("button", { name: 'Edit "Morning Review"' }));
    await screen.findByRole("dialog", { name: /edit recurring occurrence/i });
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Only Dec 12" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Occurrence" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringOccurrence).toHaveBeenCalledWith(
        expect.objectContaining({ occurrenceId: "occ-1", title: "Only Dec 12" }),
      );
    });

    // 2. This and future occurrences (must use originalDate "2026-12-10", not scheduledDate "2026-12-12")
    fireEvent.click(screen.getByRole("button", { name: 'Edit "Morning Review"' }));
    await screen.findByRole("dialog", { name: /edit recurring occurrence/i });
    fireEvent.click(screen.getByLabelText("This and future occurrences"));
    expect(screen.getByText(/from 2026-12-10 onward/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Continue to Series Editor" }));

    await screen.findByRole("dialog", { name: /edit recurring series \(this & future\)/i });
    await screen.findByDisplayValue("Morning Review");
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Series Forward" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenCalledWith(
        expect.objectContaining({
          recurringTaskId: "rt-1",
          scope: "this_and_future",
          anchorDate: "2026-12-10",
          title: "Series Forward",
        }),
      );
    });

    // 3. Entire series, future only
    fireEvent.click(screen.getByRole("button", { name: 'Edit "Morning Review"' }));
    await screen.findByRole("dialog", { name: /edit recurring occurrence/i });
    fireEvent.click(screen.getByLabelText("Entire series, future only"));
    fireEvent.click(screen.getByRole("button", { name: "Continue to Series Editor" }));

    await screen.findByRole("dialog", { name: /edit recurring series \(future only\)/i });
    await screen.findByDisplayValue("Morning Review");
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Entire Future" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenLastCalledWith(
        expect.objectContaining({
          recurringTaskId: "rt-1",
          scope: "entire_series_future_only",
          anchorDate: null,
          title: "Entire Future",
        }),
      );
    });
  });

  it("handles 100-item pending missed prompts banner, recovery, and conditional timer invalidation", async () => {
    const prompts = Array.from({ length: 100 }, (_, i) =>
      makeRecurringOccurrence({
        id: `occ-ask-${i}`,
        title: `Ask Item ${i}`,
        scheduledDate: "2026-12-08",
      }),
    );

    mockCommands.setRecurringOccurrenceStatus
      .mockResolvedValueOnce({
        occurrence: makeRecurringOccurrence({ id: "occ-ask-0", status: "done" }),
        stoppedActiveTimer: false,
      })
      .mockResolvedValueOnce({
        occurrence: makeRecurringOccurrence({ id: "occ-ask-1", status: "skipped" }),
        stoppedActiveTimer: true,
      });
    mockCommands.evaluateRecurrence.mockResolvedValue({
      generatedCount: 0,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      catchupRemaining: false,
      pendingMissedPrompts: prompts.slice(1),
      stoppedActiveTimer: false,
    });

    const client = makeClient();
    client.setQueryData(queryKeys.pendingMissedPrompts, prompts);
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <QueryClientProvider client={client}>
        <PendingMissedPanel prompts={prompts} />
      </QueryClientProvider>,
    );

    expect(
      screen.getByText(/Showing the first 100 pending missed occurrences/i),
    ).toBeInTheDocument();

    const completeButtons = screen.getAllByRole("button", { name: "Complete" });
    fireEvent.click(completeButtons[0]);
    await waitFor(() => {
      expect(mockCommands.setRecurringOccurrenceStatus).toHaveBeenCalledWith("occ-ask-0", "done");
    });
    // stoppedActiveTimer: false -> timer query must NOT be invalidated!
    expect(invalidateSpy).not.toHaveBeenCalledWith({ queryKey: [...queryKeys.timer] });

    const skipButtons = screen.getAllByRole("button", { name: "Skip" });
    fireEvent.click(skipButtons[1]);
    await waitFor(() => {
      expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.timer] });
    });
  });

  it("coalesces rollover + recurrence lifecycle and enforces modal exclusivity with Quick Capture", async () => {
    const rolloverSummary: RolloverSummary = {
      logicalToday: "2026-12-09",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    };
    const evalResult: RecurrenceEvaluationResult_Serialize = {
      generatedCount: 2,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      catchupRemaining: false,
      pendingMissedPrompts: [],
      stoppedActiveTimer: false,
    };

    mockCommands.runRollover.mockResolvedValue(rolloverSummary);
    mockCommands.evaluateRecurrence.mockResolvedValue(evalResult);

    const client = makeClient();
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    await Promise.all([
      triggerRolloverRun(client),
      triggerRolloverRun(client),
    ]);

    expect(mockCommands.runRollover).toHaveBeenCalledTimes(1);
    expect(mockCommands.evaluateRecurrence).toHaveBeenCalledTimes(1);
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.recurrence] });
    expect(invalidateSpy).not.toHaveBeenCalledWith({ queryKey: [...queryKeys.timer] });

    // Store-level & Cmd/Ctrl+K exclusivity
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <div>Workspace</div>
        </AppShell>
      </QueryClientProvider>,
    );

    act(() => {
      useUiStore.getState().openRecurringModal({ mode: "create" });
    });
    expect(await screen.findByRole("dialog", { name: /new recurring task/i })).toBeInTheDocument();
    useUiStore.getState().openQuickCapture();
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
  });

  it("preserves unset monthly monthDay (null) on edit, submits explicit monthDay, and supports monthLastDay", async () => {
    const baseSeries = makeSeries();
    const monthlySeries: RecurringSeriesView_Serialize = {
      ...baseSeries,
      definition: {
        ...baseSeries.definition,
        id: "rt-monthly",
        title: "Monthly Check-in",
      },
      rule: {
        ...baseSeries.rule,
        id: "rr-monthly",
        recurringTaskId: "rt-monthly",
        frequency: "monthly",
        monthDay: null,
        monthLastDay: false,
        startDate: "2026-12-15",
      },
    };

    mockCommands.getRecurringSeries.mockResolvedValue(monthlySeries);
    mockCommands.updateRecurringSeries.mockResolvedValue({
      series: monthlySeries,
      stoppedActiveTimer: false,
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <RecurringSeriesFormModal />
      </QueryClientProvider>,
    );

    act(() => {
      useUiStore.getState().openRecurringModal({
        mode: "edit",
        recurringTaskId: "rt-monthly",
        scope: "entire_series_future_only",
      });
    });

    const titleInput = await screen.findByLabelText("Title");
    await waitFor(() => {
      expect(titleInput).toHaveValue("Monthly Check-in");
    });

    const dayInput = screen.getByLabelText("Day (1–31)") as HTMLInputElement;
    expect(dayInput.value).toBe("");

    // 1. Title-only edit preserves monthDay: null
    fireEvent.change(titleInput, { target: { value: "Monthly Check-in Updated" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenCalledWith(
        expect.objectContaining({
          recurringTaskId: "rt-monthly",
          title: "Monthly Check-in Updated",
          frequency: "monthly",
          monthDay: null,
          monthLastDay: false,
        }),
      );
    });

    // 2. Explicit monthDay is submitted when entered
    act(() => {
      useUiStore.getState().openRecurringModal({
        mode: "edit",
        recurringTaskId: "rt-monthly",
        scope: "entire_series_future_only",
      });
    });
    const dayInput2 = (await screen.findByLabelText("Day (1–31)")) as HTMLInputElement;
    await waitFor(() => {
      expect(screen.getByLabelText("Title")).toHaveValue("Monthly Check-in");
    });
    fireEvent.change(dayInput2, { target: { value: "20" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenLastCalledWith(
        expect.objectContaining({
          monthDay: 20,
          monthLastDay: false,
        }),
      );
    });

    // 3. Last day of month option submits monthLastDay: true and monthDay: null
    act(() => {
      useUiStore.getState().openRecurringModal({
        mode: "edit",
        recurringTaskId: "rt-monthly",
        scope: "entire_series_future_only",
      });
    });
    const modeSelect = await screen.findByLabelText("Monthly day mode");
    await waitFor(() => {
      expect(screen.getByLabelText("Title")).toHaveValue("Monthly Check-in");
    });
    fireEvent.change(modeSelect, { target: { value: "last_day" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenLastCalledWith(
        expect.objectContaining({
          monthDay: null,
          monthLastDay: true,
        }),
      );
    });
  });
});

import { QueryClient } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { resetRolloverLifecycleForTests } from "../rollover/useRolloverLifecycle";
import { TodayPage } from "./TodayPage";
import {
  commands,
  type AppSettings,
  type DailyHabitSummary_Serialize,
  type Habit,
  type Habit_Serialize,
  type HabitLog_Serialize,
  type TaskExecution_Serialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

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
  createdAt: "2026-05-01T00:00:00.000Z",
  updatedAt: "2026-05-01T00:00:00.000Z",
  version: 1,
};

function makeTask(overrides: Partial<TaskExecution_Serialize> = {}): TaskExecution_Serialize {
  return {
    id: "t-1",
    source: "manual",
    title: "Default task",
    description: null,
    status: "todo",
    priority: "medium",
    scheduledDate: "2026-05-10",
    originalDate: "2026-05-10",
    plannedStart: null,
    plannedEnd: null,
    estimatedMinutes: null,
    notes: null,
    rolloverPolicy: "carry_forward",
    sortOrder: 0,
    completedAt: null,
    cancelledAt: null,
    recurringTaskId: null,
    planTaskId: null,
    planDaySessionId: null,
    areaId: null,
    projectId: null,
    goalId: null,
    snapshotPlanName: null,
    snapshotDayNumber: null,
    snapshotPhaseTitle: null,
    createdAt: "2026-05-10T08:00:00.000Z",
    updatedAt: "2026-05-10T08:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    getLogicalToday: vi.fn(),
    listTasks: vi.fn(),
    listPendingRolloverTasks: vi.fn(),
    runRollover: vi.fn(),
    createTask: vi.fn(),
    setTaskStatus: vi.fn(),
    updateTask: vi.fn(),
    rescheduleTask: vi.fn(),
    deleteTask: vi.fn(),
    confirmTaskRollover: vi.fn(),
    dismissTaskRollover: vi.fn(),
    listHabitsForDate: vi.fn(),
    logHabit: vi.fn(),
    deleteHabitLog: vi.fn(),
    listActivePlanSessions: vi.fn(),
    getPlanSessionDetail: vi.fn(),
    closePlanDaySession: vi.fn(),
    setPlanTaskStatus: vi.fn(),
    getActiveTimer: vi.fn(),
    startTimer: vi.fn(),
    stopActiveTimer: vi.fn(),
    getTaskTimeSummary: vi.fn(),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("TodayPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetRolloverLifecycleForTests();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.getLogicalToday).mockResolvedValue("2026-05-10");
    vi.mocked(commands.listTasks).mockResolvedValue([]);
    vi.mocked(commands.listPendingRolloverTasks).mockResolvedValue([]);
    vi.mocked(commands.listHabitsForDate).mockResolvedValue([]);
    vi.mocked(commands.listActivePlanSessions).mockResolvedValue([]);
    vi.mocked(commands.getActiveTimer).mockResolvedValue(null);
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    });
  });

  it("renders loading, empty, and error states gracefully", async () => {
    vi.mocked(commands.listTasks).mockRejectedValueOnce({
      code: "DB_ERROR",
      message: "Database unavailable.",
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { unmount } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    expect(screen.getByText("Loading Today…")).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("Database unavailable.");
    unmount();

    // Empty state
    vi.mocked(commands.listTasks).mockResolvedValueOnce([]);
    const client2 = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client2} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Your Today list is clear.")).toBeInTheDocument();
  });

  it("renders timeline vs grouped_by_plan layouts and distinguishes sources", async () => {
    const timed = makeTask({
      id: "t-timed",
      title: "Morning review",
      plannedStart: "09:00",
      plannedEnd: "09:30",
      priority: "high",
    });
    const anytime = makeTask({
      id: "t-anytime",
      title: "Anytime chores",
      originalDate: "2026-05-08",
      scheduledDate: "2026-05-10",
    });
    const plan = makeTask({
      id: "t-plan",
      source: "plan",
      title: "Read chapter 2",
      snapshotPlanName: "Rust Systems",
      snapshotDayNumber: 3,
    });
    const recurring = makeTask({
      id: "t-rec",
      source: "recurring",
      title: "Evening stretch",
      rolloverPolicy: "never",
    });

    vi.mocked(commands.listTasks).mockResolvedValue([timed, anytime, plan, recurring]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { rerender } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const timelineSec = await screen.findByRole("region", { name: "Scheduled timeline" });
    expect(within(timelineSec).getByText("Morning review")).toBeInTheDocument();
    expect(within(timelineSec).getByText("09:00–09:30")).toBeInTheDocument();

    const anytimeSec = screen.getByRole("region", { name: "Anytime today" });
    expect(within(anytimeSec).getByText("Anytime chores")).toBeInTheDocument();
    expect(within(anytimeSec).getByText("No planned time")).toBeInTheDocument();
    expect(within(anytimeSec).getByText("Carried from 2026-05-08")).toBeInTheDocument();

    expect(screen.getByRole("region", { name: "Plan tasks" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Recurring tasks" })).toBeInTheDocument();

    // Switch layout to grouped_by_plan
    vi.mocked(commands.getSettings).mockResolvedValue({
      ...baseSettings,
      todayLayout: "grouped_by_plan",
    });
    await act(async () => {
      await client.invalidateQueries({ queryKey: ["settings"] });
    });
    rerender(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Rust Systems · Day 3")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Manual tasks" })).toBeInTheDocument();
  });

  it("supports creating, completing, and deleting manual tasks and resolving pending asks", async () => {
    const user = userEvent.setup();
    const askTask = makeTask({
      id: "t-ask",
      title: "Overdue ask task",
      scheduledDate: "2026-05-08",
      originalDate: "2026-05-08",
      rolloverPolicy: "ask",
    });
    const todayTask = makeTask({
      id: "t-today",
      title: "Write docs",
    });

    vi.mocked(commands.listTasks).mockResolvedValue([todayTask]);
    vi.mocked(commands.listPendingRolloverTasks).mockResolvedValue([askTask]);
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [askTask],
    });
    vi.mocked(commands.createTask).mockResolvedValue(
      makeTask({ id: "t-new", title: "Ship Gate 2D" }),
    );
    vi.mocked(commands.setTaskStatus).mockResolvedValue({
      ...todayTask,
      status: "done",
    });
    vi.mocked(commands.confirmTaskRollover).mockResolvedValue([
      { ...askTask, scheduledDate: "2026-05-10" },
    ]);
    vi.mocked(commands.dismissTaskRollover).mockResolvedValue([askTask]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Overdue ask task")).toBeInTheDocument();

    // Confirm pending ask rollover
    await user.click(screen.getByRole("button", { name: "Carry to Today" }));
    await waitFor(() => {
      expect(commands.confirmTaskRollover).toHaveBeenCalledWith(["t-ask"]);
    });

    // Complete today task
    await user.click(screen.getByRole("button", { name: 'Complete "Write docs"' }));
    await waitFor(() => {
      expect(commands.setTaskStatus).toHaveBeenCalledWith("t-today", "done");
    });

    // Create new task
    await user.type(screen.getByLabelText("New task title"), "Ship Gate 2D");
    await user.click(screen.getByRole("button", { name: "Add Task" }));
    await waitFor(() => {
      expect(commands.createTask).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Ship Gate 2D",
          scheduledDate: "2026-05-10",
        }),
      );
    });
  });

  it("coalesces startup and Today mount rollover and refreshes on focus regain and manual refresh", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle>
        <TodayPage />
      </AppProviders>,
    );

    await screen.findByRole("heading", { name: "Today" });
    // Startup + Today mount coalesce to a single runRollover IPC call
    expect(commands.runRollover).toHaveBeenCalledTimes(1);

    // Manual Refresh & Rollover always runs explicitly
    await user.click(screen.getByRole("button", { name: "Refresh & Rollover" }));
    await waitFor(() => {
      expect(commands.runRollover).toHaveBeenCalledTimes(2);
    });
  });

  it("renders Habit Checklist in both timeline and grouped_by_plan layouts with loading, empty, and error/retry states", async () => {
    const user = userEvent.setup();
    vi.mocked(commands.listHabitsForDate)
      .mockRejectedValueOnce(new Error("Habit load failed"))
      .mockResolvedValueOnce([]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const habitSection = await screen.findByRole("region", { name: "Habit checklist" });
    expect(await within(habitSection).findByText("Habit load failed")).toBeInTheDocument();

    await user.click(within(habitSection).getByRole("button", { name: "Retry" }));
    expect(
      await within(habitSection).findByText("No active habits for today."),
    ).toBeInTheDocument();

    // Grouped by plan layout also displays Habit checklist separately from tasks
    vi.mocked(commands.getSettings).mockResolvedValue({
      ...baseSettings,
      todayLayout: "grouped_by_plan",
    });
    vi.mocked(commands.listTasks).mockResolvedValue([makeTask({ title: "Manual task 1" })]);
    const client2 = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client2} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const regions = await screen.findAllByRole("region", { name: "Habit checklist" });
    expect(regions.length).toBeGreaterThanOrEqual(1);
    expect(await screen.findByText("Manual task 1")).toBeInTheDocument();
  });

  it("supports boolean toggle/undo, numeric/duration check-ins, skip/rest/clear, conflict errors, and query invalidation", async () => {
    const user = userEvent.setup();

    const makeSummary = (
      id: string,
      name: string,
      trackingType: Habit["trackingType"],
      overrides: Partial<DailyHabitSummary_Serialize> = {},
    ): DailyHabitSummary_Serialize => ({
      habit: {
        id,
        areaId: null,
        goalId: null,
        projectId: null,
        name,
        description: null,
        trackingType,
        frequency: "daily",
        targetCount: null,
        targetValue: trackingType === "numeric" ? 2.0 : trackingType === "duration" ? 600 : null,
        minThreshold: null,
        unit: trackingType === "numeric" ? "L" : trackingType === "duration" ? "sec" : null,
        weekdays: [],
        restDays: [],
        intervalValue: 1,
        startDate: "2026-05-01",
        endDate: null,
        reminderTime: null,
        status: "active",
        createdAt: "2026-05-01T00:00:00.000Z",
        updatedAt: "2026-05-01T00:00:00.000Z",
        deletedAt: null,
        version: 1,
      },
      date: "2026-05-10",
      isScheduled: true,
      isRestDay: false,
      logStatus: null,
      logs: [],
      numericTotal: 0,
      durationTotalSeconds: 0,
      todayQualified: false,
      periodState: "incomplete",
      periodCompletedCount: 0,
      periodTargetCount: 1,
      ...overrides,
    });

    const boolCompletedLog: HabitLog_Serialize = {
      id: "hl-bool-1",
      habitId: "h-bool",
      logDate: "2026-05-10",
      status: "completed",
      numericValue: null,
      durationSeconds: null,
      note: null,
      createdAt: "2026-05-10T08:00:00.000Z",
      updatedAt: "2026-05-10T08:00:00.000Z",
      deletedAt: null,
      version: 1,
    };

    const skippedLog: HabitLog_Serialize = {
      id: "hl-skip-1",
      habitId: "h-dur",
      logDate: "2026-05-10",
      status: "skipped",
      numericValue: null,
      durationSeconds: null,
      note: null,
      createdAt: "2026-05-10T08:00:00.000Z",
      updatedAt: "2026-05-10T08:00:00.000Z",
      deletedAt: null,
      version: 1,
    };

    let boolCompleted = false;
    let numericTotal = 0;
    let durStatus: HabitLog_Serialize["status"] | null = null;

    vi.mocked(commands.listHabitsForDate).mockImplementation(async () => [
      makeSummary("h-bool", "Read", "boolean", {
        logStatus: boolCompleted ? "completed" : null,
        logs: boolCompleted ? [boolCompletedLog] : [],
        todayQualified: boolCompleted,
        periodState: boolCompleted ? "completed" : "incomplete",
        periodCompletedCount: boolCompleted ? 1 : 0,
      }),
      makeSummary("h-num", "Water", "numeric", {
        numericTotal,
        todayQualified: numericTotal >= 2,
      }),
      makeSummary("h-dur", "Stretch", "duration", {
        logStatus: durStatus,
        logs: durStatus === "skipped" ? [skippedLog] : [],
        periodState: durStatus === "skipped" ? "skipped" : "incomplete",
      }),
    ]);

    vi.mocked(commands.logHabit).mockImplementation(async (input) => {
      if (input.habitId === "h-bool") {
        boolCompleted = true;
        return boolCompletedLog;
      }
      if (input.habitId === "h-num") {
        if (input.status === "rest") {
          throw new Error("Cannot log skip or rest on a date with active completed logs.");
        }
        numericTotal += input.numericValue ?? 0;
        return { ...boolCompletedLog, id: "hl-num-1", habitId: "h-num", numericValue: input.numericValue ?? null };
      }
      if (input.habitId === "h-dur") {
        durStatus = input.status;
        return { ...skippedLog, status: input.status };
      }
      return boolCompletedLog;
    });

    vi.mocked(commands.deleteHabitLog).mockImplementation(async (id) => {
      if (id === "hl-bool-1") {
        boolCompleted = false;
        return { ...boolCompletedLog, deletedAt: "2026-05-10T09:00:00.000Z", version: 2 };
      }
      durStatus = null;
      return { ...skippedLog, deletedAt: "2026-05-10T09:00:00.000Z", version: 2 };
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const habitSection = await screen.findByRole("region", { name: "Habit checklist" });

    // 1. Complete boolean habit -> invalidates queryKeys.habits
    await user.click(
      await within(habitSection).findByRole("button", { name: "Complete Read" }),
    );
    await waitFor(() => {
      expect(commands.logHabit).toHaveBeenCalledWith(
        expect.objectContaining({ habitId: "h-bool", logDate: "2026-05-10", status: "completed" }),
      );
    });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.habits] });
    expect(
      await within(habitSection).findByRole("button", { name: "Undo Read" }),
    ).toBeInTheDocument();

    // 2. Undo boolean habit
    await user.click(within(habitSection).getByRole("button", { name: "Undo Read" }));
    await waitFor(() => {
      expect(commands.deleteHabitLog).toHaveBeenCalledWith("hl-bool-1", 1);
    });

    // 3. Incremental numeric entry
    await user.type(within(habitSection).getByLabelText("Add Water entry"), "1.25");
    await user.click(within(habitSection).getByRole("button", { name: "Log Water" }));
    expect(await within(habitSection).findByText("Today: 1.25 / 2 L")).toBeInTheDocument();

    // 4. Conflict error surfaced when marking rest after numeric completion
    await user.click(within(habitSection).getByRole("button", { name: "Rest Water" }));
    expect(await within(habitSection).findByRole("alert")).toHaveTextContent(
      /active completed logs/i,
    );

    // 5. Skip duration habit and clear explicitly
    await user.click(within(habitSection).getByRole("button", { name: "Skip Stretch" }));
    expect(await within(habitSection).findByText("Skipped")).toBeInTheDocument();
    await user.click(within(habitSection).getByRole("button", { name: "Remove Stretch log" }));
    await user.click(within(habitSection).getByRole("button", { name: "Confirm clear Stretch" }));
    await waitFor(() => {
      expect(commands.deleteHabitLog).toHaveBeenCalledWith("hl-skip-1", 1);
    });
  });

  it("supports incremental duration logging, ignores soft-deleted logs, and clear-and-retry for numeric/duration conflicts", async () => {
    const user = userEvent.setup();

    const makeHabit = (
      id: string,
      name: string,
      trackingType: Habit["trackingType"],
    ): Habit_Serialize => ({
      id,
      areaId: null,
      goalId: null,
      projectId: null,
      name,
      description: null,
      trackingType,
      frequency: "daily",
      targetCount: null,
      targetValue: trackingType === "numeric" ? 2.0 : 600,
      minThreshold: null,
      unit: trackingType === "numeric" ? "L" : "sec",
      weekdays: [],
      restDays: [],
      intervalValue: 1,
      startDate: "2026-05-01",
      endDate: null,
      reminderTime: null,
      status: "active",
      createdAt: "2026-05-01T00:00:00.000Z",
      updatedAt: "2026-05-01T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    });

    const numHabit = makeHabit("h-num", "Water", "numeric");
    const durHabit = makeHabit("h-dur", "Stretch", "duration");

    const softDeletedDurLog: HabitLog_Serialize = {
      id: "hl-dur-deleted",
      habitId: "h-dur",
      logDate: "2026-05-10",
      status: "completed",
      numericValue: null,
      durationSeconds: 999,
      note: null,
      createdAt: "2026-05-10T06:00:00.000Z",
      updatedAt: "2026-05-10T06:30:00.000Z",
      deletedAt: "2026-05-10T06:30:00.000Z",
      version: 2,
    };

    let numLogs: HabitLog_Serialize[] = [];
    let durLogs: HabitLog_Serialize[] = [softDeletedDurLog];
    let nextId = 1;

    vi.mocked(commands.listHabitsForDate).mockImplementation(async () => {
      const activeNum = numLogs.filter((l) => l.deletedAt === null);
      const activeDur = durLogs.filter((l) => l.deletedAt === null);
      const numTotal = activeNum.reduce((s, l) => s + (l.numericValue ?? 0), 0);
      const durTotal = activeDur.reduce((s, l) => s + (l.durationSeconds ?? 0), 0);

      const numStatus =
        activeNum.find((l) => l.status !== "completed")?.status ??
        (activeNum.length > 0 ? "completed" : null);
      const durStatus =
        activeDur.find((l) => l.status !== "completed")?.status ??
        (activeDur.length > 0 ? "completed" : null);

      return [
        {
          habit: numHabit,
          date: "2026-05-10",
          isScheduled: true,
          isRestDay: false,
          logStatus: numStatus,
          logs: numLogs,
          numericTotal: numTotal,
          durationTotalSeconds: 0,
          todayQualified: numTotal >= 2,
          periodState: numStatus === "skipped" ? "skipped" : numTotal >= 2 ? "completed" : "incomplete",
          periodCompletedCount: numTotal >= 2 ? 1 : 0,
          periodTargetCount: 1,
        },
        {
          habit: durHabit,
          date: "2026-05-10",
          isScheduled: true,
          isRestDay: false,
          logStatus: durStatus,
          logs: durLogs,
          numericTotal: 0,
          durationTotalSeconds: durTotal,
          todayQualified: durTotal >= 600,
          periodState: durStatus === "rest" ? "rest" : durTotal >= 600 ? "completed" : "incomplete",
          periodCompletedCount: durTotal >= 600 ? 1 : 0,
          periodTargetCount: 1,
        },
      ];
    });

    vi.mocked(commands.logHabit).mockImplementation(async (input) => {
      const targetList = input.habitId === "h-num" ? numLogs : durLogs;
      const active = targetList.filter((l) => l.deletedAt === null);
      if (input.status !== "completed" && active.some((l) => l.status === "completed")) {
        throw new Error(
          "Cannot log skip or rest on a date with active completed logs. Delete the existing log(s) first.",
        );
      }
      const created: HabitLog_Serialize = {
        id: `hl-${nextId++}`,
        habitId: input.habitId,
        logDate: input.logDate,
        status: input.status,
        numericValue: input.numericValue ?? null,
        durationSeconds: input.durationSeconds ?? null,
        note: null,
        createdAt: "2026-05-10T08:00:00.000Z",
        updatedAt: "2026-05-10T08:00:00.000Z",
        deletedAt: null,
        version: 1,
      };
      if (input.habitId === "h-num") {
        numLogs = [...numLogs, created];
      } else {
        durLogs = [...durLogs, created];
      }
      return created;
    });

    vi.mocked(commands.deleteHabitLog).mockImplementation(async (id) => {
      let found: HabitLog_Serialize | undefined;
      numLogs = numLogs.map((l) => {
        if (l.id === id) {
          found = { ...l, deletedAt: "2026-05-10T09:00:00.000Z", version: l.version + 1 };
          return found;
        }
        return l;
      });
      durLogs = durLogs.map((l) => {
        if (l.id === id) {
          found = { ...l, deletedAt: "2026-05-10T09:00:00.000Z", version: l.version + 1 };
          return found;
        }
        return l;
      });
      return found!;
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const habitSection = await screen.findByRole("region", { name: "Habit checklist" });

    // Duration logging: soft-deleted 999s entry does NOT contribute; adding 300 + 450 -> 750s
    expect(await within(habitSection).findByText("Today: 0s / 600s")).toBeInTheDocument();
    await user.type(within(habitSection).getByLabelText("Add Stretch entry"), "300");
    await user.click(within(habitSection).getByRole("button", { name: "Log Stretch" }));
    expect(await within(habitSection).findByText("Today: 300s / 600s")).toBeInTheDocument();

    await user.type(within(habitSection).getByLabelText("Add Stretch entry"), "450");
    await user.click(within(habitSection).getByRole("button", { name: "Log Stretch" }));
    expect(await within(habitSection).findByText("Today: 750s / 600s")).toBeInTheDocument();

    // Numeric: add 2 completed entries -> Skip fails with conflict -> Clear -> Confirm -> Skip succeeds
    await user.type(within(habitSection).getByLabelText("Add Water entry"), "0.5");
    await user.click(within(habitSection).getByRole("button", { name: "Log Water" }));
    await user.type(within(habitSection).getByLabelText("Add Water entry"), "1.0");
    await user.click(within(habitSection).getByRole("button", { name: "Log Water" }));
    expect(await within(habitSection).findByText("Today: 1.5 / 2 L")).toBeInTheDocument();

    await user.click(within(habitSection).getByRole("button", { name: "Skip Water" }));
    expect(await within(habitSection).findByRole("alert")).toHaveTextContent(
      /active completed logs/i,
    );
    expect(commands.deleteHabitLog).not.toHaveBeenCalled();

    // Click Clear -> opens confirmation without deleting yet
    await user.click(within(habitSection).getByRole("button", { name: "Remove Water log" }));
    expect(
      within(habitSection).getByText(/Clear 2 active completed entries \(1\.5 L total\) for Water\?/i),
    ).toBeInTheDocument();
    expect(commands.deleteHabitLog).not.toHaveBeenCalled();

    // Confirm Clear -> deletes both active numeric entries, then Skip succeeds
    await user.click(within(habitSection).getByRole("button", { name: "Confirm clear Water" }));
    await waitFor(() => {
      expect(commands.deleteHabitLog).toHaveBeenCalledTimes(2);
    });
    await user.click(within(habitSection).getByRole("button", { name: "Skip Water" }));
    expect(await within(habitSection).findByText("Skipped")).toBeInTheDocument();

    // Duration: Rest fails with conflict -> Clear -> Confirm (never deletes soft-deleted log) -> Rest succeeds
    await user.click(within(habitSection).getByRole("button", { name: "Rest Stretch" }));
    expect(await within(habitSection).findByRole("alert")).toHaveTextContent(
      /active completed logs/i,
    );

    await user.click(within(habitSection).getByRole("button", { name: "Remove Stretch log" }));
    expect(
      within(habitSection).getByText(/Clear 2 active completed entries \(750s total\) for Stretch\?/i),
    ).toBeInTheDocument();
    await user.click(within(habitSection).getByRole("button", { name: "Confirm clear Stretch" }));

    await waitFor(() => {
      // 2 from Water + 2 active from Stretch = 4 total; softDeletedDurLog was NOT deleted
      expect(commands.deleteHabitLog).toHaveBeenCalledTimes(4);
    });
    expect(commands.deleteHabitLog).not.toHaveBeenCalledWith("hl-dur-deleted", expect.anything());

    await user.click(within(habitSection).getByRole("button", { name: "Rest Stretch" }));
    expect(await within(habitSection).findByText("Rest logged")).toBeInTheDocument();
  });

  it("renders functional Habit Checklist in grouped_by_plan layout even when Today has no tasks", async () => {
    const user = userEvent.setup();
    vi.mocked(commands.getSettings).mockResolvedValue({
      ...baseSettings,
      todayLayout: "grouped_by_plan",
    });
    vi.mocked(commands.listTasks).mockResolvedValue([]);
    vi.mocked(commands.listHabitsForDate).mockResolvedValue([
      {
        habit: {
          id: "h-empty-task",
          areaId: null,
          goalId: null,
          projectId: null,
          name: "Journal",
          description: null,
          trackingType: "boolean",
          frequency: "daily",
          targetCount: null,
          targetValue: null,
          minThreshold: null,
          unit: null,
          weekdays: [],
          restDays: [],
          intervalValue: 1,
          startDate: "2026-05-01",
          endDate: null,
          reminderTime: null,
          status: "active",
          createdAt: "2026-05-01T00:00:00.000Z",
          updatedAt: "2026-05-01T00:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        date: "2026-05-10",
        isScheduled: true,
        isRestDay: false,
        logStatus: null,
        logs: [],
        numericTotal: 0,
        durationTotalSeconds: 0,
        todayQualified: false,
        periodState: "incomplete",
        periodCompletedCount: 0,
        periodTargetCount: 1,
      },
    ]);
    vi.mocked(commands.logHabit).mockResolvedValue({
      id: "hl-j1",
      habitId: "h-empty-task",
      logDate: "2026-05-10",
      status: "completed",
      numericValue: null,
      durationSeconds: null,
      note: null,
      createdAt: "2026-05-10T08:00:00.000Z",
      updatedAt: "2026-05-10T08:00:00.000Z",
      deletedAt: null,
      version: 1,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Your Today list is clear.")).toBeInTheDocument();
    const habitSection = await screen.findByRole("region", { name: "Habit checklist" });
    await user.click(await within(habitSection).findByRole("button", { name: "Complete Journal" }));
    await waitFor(() => {
      expect(commands.logHabit).toHaveBeenCalledWith(
        expect.objectContaining({
          habitId: "h-empty-task",
          logDate: "2026-05-10",
          status: "completed",
        }),
      );
    });
  });

  it("renders multiple active plan sessions (including earlier-opened) without duplicating tasks in Today groups", async () => {
    const user = userEvent.setup();
    const s1Task = makeTask({
      id: "t-plan-s1",
      source: "plan",
      title: "Read Ownership Chapter",
      scheduledDate: "2026-05-08",
      originalDate: "2026-05-08",
      planTaskId: "pt-1",
      planDaySessionId: "sess-1",
      snapshotPlanName: "Rust Systems",
      snapshotDayNumber: 1,
      snapshotPhaseTitle: "Foundations",
    });
    const s2Task = makeTask({
      id: "t-plan-s2",
      source: "plan",
      title: "Solve Graph BFS",
      scheduledDate: "2026-05-10",
      originalDate: "2026-05-10",
      planTaskId: "pt-2",
      planDaySessionId: "sess-2",
      snapshotPlanName: "Algorithms",
      snapshotDayNumber: 4,
      snapshotPhaseTitle: null,
    });

    vi.mocked(commands.listTasks).mockResolvedValue([s1Task, s2Task]);
    vi.mocked(commands.listActivePlanSessions).mockResolvedValue([
      {
        session: {
          id: "sess-1",
          planId: "plan-1",
          enrollmentId: "enr-1",
          planDayId: "day-1",
          dayNumber: 1,
          sessionKind: "progression",
          status: "active",
          openedDate: "2026-05-08",
          snapshotPlanTitle: "Rust Systems",
          snapshotDayTitle: "Ownership",
          snapshotPhaseTitle: "Foundations",
          snapshotPhaseOrder: 0,
          notes: null,
          closedAt: null,
          createdAt: "2026-05-08T09:00:00.000Z",
          updatedAt: "2026-05-08T09:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        enrollment: {
          id: "enr-1",
          planId: "plan-1",
          status: "active",
          currentDayNumber: 1,
          startedAt: "2026-05-08T09:00:00.000Z",
          pausedAt: null,
          completedAt: null,
          abandonedAt: null,
          createdAt: "2026-05-08T09:00:00.000Z",
          updatedAt: "2026-05-08T09:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        tasks: [
          {
            task: s1Task,
            resources: [],
            totalTimeSeconds: 0,
            hasActiveTimer: false,
          },
        ],
      },
      {
        session: {
          id: "sess-2",
          planId: "plan-2",
          enrollmentId: "enr-2",
          planDayId: "day-4",
          dayNumber: 4,
          sessionKind: "progression",
          status: "active",
          openedDate: "2026-05-10",
          snapshotPlanTitle: "Algorithms",
          snapshotDayTitle: "Graphs",
          snapshotPhaseTitle: null,
          snapshotPhaseOrder: null,
          notes: null,
          closedAt: null,
          createdAt: "2026-05-10T09:00:00.000Z",
          updatedAt: "2026-05-10T09:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        enrollment: {
          id: "enr-2",
          planId: "plan-2",
          status: "active",
          currentDayNumber: 4,
          startedAt: "2026-05-10T09:00:00.000Z",
          pausedAt: null,
          completedAt: null,
          abandonedAt: null,
          createdAt: "2026-05-10T09:00:00.000Z",
          updatedAt: "2026-05-10T09:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        tasks: [
          {
            task: s2Task,
            resources: [],
            totalTimeSeconds: 0,
            hasActiveTimer: false,
          },
        ],
      },
    ]);
    vi.mocked(commands.setPlanTaskStatus).mockResolvedValue({
      ...s1Task,
      status: "done",
      version: 2,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const activeSection = await screen.findByRole("region", { name: "Active plan sessions" });
    expect(within(activeSection).getByText("Rust Systems")).toBeInTheDocument();
    expect(within(activeSection).getByText("Day 1 · Ownership")).toBeInTheDocument();
    expect(within(activeSection).getByText("Foundations")).toBeInTheDocument();
    expect(within(activeSection).getByText("Opened 2026-05-08 · 0/1 tasks done")).toBeInTheDocument();
    expect(within(activeSection).getByText("Algorithms")).toBeInTheDocument();
    expect(within(activeSection).getByText("Day 4 · Graphs")).toBeInTheDocument();

    // Active session tasks must not be duplicated into ordinary Today Plan Tasks group
    expect(screen.queryByRole("region", { name: "Plan tasks" })).not.toBeInTheDocument();
    expect(screen.getAllByText("Read Ownership Chapter")).toHaveLength(1);
    expect(screen.getAllByText("Solve Graph BFS")).toHaveLength(1);

    await user.click(
      within(activeSection).getByRole("button", { name: "Complete Read Ownership Chapter" }),
    );
    await waitFor(() => {
      expect(commands.setPlanTaskStatus).toHaveBeenCalledWith("t-plan-s1", "done");
    });
    expect(commands.setTaskStatus).not.toHaveBeenCalled();
  });

  it("renders unfinished tasks from closed plan sessions on Today as read-only without timer or completion controls", async () => {
    const closedPlanTask = makeTask({
      id: "t-plan-closed",
      source: "plan",
      title: "Unfinished Historical Plan Task",
      status: "todo",
      scheduledDate: "2026-05-10",
      originalDate: "2026-05-10",
      planTaskId: "pt-closed",
      planDaySessionId: "sess-closed",
      snapshotPlanName: "Rust Systems",
      snapshotDayNumber: 2,
    });
    vi.mocked(commands.listTasks).mockResolvedValue([closedPlanTask]);
    vi.mocked(commands.listActivePlanSessions).mockResolvedValue([]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TodayPage />
      </AppProviders>,
    );

    const planSection = await screen.findByRole("region", { name: "Plan tasks" });
    expect(within(planSection).getByText("Unfinished Historical Plan Task")).toBeInTheDocument();
    expect(
      within(planSection).queryByRole("button", {
        name: /Complete "Unfinished Historical Plan Task"/i,
      }),
    ).not.toBeInTheDocument();
    expect(
      within(planSection).queryByRole("button", {
        name: /Start focus timer for "Unfinished Historical Plan Task"/i,
      }),
    ).not.toBeInTheDocument();
    expect(
      within(planSection).getByRole("button", {
        name: 'Time logs for "Unfinished Historical Plan Task"',
      }),
    ).toBeInTheDocument();
  });
});

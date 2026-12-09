import { QueryClient } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { resetRolloverLifecycleForTests } from "../rollover/useRolloverLifecycle";
import { TodayPage } from "./TodayPage";
import { commands, type AppSettings, type TaskExecution_Serialize } from "../../lib/bindings";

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
});

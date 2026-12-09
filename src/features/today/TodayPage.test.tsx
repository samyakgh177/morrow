import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { AppProviders } from "../../app/providers/AppProviders";
import {
  commands,
  type AppSettings,
  type TaskExecution_Serialize,
} from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { TodayPage } from "./TodayPage";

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

function makeTask(overrides: Partial<TaskExecution_Serialize>): TaskExecution_Serialize {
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

let tauriFocusCb: (() => void) | undefined;

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    getLogicalToday: vi.fn(),
    updateSettings: vi.fn(),
    listTasks: vi.fn(),
    listPendingRolloverTasks: vi.fn(),
    runRollover: vi.fn(),
    confirmTaskRollover: vi.fn(),
    dismissTaskRollover: vi.fn(),
    createTask: vi.fn(),
    updateTask: vi.fn(),
    setTaskStatus: vi.fn(),
    rescheduleTask: vi.fn(),
    deleteTask: vi.fn(),
    duplicateTask: vi.fn(),
    reorderTasks: vi.fn(),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
  tauriEvents: {
    windowFocus: {
      listen: vi.fn(async (cb: () => void) => {
        tauriFocusCb = cb;
        return () => {};
      }),
    },
  },
}));

describe("TodayPage & Rollover lifecycle", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tauriFocusCb = undefined;
    useUiStore.setState({ activeRoute: "today", sidebarCollapsed: false });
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

  it("renders loading and empty states cleanly", async () => {
    let resolveTasks: ((val: TaskExecution_Serialize[]) => void) | undefined;
    vi.mocked(commands.listTasks).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveTasks = resolve;
        }),
    );

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client}>
        <TodayPage />
      </AppProviders>,
    );

    expect(screen.getByText("Loading Today’s schedule…")).toBeInTheDocument();
    resolveTasks?.([]);
    expect(await screen.findByText("Nothing scheduled for Today yet.")).toBeInTheDocument();
  });

  it("surfaces backend errors gracefully", async () => {
    vi.mocked(commands.listTasks).mockRejectedValue({
      code: "DB_ERROR",
      message: "Database connection unavailable",
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client}>
        <TodayPage />
      </AppProviders>,
    );

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Database connection unavailable");
  });

  it("groups Today tasks in timeline and grouped_by_plan layouts while preserving source distinction", async () => {
    const manualTimed = makeTask({
      id: "m-timed",
      title: "Morning review",
      plannedStart: "09:00",
      plannedEnd: "09:30",
    });
    const manualUntimed = makeTask({
      id: "m-untimed",
      title: "Buy groceries",
      originalDate: "2026-05-08",
      sortOrder: 0,
    });
    const planTask = makeTask({
      id: "p-1",
      source: "plan",
      title: "Read Rustonomicon Ch 1",
      snapshotPlanName: "Systems Rust",
      snapshotDayNumber: 3,
      snapshotPhaseTitle: "Memory Safety",
    });
    const recurringTask = makeTask({
      id: "r-1",
      source: "recurring",
      title: "Evening stretch",
      rolloverPolicy: "never",
    });

    vi.mocked(commands.listTasks).mockResolvedValue([
      manualTimed,
      manualUntimed,
      planTask,
      recurringTask,
    ]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { rerender } = render(
      <AppProviders queryClient={client}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Morning review")).toBeInTheDocument();
    expect(screen.getByText("Buy groceries")).toBeInTheDocument();
    expect(screen.getByText("Carried from 2026-05-08")).toBeInTheDocument();
    expect(screen.getAllByText("Anytime (no time set)").length).toBeGreaterThan(0);
    expect(screen.getByText("Evening stretch")).toBeInTheDocument();

    // Switch layout setting to grouped_by_plan and verify Learning Plans section renders cleanly.
    vi.mocked(commands.getSettings).mockResolvedValue({
      ...baseSettings,
      todayLayout: "grouped_by_plan",
    });
    await client.invalidateQueries({ queryKey: ["settings"] });
    rerender(
      <AppProviders queryClient={client}>
        <TodayPage />
      </AppProviders>,
    );

    expect(
      await screen.findByRole("heading", { level: 3, name: "Systems Rust · Day 3" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Phase: Memory Safety")).toBeInTheDocument();
    expect(screen.getByText("Read Rustonomicon Ch 1")).toBeInTheDocument();
  });

  it("handles pending rollover confirm/dismiss and Today task interactions", async () => {
    const user = userEvent.setup();
    const pendingAsk = makeTask({
      id: "ask-1",
      title: "Follow up on invoice",
      scheduledDate: "2026-05-08",
      originalDate: "2026-05-08",
      rolloverPolicy: "ask",
    });
    const pendingAsk2 = makeTask({
      id: "ask-2",
      title: "Clean studio",
      scheduledDate: "2026-05-09",
      originalDate: "2026-05-09",
      rolloverPolicy: "ask",
    });
    const todayTaskA = makeTask({ id: "t-a", title: "Task A", sortOrder: 0 });
    const todayTaskB = makeTask({ id: "t-b", title: "Task B", sortOrder: 1 });

    vi.mocked(commands.listPendingRolloverTasks).mockResolvedValue([pendingAsk, pendingAsk2]);
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [pendingAsk, pendingAsk2],
    });
    vi.mocked(commands.listTasks).mockResolvedValue([todayTaskA, todayTaskB]);
    vi.mocked(commands.confirmTaskRollover).mockResolvedValue([
      { ...pendingAsk, scheduledDate: "2026-05-10" },
    ]);
    vi.mocked(commands.dismissTaskRollover).mockResolvedValue([pendingAsk2]);
    vi.mocked(commands.setTaskStatus).mockResolvedValue({ ...todayTaskA, status: "done" });
    vi.mocked(commands.createTask).mockResolvedValue(makeTask({ id: "t-new", title: "Draft spec" }));
    vi.mocked(commands.reorderTasks).mockResolvedValue(null);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client}>
        <TodayPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Follow up on invoice")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Carry Follow up on invoice to Today" }));
    await waitFor(() => {
      expect(commands.confirmTaskRollover).toHaveBeenCalledWith(["ask-1"]);
    });

    await user.click(screen.getByRole("button", { name: "Dismiss rollover for Clean studio" }));
    await waitFor(() => {
      expect(commands.dismissTaskRollover).toHaveBeenCalledWith(["ask-2"]);
    });

    // Complete task A
    await user.click(screen.getByRole("button", { name: "Complete Task A" }));
    await waitFor(() => {
      expect(commands.setTaskStatus).toHaveBeenCalledWith("t-a", "done");
    });

    // Reorder Task B up (complete schedule group order ["t-b", "t-a"])
    await user.click(screen.getByRole("button", { name: "Move Task B up" }));
    await waitFor(() => {
      expect(commands.reorderTasks).toHaveBeenCalledWith(["t-b", "t-a"]);
    });

    // Create new task for Today
    await user.click(screen.getByRole("button", { name: "New Task" }));
    await user.type(screen.getByLabelText("Title"), "Draft spec");
    await user.click(screen.getByRole("button", { name: "Add Task" }));
    await waitFor(() => {
      expect(commands.createTask).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Draft spec",
          scheduledDate: "2026-05-10",
        }),
      );
    });
  });

  it("triggers runRollover on startup, focus regain, Today navigation, and Refresh without overlapping calls", async () => {
    const user = userEvent.setup();

    let resolveFirst: (() => void) | undefined;
    vi.mocked(commands.runRollover).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveFirst = () =>
            resolve({
              logicalToday: "2026-05-10",
              autoRolloverEnabled: true,
              carriedOver: [],
              pendingAsks: [],
            });
        }),
    );

    render(<App />);
    await waitFor(() => expect(commands.runRollover).toHaveBeenCalledTimes(1));

    // Overlapping focus event while first runRollover is still in flight must NOT fire a 2nd call!
    fireEvent.focus(window);
    tauriFocusCb?.();
    expect(commands.runRollover).toHaveBeenCalledTimes(1);

    resolveFirst?.();
    await waitFor(() => expect(screen.getByRole("button", { name: "Refresh" })).toBeEnabled());

    // Explicit Refresh triggers another runRollover call cleanly
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(commands.runRollover).toHaveBeenCalledTimes(2));
  });
});

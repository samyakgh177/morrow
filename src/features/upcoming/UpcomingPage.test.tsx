import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { queryKeys } from "../../lib/query-keys";
import { resetRolloverLifecycleForTests } from "../rollover/useRolloverLifecycle";
import { UpcomingPage } from "./UpcomingPage";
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
    scheduledDate: "2026-05-12",
    originalDate: "2026-05-12",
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
    createTask: vi.fn(),
    rescheduleTask: vi.fn(),
    setTaskStatus: vi.fn(),
    updateTask: vi.fn(),
    deleteTask: vi.fn(),
    runRollover: vi.fn(),
    evaluateRecurrence: vi.fn(),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("UpcomingPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetRolloverLifecycleForTests();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.getLogicalToday).mockResolvedValue("2026-05-10");
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    });
    vi.mocked(commands.evaluateRecurrence).mockResolvedValue({
      generatedCount: 0,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      catchupRemaining: false,
      pendingMissedPrompts: [],
      stoppedActiveTimer: false,
    });
  });

  it("groups future tasks chronologically and renders unscheduled backlog separately", async () => {
    const user = userEvent.setup();
    const todayTask = makeTask({
      id: "t-today",
      title: "Already today",
      scheduledDate: "2026-05-10",
    });
    const may15 = makeTask({
      id: "t-may15",
      title: "Dentist prep",
      scheduledDate: "2026-05-15",
      sortOrder: 0,
    });
    const may12 = makeTask({
      id: "t-may12",
      title: "Weekly planning",
      scheduledDate: "2026-05-12",
      sortOrder: 0,
    });
    const backlog = makeTask({
      id: "t-unsched",
      title: "Clean garage",
      scheduledDate: null,
      originalDate: null,
    });

    vi.mocked(commands.listTasks).mockResolvedValue([todayTask, may15, may12, backlog]);
    vi.mocked(commands.rescheduleTask).mockResolvedValue({
      ...backlog,
      scheduledDate: "2026-05-10",
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <UpcomingPage />
      </AppProviders>,
    );

    const futureSec = await screen.findByRole("region", { name: "Future scheduled tasks" });
    expect(within(futureSec).queryByText("Already today")).not.toBeInTheDocument();

    const dateHeadings = within(futureSec)
      .getAllByRole("heading", { level: 3 })
      .map((h) => h.textContent);
    expect(dateHeadings).toEqual(["2026-05-12", "2026-05-15"]);

    const unschedSec = screen.getByRole("region", { name: "Unscheduled backlog" });
    expect(within(unschedSec).getByText("Clean garage")).toBeInTheDocument();

    // Explicit Schedule Today action on unscheduled task
    await user.click(within(unschedSec).getByRole("button", { name: "Schedule Today" }));
    await waitFor(() => {
      expect(commands.rescheduleTask).toHaveBeenCalledWith({
        id: "t-unsched",
        scheduledDate: "2026-05-10",
      });
    });
  });

  it("triggers shared coalesced lifecycle on mount and refreshes Upcoming when occurrences are generated", async () => {
    const generatedOcc = makeTask({
      id: "occ-future-1",
      source: "recurring",
      title: "Future Recurring Standup",
      scheduledDate: "2026-05-14",
      originalDate: "2026-05-14",
      rolloverPolicy: "never",
      recurringTaskId: "rt-1",
    });

    vi.mocked(commands.listTasks)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([generatedOcc]);
    vi.mocked(commands.evaluateRecurrence).mockResolvedValue({
      generatedCount: 1,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      catchupRemaining: false,
      pendingMissedPrompts: [],
      stoppedActiveTimer: false,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <UpcomingPage />
      </AppProviders>,
    );

    await waitFor(() => {
      expect(commands.runRollover).toHaveBeenCalledTimes(1);
      expect(commands.evaluateRecurrence).toHaveBeenCalledTimes(1);
    });

    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.recurrence] });
    expect(invalidateSpy).not.toHaveBeenCalledWith({ queryKey: [...queryKeys.timer] });

    expect(await screen.findByText("Future Recurring Standup")).toBeInTheDocument();
  });

  it("does not invalidate tasks when no changes occurred and allows retry after lifecycle failure", async () => {
    const user = userEvent.setup();
    vi.mocked(commands.listTasks).mockResolvedValue([]);
    vi.mocked(commands.evaluateRecurrence)
      .mockRejectedValueOnce(new Error("Recurrence engine temporary error"))
      .mockResolvedValueOnce({
        generatedCount: 0,
        autoMissedCount: 0,
        autoSkippedCount: 0,
        catchupRemaining: false,
        pendingMissedPrompts: [],
        stoppedActiveTimer: false,
      });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <UpcomingPage />
      </AppProviders>,
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Recurrence engine temporary error",
    );

    await user.click(screen.getByRole("button", { name: "Refresh" }));

    await waitFor(() => {
      expect(commands.evaluateRecurrence).toHaveBeenCalledTimes(2);
    });
    await waitFor(() => {
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
    expect(invalidateSpy).not.toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });
  });
});

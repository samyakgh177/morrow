import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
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
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.getLogicalToday).mockResolvedValue("2026-05-10");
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
});

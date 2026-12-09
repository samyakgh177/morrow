import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import {
  commands,
  type AppSettings,
  type TaskExecution_Serialize,
} from "../../lib/bindings";
import { UpcomingPage } from "./UpcomingPage";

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
    id: "u-1",
    source: "manual",
    title: "Upcoming task",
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
    listPendingRolloverTasks: vi.fn(),
    runRollover: vi.fn(),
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
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("UpcomingPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.getLogicalToday).mockResolvedValue("2026-05-10");
    vi.mocked(commands.listPendingRolloverTasks).mockResolvedValue([]);
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    });
  });

  it("renders future date groups chronologically alongside Unscheduled backlog and interactions", async () => {
    const user = userEvent.setup();
    const todayOnly = makeTask({
      id: "today-item",
      title: "Should not show in Upcoming",
      scheduledDate: "2026-05-10",
    });
    const may15 = makeTask({
      id: "f-15",
      title: "Book flights",
      scheduledDate: "2026-05-15",
    });
    const may12 = makeTask({
      id: "f-12",
      title: "Doctor appointment prep",
      scheduledDate: "2026-05-12",
    });
    const backlog1 = makeTask({
      id: "b-1",
      title: "Someday refactor",
      scheduledDate: null,
      originalDate: null,
      sortOrder: 0,
    });
    const backlog2 = makeTask({
      id: "b-2",
      title: "Read design doc",
      scheduledDate: null,
      originalDate: null,
      sortOrder: 1,
    });

    vi.mocked(commands.listTasks).mockResolvedValue([
      todayOnly,
      may15,
      may12,
      backlog1,
      backlog2,
    ]);
    vi.mocked(commands.rescheduleTask).mockResolvedValue({
      ...backlog1,
      scheduledDate: "2026-05-10",
    });
    vi.mocked(commands.reorderTasks).mockResolvedValue(null);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client}>
        <UpcomingPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Doctor appointment prep")).toBeInTheDocument();
    expect(screen.getByText("Book flights")).toBeInTheDocument();
    expect(screen.getByText("Someday refactor")).toBeInTheDocument();
    expect(screen.queryByText("Should not show in Upcoming")).not.toBeInTheDocument();

    // Verify chronological date heading order (2026-05-12 appears before 2026-05-15)
    const headings = screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent);
    expect(headings[0]).toContain("2026-05-12");
    expect(headings[1]).toContain("2026-05-15");

    // Reorder inside Unscheduled backlog submits complete unscheduled group IDs
    await user.click(screen.getByRole("button", { name: "Move Read design doc up" }));
    await waitFor(() => {
      expect(commands.reorderTasks).toHaveBeenCalledWith(["b-2", "b-1"]);
    });

    // Move unscheduled task to Today via rescheduleTask
    const moveButtons = screen.getAllByRole("button", { name: "Move to Today" });
    await user.click(moveButtons[0]);
    await waitFor(() => {
      expect(commands.rescheduleTask).toHaveBeenCalledWith({
        id: "b-1",
        scheduledDate: "2026-05-10",
      });
    });
  });

  it("renders empty and error states properly", async () => {
    vi.mocked(commands.listTasks).mockResolvedValue([]);
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { rerender } = render(
      <AppProviders queryClient={client}>
        <UpcomingPage />
      </AppProviders>,
    );

    expect(
      await screen.findByText("No tasks scheduled for future dates yet."),
    ).toBeInTheDocument();
    expect(screen.getByText("No unscheduled backlog tasks.")).toBeInTheDocument();

    vi.mocked(commands.listTasks).mockRejectedValue({
      code: "DB_ERROR",
      message: "Failed reading upcoming tasks",
    });
    await client.invalidateQueries({ queryKey: ["tasks"] });
    rerender(
      <AppProviders queryClient={client}>
        <UpcomingPage />
      </AppProviders>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent("Failed reading upcoming tasks");
  });
});

import { QueryClient } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import {
  commands,
  type AppSettings,
  type TaskExecution_Serialize,
} from "../../lib/bindings";
import { resetRolloverLifecycleForTests } from "../rollover/useRolloverLifecycle";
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
  createdAt: "2026-12-10T00:00:00.000Z",
  updatedAt: "2026-12-10T00:00:00.000Z",
  version: 1,
};

function make200Tasks(): TaskExecution_Serialize[] {
  return Array.from({ length: 200 }, (_, i) => ({
    id: `perf-task-${i}`,
    source: i % 5 === 0 ? "recurring" : "manual",
    title: `Benchmark Task #${i}`,
    description: null,
    status: i % 3 === 0 ? "done" : "todo",
    priority: i % 4 === 0 ? "high" : "medium",
    scheduledDate: "2026-12-10",
    originalDate: "2026-12-10",
    plannedStart: i % 4 === 0 ? "09:00" : null,
    plannedEnd: i % 4 === 0 ? "09:30" : null,
    estimatedMinutes: 30,
    notes: null,
    rolloverPolicy: "carry_forward",
    sortOrder: i,
    completedAt: i % 3 === 0 ? "2026-12-10T10:00:00.000Z" : null,
    cancelledAt: null,
    recurringTaskId: i % 5 === 0 ? "series-1" : null,
    planTaskId: null,
    planDaySessionId: null,
    areaId: null,
    projectId: null,
    goalId: null,
    snapshotPlanName: null,
    snapshotDayNumber: null,
    snapshotPhaseTitle: null,
    createdAt: "2026-12-10T08:00:00.000Z",
    updatedAt: "2026-12-10T08:00:00.000Z",
    deletedAt: null,
    version: 1,
  }));
}

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    getLogicalToday: vi.fn(),
    listTasks: vi.fn(),
    listPendingRolloverTasks: vi.fn(),
    runRollover: vi.fn(),
    evaluateRecurrence: vi.fn(),
    listActivePlanSessions: vi.fn(),
    listHabitsForDate: vi.fn(),
    getActiveTimer: vi.fn(),
    listAreas: vi.fn(),
    listProjects: vi.fn(),
    listGoals: vi.fn(),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("M10B — Frontend Today 200-task render performance", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetRolloverLifecycleForTests();
    const tasks200 = make200Tasks();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.getLogicalToday).mockResolvedValue("2026-12-10");
    vi.mocked(commands.listTasks).mockResolvedValue(tasks200);
    vi.mocked(commands.listPendingRolloverTasks).mockResolvedValue([]);
    vi.mocked(commands.runRollover).mockResolvedValue({
      logicalToday: "2026-12-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    });
    vi.mocked(commands.evaluateRecurrence).mockResolvedValue({
      generatedCount: 0,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      stoppedActiveTimer: false,
      catchupRemaining: false,
      pendingMissedPrompts: [],
    });
    vi.mocked(commands.listActivePlanSessions).mockResolvedValue([]);
    vi.mocked(commands.listHabitsForDate).mockResolvedValue([]);
    vi.mocked(commands.getActiveTimer).mockResolvedValue(null);
    vi.mocked(commands.listAreas).mockResolvedValue([]);
    vi.mocked(commands.listProjects).mockResolvedValue([]);
    vi.mocked(commands.listGoals).mockResolvedValue([]);
  });

  it("renders TodayPage with 200 task occurrences across 3 runs", async () => {
    const samples: number[] = [];

    for (let i = 0; i < 3; i++) {
      resetRolloverLifecycleForTests();
      const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
      const t0 = performance.now();
      const { unmount } = render(
        <AppProviders queryClient={client} enableRolloverLifecycle={false}>
          <TodayPage />
        </AppProviders>,
      );
      await screen.findByText("Benchmark Task #199");
      samples.push(performance.now() - t0);
      unmount();
    }

    const sorted = [...samples].sort((a, b) => a - b);
    const median = sorted[Math.floor(sorted.length / 2)];
    const worst = sorted[sorted.length - 1];
    console.info(
      `[M10B] TodayPage jsdom 200-task render (3 runs): median=${median.toFixed(1)}ms, worst=${worst.toFixed(1)}ms`,
    );
    expect(screen.queryByText("Benchmark Task #199")).not.toBeInTheDocument();
  }, 15_000);
});

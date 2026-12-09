import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { commands, type HistoryPageResult_Serialize } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { HistoryPage } from "./HistoryPage";

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(async () => ({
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
      createdAt: "2026-12-01T00:00:00.000Z",
      updatedAt: "2026-12-01T00:00:00.000Z",
      version: 1,
    })),
    getLogicalToday: vi.fn(async () => "2026-12-10"),
    listHistoryEntries: vi.fn(),
    runRollover: vi.fn(async () => ({
      logicalToday: "2026-12-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    })),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

const samplePage: HistoryPageResult_Serialize = {
  items: [
    {
      id: "task_event:1",
      domain: "tasks",
      entityType: "task",
      entityId: "t1",
      eventType: "status_changed",
      title: "Ship M9",
      summary: "status_changed: in_progress → done",
      status: "done",
      durationSeconds: null,
      logicalDate: "2026-12-10",
      occurredAt: "2026-12-10T11:00:00.000Z",
      isEntityAvailable: true,
    },
    {
      id: "task_event:2",
      domain: "tasks",
      entityType: "task",
      entityId: "t2",
      eventType: "deleted",
      title: "Old Draft Task",
      summary: "deleted",
      status: "cancelled",
      durationSeconds: null,
      logicalDate: "2026-12-09",
      occurredAt: "2026-12-09T10:00:00.000Z",
      isEntityAvailable: false,
    },
  ],
  totalCount: 30,
  hasMore: true,
};

describe("HistoryPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({ activeRoute: "history" });
    vi.mocked(commands.listHistoryEntries).mockResolvedValue(samplePage);
  });

  it("renders timeline, filters by domain/status, paginates, handles deleted entities, and navigates", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <HistoryPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Ship M9")).toBeInTheDocument();
    expect(screen.getByText("Old Draft Task")).toBeInTheDocument();
    expect(screen.getByText("Deleted / unavailable")).toBeInTheDocument();
    expect(screen.getByText("Showing 1–2 of 30 events")).toBeInTheDocument();

    // Deleted entity has no Open button; available entity navigates to today
    expect(screen.queryByRole("button", { name: "Open Old Draft Task" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open Ship M9" }));
    expect(useUiStore.getState().activeRoute).toBe("today");

    // Pagination Next button
    await user.click(screen.getByRole("button", { name: "Next" }));
    await waitFor(() => {
      expect(commands.listHistoryEntries).toHaveBeenLastCalledWith(
        expect.objectContaining({ offset: 25, limit: 25 }),
      );
    });

    // Domain filter resets offset and passes domain
    await user.selectOptions(screen.getByLabelText("History domain filter"), "habits");
    await waitFor(() => {
      expect(commands.listHistoryEntries).toHaveBeenLastCalledWith(
        expect.objectContaining({ domain: "habits", offset: 0 }),
      );
    });
  });

  it("renders error with retry and empty state", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.listHistoryEntries)
      .mockRejectedValueOnce({ code: "DB_ERROR", message: "Database busy" })
      .mockResolvedValueOnce({ items: [], totalCount: 0, hasMore: false });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <HistoryPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Database busy")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(
      await screen.findByText(/No operational history in this range/i),
    ).toBeInTheDocument();
  });
});

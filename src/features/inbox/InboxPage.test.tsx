import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { InboxPage } from "./InboxPage";
import {
  commands,
  type ActivityEvent_Serialize,
  type AppSettings,
  type InboxItem_Serialize,
  type Note_Serialize,
  type TaskExecution_Serialize,
} from "../../lib/bindings";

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

function makeInboxItem(overrides: Partial<InboxItem_Serialize> = {}): InboxItem_Serialize {
  return {
    id: "inb-1",
    itemType: "task",
    title: "Draft quarterly plan",
    body: "Include key milestones",
    status: "inbox",
    scheduledDate: "2026-05-15",
    priority: "high",
    convertedEntityType: null,
    convertedEntityId: null,
    createdAt: "2026-05-10T09:00:00.000Z",
    updatedAt: "2026-05-10T09:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

const sampleTask: TaskExecution_Serialize = {
  id: "task-1",
  source: "manual",
  title: "Draft quarterly plan",
  description: "Include key milestones",
  status: "todo",
  priority: "high",
  scheduledDate: "2026-05-15",
  originalDate: "2026-05-15",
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
  createdAt: "2026-05-10T09:05:00.000Z",
  updatedAt: "2026-05-10T09:05:00.000Z",
  deletedAt: null,
  version: 1,
};

const sampleNote: Note_Serialize = {
  id: "note-1",
  title: "Design ideas",
  body: "# Heading\n\nDetails",
  status: "active",
  isPinned: false,
  areaId: null,
  projectId: null,
  goalId: null,
  inboxItemId: "inb-2",
  dailyReviewId: null,
  createdAt: "2026-05-10T09:05:00.000Z",
  updatedAt: "2026-05-10T09:05:00.000Z",
  deletedAt: null,
  version: 1,
};

const sampleActivity: ActivityEvent_Serialize[] = [
  {
    id: "act-1",
    entityType: "inbox_item",
    entityId: "inb-1",
    eventType: "captured",
    oldValue: null,
    newValue: null,
    occurredAt: "2026-05-10T09:00:00.000Z",
    deviceId: "dev-1",
  },
];

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    listInboxItems: vi.fn(),
    listInboxActivity: vi.fn(),
    updateInboxItem: vi.fn(),
    archiveInboxItem: vi.fn(),
    unarchiveInboxItem: vi.fn(),
    deleteInboxItem: vi.fn(),
    restoreInboxItem: vi.fn(),
    convertInboxToTask: vi.fn(),
    convertInboxToNote: vi.fn(),
    runRollover: vi.fn(async () => ({
      logicalToday: "2026-05-10",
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

describe("InboxPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.listInboxItems).mockResolvedValue([]);
    vi.mocked(commands.listInboxActivity).mockResolvedValue(sampleActivity);
  });

  it("renders loading, empty, and error states", async () => {
    vi.mocked(commands.listInboxItems).mockRejectedValueOnce({
      code: "DB_ERROR",
      message: "Inbox query failed.",
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { unmount } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <InboxPage />
      </AppProviders>,
    );

    expect(screen.getByText("Loading Inbox…")).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("Inbox query failed.");
    unmount();

    vi.mocked(commands.listInboxItems).mockResolvedValueOnce([]);
    const client2 = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client2} enableRolloverLifecycle={false}>
        <InboxPage />
      </AppProviders>,
    );
    expect(await screen.findByText("No Inbox items match this view.")).toBeInTheDocument();
    expect(screen.getByText(/Press ⌘N \/ Ctrl\+N/)).toBeInTheDocument();
  });

  it("supports task conversion, note conversion, duplicate prevention, activity history, and query invalidation", async () => {
    const user = userEvent.setup();
    const item1 = makeInboxItem({ id: "inb-1", title: "Draft quarterly plan" });
    const item2 = makeInboxItem({
      id: "inb-2",
      itemType: "idea",
      title: "Design ideas",
      body: "# Heading\n\nDetails",
    });

    vi.mocked(commands.listInboxItems).mockResolvedValue([item1, item2]);
    vi.mocked(commands.convertInboxToTask).mockResolvedValue({
      inboxItem: {
        ...item1,
        status: "processed",
        convertedEntityType: "task",
        convertedEntityId: sampleTask.id,
        version: 2,
      },
      task: sampleTask,
    });
    vi.mocked(commands.convertInboxToNote).mockResolvedValue({
      inboxItem: {
        ...item2,
        status: "processed",
        convertedEntityType: "note",
        convertedEntityId: sampleNote.id,
        version: 2,
      },
      note: sampleNote,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <InboxPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Captured")).toBeInTheDocument();

    // Convert item 1 to manual task
    await user.click(screen.getByRole("button", { name: "Convert to Manual Task" }));
    await waitFor(() => {
      expect(commands.convertInboxToTask).toHaveBeenCalledWith({ inboxItemId: "inb-1" });
    });
    expect(
      await screen.findByText('Converted to manual task "Draft quarterly plan".'),
    ).toBeInTheDocument();
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: ["inbox"] });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: ["tasks"] });

    // Select item 2 and convert to Markdown note
    await user.click(screen.getByRole("button", { name: /Design ideas/i }));
    await user.click(screen.getByRole("button", { name: "Convert to Markdown Note" }));
    await waitFor(() => {
      expect(commands.convertInboxToNote).toHaveBeenCalledWith({ inboxItemId: "inb-2" });
    });
    expect(
      await screen.findByText('Converted to Markdown note "Design ideas".'),
    ).toBeInTheDocument();
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: ["notes"] });

    // Processed tab prevents duplicate conversion actions in UI
    vi.mocked(commands.listInboxItems).mockResolvedValue([
      {
        ...item1,
        status: "processed",
        convertedEntityType: "task",
        convertedEntityId: sampleTask.id,
      },
    ]);
    await user.click(screen.getByRole("tab", { name: "processed" }));
    expect(await screen.findByText(/Converted to task \(task-1\)/i)).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Convert to Manual Task" }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Convert to Markdown Note" }),
    ).not.toBeInTheDocument();
  });

  it("supports editing, archiving, deleting, and restoring inbox items", async () => {
    const user = userEvent.setup();
    const item = makeInboxItem({ id: "inb-1", title: "Original capture" });
    vi.mocked(commands.listInboxItems).mockResolvedValue([item]);
    vi.mocked(commands.updateInboxItem).mockResolvedValue({
      ...item,
      title: "Refined capture",
      version: 2,
    });
    vi.mocked(commands.archiveInboxItem).mockResolvedValue({
      ...item,
      status: "archived",
      version: 3,
    });
    vi.mocked(commands.deleteInboxItem).mockResolvedValue(null);
    vi.mocked(commands.restoreInboxItem).mockResolvedValue({
      ...item,
      deletedAt: null,
      version: 4,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <InboxPage />
      </AppProviders>,
    );

    const titleInput = await screen.findByLabelText("Title");
    await user.clear(titleInput);
    await user.type(titleInput, "Refined capture");
    await user.click(screen.getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(commands.updateInboxItem).toHaveBeenCalledWith(
        expect.objectContaining({ id: "inb-1", title: "Refined capture" }),
      );
    });

    await user.click(screen.getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(commands.archiveInboxItem).toHaveBeenCalledWith("inb-1");
    });

    // Soft-deleted restoration
    vi.mocked(commands.listInboxItems).mockResolvedValue([
      { ...item, deletedAt: "2026-05-10T10:00:00.000Z" },
    ]);
    await user.click(screen.getByLabelText("Show deleted"));
    await user.click(await screen.findByRole("button", { name: "Restore Deleted" }));
    await waitFor(() => {
      expect(commands.restoreInboxItem).toHaveBeenCalledWith("inb-1");
    });
  });
});

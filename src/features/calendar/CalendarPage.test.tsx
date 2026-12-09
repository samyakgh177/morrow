import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  ActivityEvent,
  AppSettings,
  CalendarEvent,
  TaskExecution,
} from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { resetRolloverLifecycleForTests } from "../rollover/useRolloverLifecycle";
import { CalendarPage } from "./CalendarPage";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  listTasks: vi.fn(),
  runRollover: vi.fn(),
  evaluateRecurrence: vi.fn(),
  listCalendarEventsInRange: vi.fn(),
  getCalendarEvent: vi.fn(),
  createCalendarEvent: vi.fn(),
  updateCalendarEvent: vi.fn(),
  deleteCalendarEvent: vi.fn(),
  restoreCalendarEvent: vi.fn(),
  listCalendarEventActivity: vi.fn(),
  startTimer: vi.fn(),
  stopActiveTimer: vi.fn(),
  switchTimer: vi.fn(),
  setTaskStatus: vi.fn(),
  deleteTask: vi.fn(),
  updateTask: vi.fn(),
  rescheduleTask: vi.fn(),
  setRecurringOccurrenceStatus: vi.fn(),
  deleteRecurringOccurrence: vi.fn(),
  captureInboxItem: vi.fn(),
}));

vi.mock("../../lib/bindings", () => ({
  commands: mockCommands,
}));

function makeSettings(overrides: Partial<AppSettings> = {}): AppSettings {
  return {
    deviceId: "dev-1",
    theme: "system",
    timeFormat: "24h",
    weekStartsOn: "monday",
    timezone: "America/New_York",
    dayStartTime: "04:00",
    defaultPriority: "medium",
    defaultRolloverPolicy: "carry_forward",
    autoRolloverEnabled: true,
    askBeforeCarryForward: false,
    todayLayout: "timeline",
    showCompletedTasks: true,
    showCancelledTasks: false,
    showMissedInHistory: true,
    defaultMissedPolicy: "keep_as_missed",
    recurrenceHorizonDays: 30,
    defaultCalendarView: "week",
    defaultEventDurationMinutes: 60,
    autoBackupEnabled: true,
    backupRetentionCount: 7,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    version: 1,
    ...overrides,
  };
}

function makeEvent(overrides: Partial<CalendarEvent> = {}): CalendarEvent {
  return {
    id: "evt-1",
    title: "Dentist",
    description: null,
    allDay: false,
    startAt: "2026-12-31T14:00:00.000Z",
    endAt: "2026-12-31T15:00:00.000Z",
    startDate: null,
    endDate: null,
    location: "Downtown",
    color: "#0ea5e9",
    reminderMinutes: 15,
    areaId: null,
    projectId: null,
    goalId: null,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeTask(overrides: Partial<TaskExecution> = {}): TaskExecution {
  return {
    id: "task-1",
    source: "manual",
    title: "Write status report",
    description: null,
    status: "todo",
    priority: "medium",
    scheduledDate: "2026-12-31",
    originalDate: "2026-12-31",
    plannedStart: "10:00",
    plannedEnd: "11:00",
    estimatedMinutes: 60,
    notes: null,
    rolloverPolicy: "carry_forward",
    sortOrder: 0,
    recurringTaskId: null,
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

describe("Gate 5A Calendar Day View & Standalone Events", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetRolloverLifecycleForTests();
    useUiStore.setState({
      activeRoute: "calendar",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      recurringModal: null,
      editingRecurringOccurrence: null,
      calendarEventModal: null,
    });
    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-31");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.runRollover.mockResolvedValue({
      logicalToday: "2026-12-31",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    });
    mockCommands.evaluateRecurrence.mockResolvedValue({
      generatedCount: 0,
      autoMissedCount: 0,
      autoSkippedCount: 0,
      catchupRemaining: false,
      pendingMissedPrompts: [],
      stoppedActiveTimer: false,
    });
    mockCommands.listTasks.mockResolvedValue([]);
    mockCommands.listCalendarEventsInRange.mockResolvedValue([]);
    mockCommands.listCalendarEventActivity.mockResolvedValue([]);
  });

  it("navigates Previous, Next, and Today across year boundary and renders events alongside scheduled tasks", async () => {
    const allDayEvt = makeEvent({
      id: "evt-allday",
      title: "Year-End Break",
      allDay: true,
      startAt: null,
      endAt: null,
      startDate: "2026-12-31",
      endDate: "2027-01-02",
    });
    const timedEvt = makeEvent({
      id: "evt-timed",
      title: "Dentist",
      startAt: "2026-12-31T14:00:00.000Z", // 09:00 America/New_York
      endAt: "2026-12-31T15:00:00.000Z", // 10:00 America/New_York
    });
    const manualTask = makeTask();

    mockCommands.listCalendarEventsInRange.mockResolvedValue([allDayEvt, timedEvt]);
    mockCommands.listTasks.mockResolvedValue([manualTask]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    const eventsSection = await screen.findByRole("region", {
      name: "Standalone calendar events",
    });
    expect(within(eventsSection).getByText("Year-End Break")).toBeInTheDocument();
    expect(within(eventsSection).getByText("Dentist")).toBeInTheDocument();
    expect(within(eventsSection).getByText("09:00 – 10:00")).toBeInTheDocument();

    const tasksSection = screen.getByRole("region", { name: "Scheduled tasks" });
    expect(within(tasksSection).getByText("Write status report")).toBeInTheDocument();

    // Next day crosses 2026-12-31 -> 2027-01-01
    fireEvent.click(screen.getByRole("button", { name: "Next day" }));
    await waitFor(() => {
      expect(mockCommands.listCalendarEventsInRange).toHaveBeenCalledWith({
        rangeStartDate: "2027-01-01",
        rangeEndDate: "2027-01-01",
        includeDeleted: false,
      });
    });

    // Today returns to logicalToday (2026-12-31)
    fireEvent.click(screen.getByRole("button", { name: "Today" }));
    await waitFor(() => {
      expect(screen.getByText(/Thursday, Dec 31, 2026/)).toBeInTheDocument();
    });
  });

  it("creates an all-day event and edits a timed event with fixed allDay and activity history", async () => {
    const timedEvt = makeEvent({
      id: "evt-timed",
      title: "Team Sync",
      startAt: "2026-12-31T14:00:00.000Z",
      endAt: "2026-12-31T15:00:00.000Z",
      version: 2,
    });
    const activities: ActivityEvent[] = [
      {
        id: "act-1",
        entityType: "calendar_event",
        entityId: "evt-timed",
        eventType: "created",
        oldValue: null,
        newValue: null,
        occurredAt: "2026-12-09T10:00:00.000Z",
        deviceId: "dev-1",
      },
    ];

    mockCommands.listCalendarEventsInRange.mockResolvedValue([timedEvt]);
    mockCommands.getCalendarEvent.mockResolvedValue(timedEvt);
    mockCommands.listCalendarEventActivity.mockResolvedValue(activities);
    mockCommands.createCalendarEvent.mockResolvedValue(
      makeEvent({
        id: "evt-new",
        title: "Holiday",
        allDay: true,
        startAt: null,
        endAt: null,
        startDate: "2026-12-31",
        endDate: "2027-01-01",
      }),
    );
    mockCommands.updateCalendarEvent.mockResolvedValue({
      ...timedEvt,
      title: "Team Sync Updated",
      version: 3,
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    await screen.findByText("Team Sync");

    // 1. Create an all-day event
    fireEvent.click(screen.getByRole("button", { name: "New Event" }));
    const createDialog = await screen.findByRole("dialog", { name: "New calendar event" });
    fireEvent.change(within(createDialog).getByLabelText("Title"), {
      target: { value: "Holiday" },
    });
    fireEvent.click(within(createDialog).getByLabelText(/All-day event/i));
    fireEvent.change(within(createDialog).getByLabelText("End date (inclusive)"), {
      target: { value: "2027-01-01" },
    });
    fireEvent.click(within(createDialog).getByRole("button", { name: "Create Event" }));

    await waitFor(() => {
      expect(mockCommands.createCalendarEvent).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Holiday",
          allDay: true,
          startDate: "2026-12-31",
          endDate: "2027-01-01",
          startAt: null,
          endAt: null,
        }),
      );
    });

    // 2. Edit timed event: allDay checkbox is NOT rendered (fixed), Timed Event badge is shown
    fireEvent.click(screen.getByRole("button", { name: "Edit Team Sync" }));
    const editDialog = await screen.findByRole("dialog", { name: "Edit calendar event" });
    expect(await within(editDialog).findByText("Timed Event")).toBeInTheDocument();
    expect(within(editDialog).queryByLabelText(/All-day event/i)).not.toBeInTheDocument();

    fireEvent.click(within(editDialog).getByRole("button", { name: /Activity history \(1\)/i }));
    expect(within(editDialog).getByText("created")).toBeInTheDocument();

    await waitFor(() => {
      expect(within(editDialog).getByLabelText("Title")).toHaveValue("Team Sync");
    });
    fireEvent.change(within(editDialog).getByLabelText("Title"), {
      target: { value: "Team Sync Updated" },
    });
    fireEvent.click(within(editDialog).getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateCalendarEvent).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "evt-timed",
          expectedVersion: 2,
          title: "Team Sync Updated",
          startAt: "2026-12-31T14:00:00.000Z",
          endAt: "2026-12-31T15:00:00.000Z",
        }),
      );
    });
  });

  it("soft-deletes and restores an event and enforces modal exclusivity with Quick Capture", async () => {
    const activeEvt = makeEvent({ id: "evt-del", title: "Coffee Chat", version: 1 });
    const deletedEvt = makeEvent({
      id: "evt-del",
      title: "Coffee Chat",
      deletedAt: "2026-12-09T12:00:00.000Z",
      version: 2,
    });

    let isDeleted = false;
    mockCommands.listCalendarEventsInRange.mockImplementation(async (q) => {
      if (isDeleted) {
        return q.includeDeleted ? [deletedEvt] : [];
      }
      return [activeEvt];
    });
    mockCommands.deleteCalendarEvent.mockImplementation(async () => {
      isDeleted = true;
      return deletedEvt;
    });
    mockCommands.restoreCalendarEvent.mockImplementation(async () => {
      isDeleted = false;
      return {
        ...activeEvt,
        version: 3,
      };
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <AppShell>
          <CalendarPage />
        </AppShell>
      </QueryClientProvider>,
    );

    await screen.findByText("Coffee Chat");

    fireEvent.click(screen.getByRole("button", { name: "Delete Coffee Chat" }));
    await waitFor(() => {
      expect(mockCommands.deleteCalendarEvent).toHaveBeenCalledWith("evt-del", 1);
    });

    // Enable Show deleted events and restore
    fireEvent.click(screen.getByLabelText("Show deleted events"));
    const restoreBtn = await screen.findByRole("button", { name: "Restore" });
    fireEvent.click(restoreBtn);

    await waitFor(() => {
      expect(mockCommands.restoreCalendarEvent).toHaveBeenCalledWith("evt-del", 2);
    });

    // Modal exclusivity with Quick Capture
    act(() => {
      useUiStore.getState().openCalendarEventModal({
        mode: "create",
        defaultDate: "2026-12-31",
      });
    });
    expect(await screen.findByRole("dialog", { name: "New calendar event" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
  });

  it("shows loading and retryable error states in edit mode without rendering or submitting an unavailable event", async () => {
    const evt = makeEvent({ id: "evt-retry", title: "Design Review", version: 1 });
    let resolvePending!: (val: CalendarEvent) => void;
    const pendingPromise = new Promise<CalendarEvent>((resolve) => {
      resolvePending = resolve;
    });

    mockCommands.listCalendarEventsInRange.mockResolvedValue([evt]);
    mockCommands.getCalendarEvent
      .mockRejectedValueOnce(new Error("Database read failed"))
      .mockReturnValueOnce(pendingPromise);
    mockCommands.updateCalendarEvent.mockResolvedValue({
      ...evt,
      title: "Design Review v2",
      version: 2,
    });

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Edit Design Review" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit calendar event" });

    // 1. Failed detail query shows visible error + Retry, no editable form, no update mutation
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Database read failed");
    expect(within(dialog).queryByLabelText("Title")).not.toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Save Changes" })).not.toBeInTheDocument();
    expect(mockCommands.updateCalendarEvent).not.toHaveBeenCalled();

    // 2. Retry enters loading state before resolving
    fireEvent.click(within(dialog).getByRole("button", { name: "Retry" }));
    expect(await within(dialog).findByText("Loading event…")).toBeInTheDocument();
    expect(within(dialog).queryByLabelText("Title")).not.toBeInTheDocument();

    // 3. Resolving renders the editable form and allows successful editing
    act(() => {
      resolvePending(evt);
    });
    const titleInput = await within(dialog).findByLabelText("Title");
    await waitFor(() => {
      expect(titleInput).toHaveValue("Design Review");
    });

    fireEvent.change(titleInput, { target: { value: "Design Review v2" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updateCalendarEvent).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "evt-retry",
          expectedVersion: 1,
          title: "Design Review v2",
        }),
      );
    });
  });
});

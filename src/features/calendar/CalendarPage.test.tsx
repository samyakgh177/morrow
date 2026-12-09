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
import { queryKeys } from "../../lib/query-keys";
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
  createTask: vi.fn(),
  deleteTask: vi.fn(),
  updateTask: vi.fn(),
  rescheduleTask: vi.fn(),
  setRecurringOccurrenceStatus: vi.fn(),
  updateRecurringOccurrence: vi.fn(),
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
      calendarTaskModal: null,
    });
    mockCommands.getSettings.mockResolvedValue(
      makeSettings({ defaultCalendarView: "day" }),
    );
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

  it("initializes from defaultCalendarView, renders Week view with weekStartsOn, spans multi-day & timed events, navigates weeks, and opens Day view on date click", async () => {
    // 2026-12-31 is Thursday; with sunday start, week is 2026-12-27..2027-01-02
    mockCommands.getSettings.mockResolvedValue(
      makeSettings({ defaultCalendarView: "week", weekStartsOn: "sunday" }),
    );
    const multiAllDay = makeEvent({
      id: "evt-span",
      title: "Winter Retreat",
      allDay: true,
      startAt: null,
      endAt: null,
      startDate: "2026-12-30",
      endDate: "2027-01-01",
    });
    const midnightTimed = makeEvent({
      id: "evt-mid",
      title: "NYE Countdown",
      allDay: false,
      startAt: "2027-01-01T04:00:00.000Z", // 2026-12-31 23:00 EST
      endAt: "2027-01-01T06:00:00.000Z", // 2027-01-01 01:00 EST
    });
    mockCommands.listCalendarEventsInRange.mockResolvedValue([multiAllDay, midnightTimed]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    await screen.findByRole("region", { name: "Week calendar view" });
    await waitFor(() => {
      expect(mockCommands.listCalendarEventsInRange).toHaveBeenCalledWith({
        rangeStartDate: "2026-12-27",
        rangeEndDate: "2027-01-02",
        includeDeleted: false,
      });
    });

    // Multi-day all-day event appears on Dec 30, Dec 31, and Jan 1 (and not Dec 29)
    expect(within(screen.getByTestId("week-day-2026-12-29")).queryByText("Winter Retreat")).not.toBeInTheDocument();
    expect(within(screen.getByTestId("week-day-2026-12-30")).getByText("Winter Retreat")).toBeInTheDocument();
    expect(within(screen.getByTestId("week-day-2026-12-31")).getByText("Winter Retreat")).toBeInTheDocument();
    expect(within(screen.getByTestId("week-day-2027-01-01")).getByText("Winter Retreat")).toBeInTheDocument();

    // Midnight-crossing timed event appears on both Dec 31 and Jan 1
    expect(within(screen.getByTestId("week-day-2026-12-31")).getByText("NYE Countdown")).toBeInTheDocument();
    expect(within(screen.getByTestId("week-day-2027-01-01")).getByText("NYE Countdown")).toBeInTheDocument();

    // Next week steps by 7 days -> 2027-01-03..2027-01-09
    fireEvent.click(screen.getByRole("button", { name: "Next week" }));
    await waitFor(() => {
      expect(mockCommands.listCalendarEventsInRange).toHaveBeenCalledWith({
        rangeStartDate: "2027-01-03",
        rangeEndDate: "2027-01-09",
        includeDeleted: false,
      });
    });

    // Clicking a date header opens that exact date in Day view
    const nextWeekRegion = await screen.findByRole("region", { name: "Week calendar view" });
    fireEvent.click(within(nextWeekRegion).getByRole("button", { name: "Open 2027-01-05 in Day view" }));
    expect(await screen.findByRole("region", { name: "Standalone calendar events" })).toBeInTheDocument();
    expect(screen.getByText(/Tuesday, Jan 5, 2027/)).toBeInTheDocument();
  });

  it("supports Month view, adjacent-month dates, month navigation across boundaries, and Day/Week/Month switching", async () => {
    mockCommands.getSettings.mockResolvedValue(
      makeSettings({ defaultCalendarView: "month", weekStartsOn: "monday" }),
    );
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-31");

    const adjEvent = makeEvent({
      id: "evt-jan1",
      title: "New Year Day",
      allDay: true,
      startAt: null,
      endAt: null,
      startDate: "2027-01-01",
      endDate: "2027-01-01",
    });
    mockCommands.listCalendarEventsInRange.mockResolvedValue([adjEvent]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    await screen.findByRole("region", { name: "Month calendar view" });
    // December 2026 (monday start) grid spans 2026-11-30..2027-01-03
    await waitFor(() => {
      expect(mockCommands.listCalendarEventsInRange).toHaveBeenCalledWith({
        rangeStartDate: "2026-11-30",
        rangeEndDate: "2027-01-03",
        includeDeleted: false,
      });
    });

    // Adjacent-month cell 2027-01-01 displays its event and is clickable
    const jan1Cell = screen.getByTestId("month-cell-2027-01-01");
    expect(within(jan1Cell).getByText("New Year Day")).toBeInTheDocument();

    // Next month moves December 2026 -> January 2027
    fireEvent.click(screen.getByRole("button", { name: "Next month" }));
    expect(await screen.findByText("January 2027")).toBeInTheDocument();

    // Switch to Week, then back to Month, then click an adjacent/current date to open Day view
    fireEvent.click(screen.getByRole("button", { name: "Week" }));
    expect(await screen.findByRole("region", { name: "Week calendar view" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Month" }));
    const janMonthRegion = await screen.findByRole("region", { name: "Month calendar view" });

    fireEvent.click(
      within(janMonthRegion).getByRole("button", { name: "Open 2027-01-15 in Day view" }),
    );
    expect(await screen.findByRole("region", { name: "Standalone calendar events" })).toBeInTheDocument();
    expect(screen.getByText(/Friday, Jan 15, 2027/)).toBeInTheDocument();
  });

  it("queries bounded task ranges across Day/Week/Month, creates a manual task, and reschedules manual and recurring tasks without duplicates or false success", async () => {
    mockCommands.getSettings.mockResolvedValue(
      makeSettings({ defaultCalendarView: "week", weekStartsOn: "sunday" }),
    );
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-31");

    const manualTask = makeTask({
      id: "t-manual",
      title: "Manual Budget",
      scheduledDate: "2026-12-31",
      originalDate: "2026-12-31",
      plannedStart: "09:00",
      plannedEnd: "10:00",
    });
    const recurringOcc = makeTask({
      id: "t-rec-1",
      source: "recurring",
      title: "Daily Standup",
      scheduledDate: "2026-12-31",
      originalDate: "2026-12-31",
      plannedStart: "11:00",
      plannedEnd: "11:15",
      rolloverPolicy: "never",
      recurringTaskId: "rt-1",
    });

    mockCommands.listTasks.mockResolvedValue([manualTask, recurringOcc]);
    mockCommands.createTask.mockResolvedValue(
      makeTask({
        id: "t-created",
        title: "Calendar Created Task",
        scheduledDate: "2026-12-31",
        plannedStart: "15:00",
        plannedEnd: "16:00",
      }),
    );
    mockCommands.rescheduleTask.mockResolvedValue({
      ...manualTask,
      scheduledDate: "2027-01-02",
      plannedStart: "13:00",
      plannedEnd: "14:00",
      version: 2,
    });
    mockCommands.updateRecurringOccurrence
      .mockRejectedValueOnce(new Error("Occurrence locked"))
      .mockResolvedValueOnce({
        ...recurringOcc,
        scheduledDate: "2027-01-01",
        plannedStart: "10:00",
        plannedEnd: "10:15",
        version: 2,
      });

    const client = makeClient();
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    // 1. Bounded task query for Week view (2026-12-27..2027-01-02)
    await waitFor(() => {
      expect(mockCommands.listTasks).toHaveBeenCalledWith({
        scheduledDateFrom: "2026-12-27",
        scheduledDateTo: "2027-01-02",
      });
    });

    const dec31WeekCell = screen.getByTestId("week-day-2026-12-31");
    expect(within(dec31WeekCell).getByText("Manual Budget")).toBeInTheDocument();
    expect(within(dec31WeekCell).getByText("Daily Standup")).toBeInTheDocument();

    // Also verify Month view displays both tasks with bounded Month grid range
    fireEvent.click(screen.getByRole("button", { name: "Month" }));
    await waitFor(() => {
      expect(mockCommands.listTasks).toHaveBeenCalledWith({
        scheduledDateFrom: "2026-11-29",
        scheduledDateTo: "2027-01-02",
      });
    });
    const dec31MonthCell = screen.getByTestId("month-cell-2026-12-31");
    expect(within(dec31MonthCell).getByText(/Manual Budget/)).toBeInTheDocument();
    expect(within(dec31MonthCell).getByText(/Daily Standup/)).toBeInTheDocument();

    // 2. Create manual task from Calendar
    fireEvent.click(screen.getByRole("button", { name: "New Task" }));
    const createDialog = await screen.findByRole("dialog", { name: "New calendar task" });
    fireEvent.change(within(createDialog).getByLabelText("Title"), {
      target: { value: "Calendar Created Task" },
    });
    fireEvent.change(within(createDialog).getByLabelText("Start time"), {
      target: { value: "15:00" },
    });
    fireEvent.change(within(createDialog).getByLabelText("End time"), {
      target: { value: "16:00" },
    });
    fireEvent.click(within(createDialog).getByRole("button", { name: "Create Task" }));

    await waitFor(() => {
      expect(mockCommands.createTask).toHaveBeenCalledWith({
        title: "Calendar Created Task",
        scheduledDate: "2026-12-31",
        plannedStart: "15:00",
        plannedEnd: "16:00",
        priority: "medium",
        rolloverPolicy: "carry_forward",
      });
    });
    expect(mockCommands.createCalendarEvent).not.toHaveBeenCalled();
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });

    // 3. Reschedule manual task -> calls rescheduleTask, not updateRecurringOccurrence
    invalidateSpy.mockClear();
    fireEvent.click(within(dec31MonthCell).getByText(/Manual Budget/));
    const manualReschedDialog = await screen.findByRole("dialog", { name: "Reschedule task" });
    expect(within(manualReschedDialog).getByText("Manual Task")).toBeInTheDocument();
    fireEvent.change(within(manualReschedDialog).getByLabelText("Scheduled date"), {
      target: { value: "2027-01-02" },
    });
    fireEvent.change(within(manualReschedDialog).getByLabelText("Start time"), {
      target: { value: "13:00" },
    });
    fireEvent.change(within(manualReschedDialog).getByLabelText("End time"), {
      target: { value: "14:00" },
    });
    fireEvent.click(within(manualReschedDialog).getByRole("button", { name: "Save Schedule" }));

    await waitFor(() => {
      expect(mockCommands.rescheduleTask).toHaveBeenCalledWith({
        id: "t-manual",
        scheduledDate: "2027-01-02",
        plannedStart: "13:00",
        plannedEnd: "14:00",
      });
    });
    expect(mockCommands.updateRecurringOccurrence).not.toHaveBeenCalled();
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });

    // 4. Reschedule recurring occurrence: failed attempt keeps dialog open without invalidation; retry succeeds
    invalidateSpy.mockClear();
    fireEvent.click(within(dec31MonthCell).getByText(/Daily Standup/));
    const recReschedDialog = await screen.findByRole("dialog", { name: "Reschedule task" });
    expect(within(recReschedDialog).getByText("Recurring Occurrence")).toBeInTheDocument();
    fireEvent.change(within(recReschedDialog).getByLabelText("Scheduled date"), {
      target: { value: "2027-01-01" },
    });
    fireEvent.change(within(recReschedDialog).getByLabelText("Start time"), {
      target: { value: "10:00" },
    });
    fireEvent.change(within(recReschedDialog).getByLabelText("End time"), {
      target: { value: "10:15" },
    });
    fireEvent.click(within(recReschedDialog).getByRole("button", { name: "Save Schedule" }));

    expect(await within(recReschedDialog).findByRole("alert")).toHaveTextContent(
      "Occurrence locked",
    );
    expect(invalidateSpy).not.toHaveBeenCalledWith({ queryKey: [...queryKeys.recurrence] });

    fireEvent.click(within(recReschedDialog).getByRole("button", { name: "Save Schedule" }));
    await waitFor(() => {
      expect(mockCommands.updateRecurringOccurrence).toHaveBeenLastCalledWith({
        occurrenceId: "t-rec-1",
        scheduledDate: "2027-01-01",
        plannedStart: "10:00",
        plannedEnd: "10:15",
      });
    });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.recurrence] });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: [...queryKeys.tasks] });
  });

  it("renders plan tasks as noninteractive in Week and Month views without opening CalendarTaskModal", async () => {
    mockCommands.getSettings.mockResolvedValue(
      makeSettings({ defaultCalendarView: "week", weekStartsOn: "sunday" }),
    );
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-31");

    const planTask = makeTask({
      id: "t-plan-1",
      source: "plan",
      title: "Read Rust Chapter 4",
      scheduledDate: "2026-12-31",
      originalDate: "2026-12-31",
      plannedStart: "10:00",
      plannedEnd: "10:45",
      rolloverPolicy: "never",
      planTaskId: "pt-1",
      planDaySessionId: "pds-1",
      snapshotPlanName: "Rust Study",
      snapshotDayNumber: 2,
    });
    mockCommands.listTasks.mockResolvedValue([planTask]);

    const client = makeClient();
    render(
      <QueryClientProvider client={client}>
        <CalendarPage />
      </QueryClientProvider>,
    );

    const dec31WeekCell = await screen.findByTestId("week-day-2026-12-31");
    const weekPlanEl = within(dec31WeekCell).getByText("Read Rust Chapter 4");
    expect(within(dec31WeekCell).queryByRole("button", { name: /Read Rust Chapter 4/i })).not.toBeInTheDocument();
    fireEvent.click(weekPlanEl);
    expect(screen.queryByRole("dialog", { name: "Reschedule task" })).not.toBeInTheDocument();
    expect(mockCommands.rescheduleTask).not.toHaveBeenCalled();
    expect(mockCommands.updateRecurringOccurrence).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Month" }));
    const dec31MonthCell = await screen.findByTestId("month-cell-2026-12-31");
    const monthPlanEl = within(dec31MonthCell).getByText(/Read Rust Chapter 4/);
    expect(within(dec31MonthCell).queryByRole("button", { name: /Read Rust Chapter 4/i })).not.toBeInTheDocument();
    fireEvent.click(monthPlanEl);
    expect(screen.queryByRole("dialog", { name: "Reschedule task" })).not.toBeInTheDocument();
    expect(mockCommands.rescheduleTask).not.toHaveBeenCalled();
    expect(mockCommands.updateRecurringOccurrence).not.toHaveBeenCalled();
  });
});

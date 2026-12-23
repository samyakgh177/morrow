import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  ActivityEvent,
  AppSettings,
  Area,
  GoalWithDetails,
  Plan,
  PlanDay,
  PlanTask,
  PlanTaskResource,
  PlanWithCurriculum,
  ProjectWithDetails,
} from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { PlansPage } from "./PlansPage";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  captureInboxItem: vi.fn(),
  listAreas: vi.fn(),
  listProjects: vi.fn(),
  listGoals: vi.fn(),
  listPlans: vi.fn(),
  getPlanWithCurriculum: vi.fn(),
  createPlan: vi.fn(),
  updatePlan: vi.fn(),
  deletePlan: vi.fn(),
  restorePlan: vi.fn(),
  createPlanDay: vi.fn(),
  updatePlanDay: vi.fn(),
  deletePlanDay: vi.fn(),
  restorePlanDay: vi.fn(),
  reorderPlanDays: vi.fn(),
  createPlanTask: vi.fn(),
  updatePlanTask: vi.fn(),
  deletePlanTask: vi.fn(),
  restorePlanTask: vi.fn(),
  reorderPlanTasks: vi.fn(),
  createPlanTaskResource: vi.fn(),
  updatePlanTaskResource: vi.fn(),
  deletePlanTaskResource: vi.fn(),
  restorePlanTaskResource: vi.fn(),
  reorderPlanTaskResources: vi.fn(),
  listPlanActivity: vi.fn(),
  listPlanEnrollments: vi.fn(),
  listEnrollmentSessions: vi.fn(),
  getPlanSessionDetail: vi.fn(),
  listActivePlanSessions: vi.fn(),
  enrollInPlan: vi.fn(),
  pauseEnrollment: vi.fn(),
  resumeEnrollment: vi.fn(),
  completeEnrollment: vi.fn(),
  abandonEnrollment: vi.fn(),
  startPlanDaySession: vi.fn(),
  jumpToPlanDay: vi.fn(),
  revisitPlanDay: vi.fn(),
  repeatCurrentDay: vi.fn(),
  closePlanDaySession: vi.fn(),
  setPlanTaskStatus: vi.fn(),
}));

vi.mock("../../lib/bindings", () => ({
  commands: mockCommands,
}));

function makeSettings(): AppSettings {
  return {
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
    recurrenceHorizonDays: 14,
    defaultCalendarView: "day",
    defaultEventDurationMinutes: 60,
    autoBackupEnabled: false,
    backupRetentionCount: 5,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    version: 1,
  };
}

function makePlan(overrides: Partial<Plan> = {}): Plan {
  return {
    id: "plan-1",
    title: "Rust Mastery",
    description: "Systems programming track",
    areaId: "area-1",
    projectId: "proj-1",
    goalId: "goal-1",
    status: "draft",
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeDay(overrides: Partial<PlanDay> = {}): PlanDay {
  return {
    id: "day-1",
    planId: "plan-1",
    dayNumber: 1,
    title: "Ownership",
    description: "Borrow checker basics",
    phaseTitle: "Foundations",
    phaseOrder: 0,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeTask(overrides: Partial<PlanTask> = {}): PlanTask {
  return {
    id: "pt-1",
    planDayId: "day-1",
    title: "Read Chapter 4",
    description: null,
    priority: "medium",
    plannedStart: null,
    plannedEnd: null,
    estimatedMinutes: 45,
    notes: null,
    sortOrder: 0,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeResource(overrides: Partial<PlanTaskResource> = {}): PlanTaskResource {
  return {
    id: "res-1",
    planTaskId: "pt-1",
    title: "The Rust Book",
    url: "https://doc.rust-lang.org/book/",
    resourceType: "book",
    notes: null,
    sortOrder: 0,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function renderWithQuery(ui: React.ReactElement) {
  const queryClient = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  });
  return render(<QueryClientProvider client={queryClient}>{ui}</QueryClientProvider>);
}

describe("M8 Phase 2 — Plans Library & Curriculum Editor", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "plans",
      sidebarCollapsed: false,
      quickCaptureOpen: false,
      timeLogsTaskId: null,
      pendingTimerSwitchTarget: null,
      recurringModal: null,
      editingRecurringOccurrence: null,
      calendarEventModal: null,
      calendarTaskModal: null,
      habitModal: null,
      habitLogModal: null,
      habitDetailId: null,
      areaModal: null,
      areaDetailId: null,
      goalModal: null,
      goalDetailId: null,
      projectModal: null,
      projectDetailId: null,
      planModal: null,
      editingPlanId: null,
      rolloverRunning: false,
      rolloverError: null,
    });

    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listPlanEnrollments.mockResolvedValue([]);
    mockCommands.listEnrollmentSessions.mockResolvedValue([]);
    mockCommands.listAreas.mockResolvedValue([
      {
        id: "area-1",
        name: "Engineering",
        description: null,
        color: null,
        icon: null,
        sortOrder: 0,
        status: "active",
        createdAt: "2026-12-10T00:00:00.000Z",
        updatedAt: "2026-12-10T00:00:00.000Z",
        deletedAt: null,
        version: 1,
      } satisfies Area,
    ]);
    mockCommands.listProjects.mockResolvedValue([
      {
        project: {
          id: "proj-1",
          areaId: "area-1",
          name: "Systems Study",
          description: null,
          status: "active",
          priority: "medium",
          startDate: null,
          targetDate: null,
          completedAt: null,
          createdAt: "2026-12-10T00:00:00.000Z",
          updatedAt: "2026-12-10T00:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        linkedGoals: [],
      } satisfies ProjectWithDetails,
    ]);
    mockCommands.listGoals.mockResolvedValue([
      {
        goal: {
          id: "goal-1",
          areaId: "area-1",
          title: "Learn Rust",
          description: null,
          status: "active",
          progressType: "manual",
          targetValue: null,
          currentValue: 0,
          unit: null,
          startDate: null,
          targetDate: null,
          completedAt: null,
          createdAt: "2026-12-10T00:00:00.000Z",
          updatedAt: "2026-12-10T00:00:00.000Z",
          deletedAt: null,
          version: 1,
        },
        progress: {
          progressType: "manual",
          percentage: 0,
          completedUnits: 0,
          totalUnits: 100,
          currentValue: 0,
          targetValue: null,
          unit: null,
        },
        milestones: [],
        linkedProjects: [],
      } satisfies GoalWithDetails,
    ]);

    mockCommands.listPlans.mockResolvedValue([makePlan()]);
    mockCommands.getPlanWithCurriculum.mockResolvedValue({
      plan: makePlan(),
      days: [
        {
          day: makeDay(),
          tasks: [
            {
              task: makeTask(),
              resources: [makeResource()],
            },
          ],
        },
        {
          day: makeDay({ id: "day-2", dayNumber: 2, title: "Lifetimes" }),
          tasks: [],
        },
      ],
    } satisfies PlanWithCurriculum);
    mockCommands.listPlanActivity.mockResolvedValue([
      {
        id: "act-1",
        entityType: "plan",
        entityId: "plan-1",
        eventType: "created",
        oldValue: null,
        newValue: "Rust Mastery",
        occurredAt: "2026-12-10T00:00:00.000Z",
        deviceId: "dev-1",
      } satisfies ActivityEvent,
    ]);
  });

  it("renders loading, error/retry, empty, and populated PlansPage states", async () => {
    mockCommands.listPlans.mockRejectedValueOnce(new Error("DB offline"));
    renderWithQuery(<PlansPage />);

    expect(screen.getByText("Loading Learning Plans…")).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("DB offline");

    mockCommands.listPlans.mockResolvedValueOnce([]);
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("No plans match this view")).toBeInTheDocument();
  });

  it("creates, edits, clears relationships, changes status, confirms deletion, and surfaces live-enrollment error", async () => {
    mockCommands.createPlan.mockResolvedValue(
      makePlan({ id: "plan-2", title: "TypeScript Deep Dive" }),
    );
    mockCommands.updatePlan.mockResolvedValue(
      makePlan({ areaId: null, status: "ready", version: 2 }),
    );
    mockCommands.deletePlan.mockRejectedValueOnce(
      new Error("Cannot delete a plan with an active or paused enrollment"),
    );

    const { container } = renderWithQuery(<PlansPage />);
    expect(await screen.findByText("Rust Mastery")).toBeInTheDocument();

    // Create plan
    fireEvent.click(screen.getByRole("button", { name: /New Plan/i }));
    const createDialog = await screen.findByRole("dialog");
    expect(container).not.toContainElement(createDialog);
    fireEvent.change(within(createDialog).getByLabelText(/Title \*/i), {
      target: { value: "TypeScript Deep Dive" },
    });
    const areaSelect = within(createDialog).getByLabelText("Area");
    await within(areaSelect).findByRole("option", { name: "Engineering" });
    fireEvent.change(areaSelect, { target: { value: "area-1" } });
    fireEvent.click(within(createDialog).getByRole("button", { name: "Create Plan" }));

    await waitFor(() => {
      expect(mockCommands.createPlan).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "TypeScript Deep Dive",
          areaId: "area-1",
          status: "draft",
        }),
      );
    });

    // Edit plan & explicitly clear areaId
    fireEvent.click(screen.getByRole("button", { name: "Edit Rust Mastery" }));
    const editDialog = await screen.findByRole("dialog");
    const editArea = within(editDialog).getByLabelText("Area");
    await within(editArea).findByRole("option", { name: "Engineering" });
    fireEvent.change(editArea, { target: { value: "" } });
    fireEvent.change(within(editDialog).getByLabelText("Status"), {
      target: { value: "ready" },
    });
    fireEvent.click(within(editDialog).getByRole("button", { name: "Save Changes" }));

    await waitFor(() => {
      expect(mockCommands.updatePlan).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "plan-1",
          expectedVersion: 1,
          areaId: null,
          status: "ready",
        }),
      );
    });

    // Delete confirmation + live enrollment rejection
    fireEvent.click(screen.getByRole("button", { name: "Delete Rust Mastery" }));
    expect(mockCommands.deletePlan).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel delete Rust Mastery" }));
    expect(mockCommands.deletePlan).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete Rust Mastery" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Rust Mastery" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Cannot delete a plan with an active or paused enrollment",
    );
  });

  it("manages days, tasks, resources, reordering, conflicts, and activity history in PlanEditorView", async () => {
    mockCommands.reorderPlanDays.mockResolvedValue([]);
    mockCommands.reorderPlanTasks.mockResolvedValue([]);
    mockCommands.reorderPlanTaskResources.mockResolvedValue([]);
    mockCommands.createPlanDay.mockResolvedValue(
      makeDay({ id: "day-3", dayNumber: 3, title: "Async" }),
    );
    mockCommands.createPlanTask.mockResolvedValue(
      makeTask({ id: "pt-2", title: "Write Mini Project", sortOrder: 1 }),
    );
    mockCommands.createPlanTaskResource.mockResolvedValue(
      makeResource({ id: "res-2", title: "Rustonomicon", sortOrder: 1 }),
    );
    mockCommands.updatePlanDay.mockRejectedValueOnce(new Error("Plan day version mismatch"));

    renderWithQuery(<PlansPage />);
    expect(await screen.findByText("Rust Mastery")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Rust Mastery"));
    expect(await screen.findByText("Day 1")).toBeInTheDocument();
    expect(screen.getByText("Read Chapter 4")).toBeInTheDocument();
    expect(screen.getByText("The Rust Book")).toBeInTheDocument();
    expect(screen.getByText("created")).toBeInTheDocument();

    // Reorder days
    fireEvent.click(screen.getByRole("button", { name: "Move day Ownership down" }));
    await waitFor(() => {
      expect(mockCommands.reorderPlanDays).toHaveBeenCalledWith({
        planId: "plan-1",
        orderedDayIds: ["day-2", "day-1"],
      });
    });

    // Add Day
    fireEvent.click(screen.getByRole("button", { name: /Add Day/i }));
    fireEvent.change(screen.getByLabelText("New day title"), {
      target: { value: "Async" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Create Day" }));
    await waitFor(() => {
      expect(mockCommands.createPlanDay).toHaveBeenCalledWith(
        expect.objectContaining({ planId: "plan-1", title: "Async" }),
      );
    });

    // Stale conflict on Edit Day
    fireEvent.click(screen.getByRole("button", { name: "Edit day Ownership" }));
    fireEvent.change(screen.getByLabelText("Edit day title"), {
      target: { value: "Ownership Updated" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Day" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Plan day version mismatch");
    expect(screen.getByRole("button", { name: "Reload Plan" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    // Add Task
    fireEvent.click(screen.getAllByRole("button", { name: /^Task$/i })[0]);
    fireEvent.change(screen.getByLabelText("New plan task title"), {
      target: { value: "Write Mini Project" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Task" }));
    await waitFor(() => {
      expect(mockCommands.createPlanTask).toHaveBeenCalledWith(
        expect.objectContaining({ planDayId: "day-1", title: "Write Mini Project" }),
      );
    });

    // Add Resource
    fireEvent.click(screen.getByRole("button", { name: /^Resource$/i }));
    fireEvent.change(screen.getByLabelText("New resource title"), {
      target: { value: "Rustonomicon" },
    });
    fireEvent.change(screen.getByLabelText("New resource URL"), {
      target: { value: "https://doc.rust-lang.org/nomicon/" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Resource" }));
    await waitFor(() => {
      expect(mockCommands.createPlanTaskResource).toHaveBeenCalledWith(
        expect.objectContaining({
          planTaskId: "pt-1",
          title: "Rustonomicon",
          url: "https://doc.rust-lang.org/nomicon/",
        }),
      );
    });
  });

  it("suppresses Quick Capture Cmd/Ctrl+K while PlanFormModal is open", async () => {
    renderWithQuery(
      <AppShell>
        <PlansPage />
      </AppShell>,
    );

    expect(await screen.findByText("Rust Mastery")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /New Plan/i }));
    expect(await screen.findByRole("dialog", { name: "New Learning Plan" })).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Quick Capture" })).not.toBeInTheDocument();
  });
});

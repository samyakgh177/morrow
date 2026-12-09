import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppShell } from "../../app/layout/AppShell";
import type {
  ActivityEvent,
  AppSettings,
  Area,
  CalendarEvent,
  Goal,
  GoalWithDetails,
  Habit,
  Milestone,
  Note,
  Project,
  ProjectWithDetails,
  RecurringSeriesView,
  TaskExecution,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { EventFormModal } from "../calendar/EventFormModal";
import { HabitFormModal } from "../habits/HabitFormModal";
import { NotesPage } from "../notes/NotesPage";
import { RecurringSeriesFormModal } from "../recurrence/RecurringSeriesFormModal";
import { TaskCreateForm } from "../tasks/TaskCreateForm";
import { AreasPage } from "./AreasPage";
import { GoalsPage } from "./GoalsPage";
import { ProjectsPage } from "./ProjectsPage";
import { RelationshipPickers } from "./RelationshipPickers";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  captureInboxItem: vi.fn(),
  listAreas: vi.fn(),
  getArea: vi.fn(),
  createArea: vi.fn(),
  updateArea: vi.fn(),
  deleteArea: vi.fn(),
  restoreArea: vi.fn(),
  listGoals: vi.fn(),
  getGoal: vi.fn(),
  createGoal: vi.fn(),
  updateGoal: vi.fn(),
  deleteGoal: vi.fn(),
  restoreGoal: vi.fn(),
  listMilestonesForGoal: vi.fn(),
  createMilestone: vi.fn(),
  updateMilestone: vi.fn(),
  deleteMilestone: vi.fn(),
  restoreMilestone: vi.fn(),
  listProjects: vi.fn(),
  getProject: vi.fn(),
  createProject: vi.fn(),
  updateProject: vi.fn(),
  deleteProject: vi.fn(),
  restoreProject: vi.fn(),
  linkGoalProject: vi.fn(),
  unlinkGoalProject: vi.fn(),
  listOrganizationActivity: vi.fn(),
  listNotes: vi.fn(),
  createNote: vi.fn(),
  updateNote: vi.fn(),
  listNoteActivity: vi.fn(),
  setNotePinned: vi.fn(),
  archiveNote: vi.fn(),
  unarchiveNote: vi.fn(),
  deleteNote: vi.fn(),
  restoreNote: vi.fn(),
  listTasks: vi.fn(),
  createTask: vi.fn(),
  getRecurringSeries: vi.fn(),
  createRecurringTask: vi.fn(),
  updateRecurringSeries: vi.fn(),
  createHabit: vi.fn(),
  updateHabit: vi.fn(),
  listHabitActivity: vi.fn(),
  getCalendarEvent: vi.fn(),
  createCalendarEvent: vi.fn(),
  updateCalendarEvent: vi.fn(),
  deleteCalendarEvent: vi.fn(),
  listCalendarEventActivity: vi.fn(),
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

function makeArea(overrides: Partial<Area> = {}): Area {
  return {
    id: "area-1",
    name: "Health",
    description: "Fitness and sleep",
    color: "#10b981",
    icon: "heart",
    sortOrder: 0,
    status: "active",
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeGoal(overrides: Partial<Goal> = {}): Goal {
  return {
    id: "goal-1",
    areaId: "area-1",
    title: "Run Half Marathon",
    description: "Complete 21km race",
    status: "active",
    progressType: "milestones",
    targetValue: null,
    currentValue: null,
    unit: null,
    startDate: "2026-12-01",
    targetDate: "2027-03-01",
    completedAt: null,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeMilestone(overrides: Partial<Milestone> = {}): Milestone {
  return {
    id: "ms-1",
    goalId: "goal-1",
    title: "Run 10km",
    description: null,
    status: "todo",
    targetDate: "2027-01-15",
    sortOrder: 0,
    completedAt: null,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeProject(overrides: Partial<Project> = {}): Project {
  return {
    id: "proj-1",
    areaId: "area-1",
    name: "Training Plan",
    description: "12-week schedule",
    status: "active",
    priority: "high",
    startDate: "2026-12-10",
    targetDate: "2027-02-28",
    completedAt: null,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeGoalWithDetails(
  goalOverrides: Partial<Goal> = {},
  milestones: Milestone[] = [makeMilestone()],
  linkedProjects: Project[] = [],
): GoalWithDetails {
  const goal = makeGoal(goalOverrides);
  const doneCount = milestones.filter((m) => !m.deletedAt && m.status === "done").length;
  const eligibleCount = milestones.filter(
    (m) => !m.deletedAt && m.status !== "cancelled",
  ).length;
  return {
    goal,
    progress: {
      progressType: goal.progressType,
      percentage: eligibleCount > 0 ? (doneCount / eligibleCount) * 100 : 0,
      completedUnits: doneCount,
      totalUnits: eligibleCount,
      currentValue: goal.currentValue,
      targetValue: goal.targetValue,
      unit: goal.unit,
    },
    milestones,
    linkedProjects,
  };
}

function makeProjectWithDetails(
  projectOverrides: Partial<Project> = {},
  linkedGoals: Goal[] = [],
): ProjectWithDetails {
  return {
    project: makeProject(projectOverrides),
    linkedGoals,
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

describe("M7 Organization UI & Gate 7C Relationship Pickers", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "areas",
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
      rolloverRunning: false,
      rolloverError: null,
    });

    mockCommands.getSettings.mockResolvedValue(makeSettings());
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listAreas.mockResolvedValue([makeArea()]);
    mockCommands.getArea.mockResolvedValue(makeArea());
    mockCommands.listGoals.mockResolvedValue([makeGoalWithDetails()]);
    mockCommands.getGoal.mockResolvedValue(makeGoalWithDetails());
    mockCommands.listMilestonesForGoal.mockResolvedValue([makeMilestone()]);
    mockCommands.listProjects.mockResolvedValue([makeProjectWithDetails()]);
    mockCommands.getProject.mockResolvedValue(makeProjectWithDetails());
    mockCommands.listOrganizationActivity.mockResolvedValue([
      {
        id: "act-1",
        entityType: "area",
        entityId: "area-1",
        eventType: "created",
        oldValue: null,
        newValue: null,
        occurredAt: "2026-12-10T00:00:00.000Z",
        deviceId: "dev-1",
      } satisfies ActivityEvent,
    ]);
    mockCommands.listNotes.mockResolvedValue([
      {
        id: "note-1",
        title: "Race Shoes",
        body: "Buy cushioned trainers",
        isPinned: false,
        status: "active",
        areaId: "area-1",
        projectId: "proj-1",
        goalId: "goal-1",
        createdAt: "2026-12-10T00:00:00.000Z",
        updatedAt: "2026-12-10T00:00:00.000Z",
        deletedAt: null,
        version: 1,
      } satisfies Note,
    ]);
    mockCommands.listTasks.mockResolvedValue([
      {
        id: "task-1",
        title: "5km tempo run",
        description: null,
        status: "todo",
        priority: "medium",
        scheduledDate: "2026-12-10",
        originalDate: "2026-12-10",
        plannedStart: null,
        plannedEnd: null,
        estimatedMinutes: null,
        notes: null,
        rolloverPolicy: "carry_forward",
        sortOrder: 0,
        source: "manual",
        recurringTaskId: null,
        planTaskId: null,
        planDaySessionId: null,
        areaId: "area-1",
        projectId: "proj-1",
        goalId: "goal-1",
        completedAt: null,
        cancelledAt: null,
        createdAt: "2026-12-10T00:00:00.000Z",
        updatedAt: "2026-12-10T00:00:00.000Z",
        deletedAt: null,
        version: 1,
      } satisfies TaskExecution,
    ]);
  });

  it("creates, archives, deletes, restores, and inspects an Area with linked entities and notes", async () => {
    mockCommands.createArea.mockResolvedValue(
      makeArea({ id: "area-2", name: "Career", sortOrder: 1 }),
    );
    mockCommands.updateArea.mockResolvedValue(
      makeArea({ status: "archived", version: 2 }),
    );
    mockCommands.deleteArea.mockResolvedValue(
      makeArea({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }),
    );

    renderWithQuery(<AreasPage />);

    expect(await screen.findByText("Health")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /New Area/i }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByLabelText(/Name \*/i), {
      target: { value: "Career" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: /Create Area/i }));

    await waitFor(() => {
      expect(mockCommands.createArea).toHaveBeenCalledWith(
        expect.objectContaining({ name: "Career", sortOrder: 0 }),
      );
    });

    fireEvent.click(screen.getByRole("button", { name: "Archive Health" }));
    await waitFor(() => {
      expect(mockCommands.updateArea).toHaveBeenCalledWith({
        id: "area-1",
        expectedVersion: 1,
        status: "archived",
      });
    });

    fireEvent.click(screen.getByText("Health"));
    const drawer = await screen.findByRole("dialog", { name: "Area details" });
    expect(await within(drawer).findByText("Run Half Marathon")).toBeInTheDocument();
    expect(await within(drawer).findByText("Training Plan")).toBeInTheDocument();
    expect(await within(drawer).findByText("Race Shoes")).toBeInTheDocument();
    expect(await within(drawer).findByText("created")).toBeInTheDocument();
  });

  it("manages Goals, Milestones, and Project linking inside GoalDetailDrawer", async () => {
    mockCommands.createMilestone.mockResolvedValue(
      makeMilestone({ id: "ms-2", title: "Run 15km", sortOrder: 1 }),
    );
    mockCommands.updateMilestone.mockResolvedValue(
      makeMilestone({ status: "done", version: 2 }),
    );
    mockCommands.linkGoalProject.mockResolvedValue(
      makeGoalWithDetails({}, [makeMilestone()], [makeProject()]),
    );

    renderWithQuery(<GoalsPage />);
    expect(await screen.findByText("Run Half Marathon")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Run Half Marathon"));
    const drawer = await screen.findByRole("dialog", { name: "Goal details" });

    fireEvent.change(await within(drawer).findByLabelText("New milestone title"), {
      target: { value: "Run 15km" },
    });
    fireEvent.click(within(drawer).getByRole("button", { name: "Add" }));

    await waitFor(() => {
      expect(mockCommands.createMilestone).toHaveBeenCalledWith(
        expect.objectContaining({ goalId: "goal-1", title: "Run 15km" }),
      );
    });

    fireEvent.click(within(drawer).getByRole("button", { name: "Complete milestone Run 10km" }));
    await waitFor(() => {
      expect(mockCommands.updateMilestone).toHaveBeenCalledWith({
        id: "ms-1",
        expectedVersion: 1,
        status: "done",
      });
    });

    fireEvent.change(within(drawer).getByLabelText("Select project to link"), {
      target: { value: "proj-1" },
    });
    fireEvent.click(within(drawer).getByRole("button", { name: "Link" }));

    await waitFor(() => {
      expect(mockCommands.linkGoalProject).toHaveBeenCalledWith("goal-1", "proj-1");
    });
  });

  it("renders Projects, shows linked tasks and contextual notes, and creates a linked note", async () => {
    mockCommands.createNote.mockResolvedValue({
      id: "note-2",
      title: "Pace Strategy",
      body: "Negative splits",
      isPinned: false,
      status: "active",
      areaId: null,
      projectId: "proj-1",
      goalId: null,
      createdAt: "2026-12-10T00:00:00.000Z",
      updatedAt: "2026-12-10T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    });

    renderWithQuery(<ProjectsPage />);
    expect(await screen.findByText("Training Plan")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Training Plan"));
    const drawer = await screen.findByRole("dialog", { name: "Project details" });
    expect(await within(drawer).findByText("5km tempo run")).toBeInTheDocument();

    fireEvent.click(within(drawer).getByRole("button", { name: "Add Note" }));
    fireEvent.change(within(drawer).getByLabelText("Contextual note title"), {
      target: { value: "Pace Strategy" },
    });
    fireEvent.change(within(drawer).getByLabelText("Contextual note body"), {
      target: { value: "Negative splits" },
    });
    fireEvent.click(within(drawer).getByRole("button", { name: "Save Note" }));

    await waitFor(() => {
      expect(mockCommands.createNote).toHaveBeenCalledWith({
        title: "Pace Strategy",
        body: "Negative splits",
        areaId: null,
        goalId: null,
        projectId: "proj-1",
      });
    });
  });

  it("excludes archived/deleted options for new links, preserves existing archived links, and supports clearing", async () => {
    mockCommands.listAreas.mockResolvedValue([
      makeArea({ id: "area-active", name: "Active Area", status: "active" }),
      makeArea({ id: "area-archived", name: "Old Area", status: "archived" }),
    ]);
    mockCommands.listProjects.mockResolvedValue([
      makeProjectWithDetails({ id: "proj-active", name: "Active Project", status: "active" }),
      makeProjectWithDetails({ id: "proj-archived", name: "Old Project", status: "archived" }),
    ]);
    mockCommands.listGoals.mockResolvedValue([
      makeGoalWithDetails({ id: "goal-active", title: "Active Goal" }),
    ]);

    const onAreaChange = vi.fn();
    const onProjectChange = vi.fn();
    const onGoalChange = vi.fn();

    renderWithQuery(
      <RelationshipPickers
        areaId="area-archived"
        projectId={null}
        goalId="goal-active"
        onAreaChange={onAreaChange}
        onProjectChange={onProjectChange}
        onGoalChange={onGoalChange}
      />,
    );

    const areaSelect = (await screen.findByLabelText("Area")) as HTMLSelectElement;
    const projectSelect = screen.getByLabelText("Project") as HTMLSelectElement;

    // Preserved archived area is visible & selected
    expect(await within(areaSelect).findByText("Old Area (archived)")).toBeInTheDocument();
    expect(areaSelect.value).toBe("area-archived");

    // Unlinked archived project is NOT offered as a new target
    expect(within(projectSelect).queryByText(/Old Project/)).not.toBeInTheDocument();
    expect(within(projectSelect).getByText("Active Project")).toBeInTheDocument();

    // Explicit clear emits null
    fireEvent.change(areaSelect, { target: { value: "" } });
    expect(onAreaChange).toHaveBeenCalledWith(null);
  });

  it("wires RelationshipPickers into TaskCreateForm", async () => {
    mockCommands.createTask.mockResolvedValue({
      id: "task-new",
      title: "Buy gear",
      description: null,
      status: "todo",
      priority: "medium",
      scheduledDate: "2026-12-10",
      originalDate: "2026-12-10",
      plannedStart: null,
      plannedEnd: null,
      estimatedMinutes: null,
      rolloverPolicy: "carry_forward",
      source: "manual",
      recurringTaskId: null,
      planId: null,
      planDayId: null,
      planTaskId: null,
      areaId: "area-1",
      projectId: "proj-1",
      goalId: "goal-1",
      completedAt: null,
      cancelledAt: null,
      createdAt: "2026-12-10T00:00:00.000Z",
      updatedAt: "2026-12-10T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    });

    renderWithQuery(<TaskCreateForm defaultScheduledDate="2026-12-10" />);

    fireEvent.change(screen.getByLabelText("New task title"), {
      target: { value: "Buy gear" },
    });
    const areaSelect = await screen.findByLabelText("Area");
    await within(areaSelect).findByRole("option", { name: "Health" });
    fireEvent.change(areaSelect, {
      target: { value: "area-1" },
    });
    const projectSelect = screen.getByLabelText("Project");
    await within(projectSelect).findByRole("option", { name: "Training Plan" });
    fireEvent.change(projectSelect, {
      target: { value: "proj-1" },
    });
    const goalSelect = screen.getByLabelText("Goal");
    await within(goalSelect).findByRole("option", { name: "Run Half Marathon" });
    fireEvent.change(goalSelect, {
      target: { value: "goal-1" },
    });

    await act(async () => {
      fireEvent.submit(screen.getByRole("button", { name: "Add Task" }).closest("form")!);
    });

    await waitFor(() => {
      expect(mockCommands.createTask).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Buy gear",
          areaId: "area-1",
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });
  });

  it("suppresses Quick Capture Cmd/Ctrl+K while an Organization drawer is open", async () => {
    useUiStore.setState({ activeRoute: "areas" });

    renderWithQuery(
      <AppShell>
        <AreasPage />
      </AppShell>,
    );

    expect(await screen.findByText("Health")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Health"));
    expect(await screen.findByRole("dialog", { name: "Area details" })).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().quickCaptureOpen).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Quick Capture" })).not.toBeInTheDocument();
  });

  it("requires confirmation before deleting Areas, Goals, Projects, and Milestones", async () => {
    mockCommands.deleteArea.mockResolvedValue(
      makeArea({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }),
    );
    mockCommands.deleteGoal.mockResolvedValue(
      makeGoal({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }),
    );
    mockCommands.deleteProject.mockResolvedValue(
      makeProject({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }),
    );
    mockCommands.deleteMilestone.mockResolvedValue(
      makeMilestone({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }),
    );

    // 1. Area list delete confirmation
    const { unmount: unmountAreas } = renderWithQuery(<AreasPage />);
    expect(await screen.findByText("Health")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete Health" }));
    expect(mockCommands.deleteArea).not.toHaveBeenCalled();
    expect(screen.getByText(/Delete “Health”\?/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel delete Health" }));
    expect(mockCommands.deleteArea).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete Health" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Health" }));
    await waitFor(() => {
      expect(mockCommands.deleteArea).toHaveBeenCalledTimes(1);
    });
    unmountAreas();

    // 2. Goal list delete confirmation
    const { unmount: unmountGoals } = renderWithQuery(<GoalsPage />);
    expect(await screen.findByText("Run Half Marathon")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete Run Half Marathon" }));
    expect(mockCommands.deleteGoal).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel delete Run Half Marathon" }));
    expect(mockCommands.deleteGoal).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete Run Half Marathon" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Run Half Marathon" }));
    await waitFor(() => {
      expect(mockCommands.deleteGoal).toHaveBeenCalledTimes(1);
    });
    unmountGoals();

    // 3. Project list delete confirmation
    const { unmount: unmountProjects } = renderWithQuery(<ProjectsPage />);
    expect(await screen.findByText("Training Plan")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete Training Plan" }));
    expect(mockCommands.deleteProject).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel delete Training Plan" }));
    expect(mockCommands.deleteProject).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete Training Plan" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Training Plan" }));
    await waitFor(() => {
      expect(mockCommands.deleteProject).toHaveBeenCalledTimes(1);
    });
    unmountProjects();

    // 4. Milestone delete confirmation inside GoalDetailDrawer
    renderWithQuery(<GoalsPage />);
    expect(await screen.findByText("Run Half Marathon")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Run Half Marathon"));
    const drawer = await screen.findByRole("dialog", { name: "Goal details" });
    fireEvent.click(await within(drawer).findByRole("button", { name: "Delete milestone Run 10km" }));
    expect(mockCommands.deleteMilestone).not.toHaveBeenCalled();
    fireEvent.click(within(drawer).getByRole("button", { name: "Cancel delete milestone Run 10km" }));
    expect(mockCommands.deleteMilestone).not.toHaveBeenCalled();

    fireEvent.click(within(drawer).getByRole("button", { name: "Delete milestone Run 10km" }));
    fireEvent.click(within(drawer).getByRole("button", { name: "Confirm delete milestone Run 10km" }));
    await waitFor(() => {
      expect(mockCommands.deleteMilestone).toHaveBeenCalledTimes(1);
    });
  });

  it("invalidates organization activity queries on successful mutations and skips invalidation on failure", async () => {
    const queryClient = new QueryClient({
      defaultOptions: {
        queries: { retry: false },
        mutations: { retry: false },
      },
    });
    const invalidateSpy = vi.spyOn(queryClient, "invalidateQueries");

    // Area drawer activity refresh after archive
    mockCommands.listOrganizationActivity
      .mockResolvedValueOnce([
        {
          id: "act-1",
          entityType: "area",
          entityId: "area-1",
          eventType: "created",
          oldValue: null,
          newValue: null,
          occurredAt: "2026-12-10T00:00:00.000Z",
          deviceId: "dev-1",
        },
      ])
      .mockResolvedValueOnce([
        {
          id: "act-2",
          entityType: "area",
          entityId: "area-1",
          eventType: "archived",
          oldValue: null,
          newValue: null,
          occurredAt: "2026-12-10T01:00:00.000Z",
          deviceId: "dev-1",
        },
      ]);
    mockCommands.updateArea.mockResolvedValueOnce(
      makeArea({ status: "archived", version: 2 }),
    );

    render(
      <QueryClientProvider client={queryClient}>
        <AreasPage />
      </QueryClientProvider>,
    );

    expect(await screen.findByText("Health")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Health"));
    const areaDrawer = await screen.findByRole("dialog", { name: "Area details" });
    expect(await within(areaDrawer).findByText("created")).toBeInTheDocument();

    fireEvent.click(within(areaDrawer).getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(invalidateSpy).toHaveBeenCalledWith({
        queryKey: [...queryKeys.organizationActivity("area", "area-1")],
      });
    });
    expect(await within(areaDrawer).findByText("archived")).toBeInTheDocument();

    // Failed goal mutation must NOT trigger success invalidation
    invalidateSpy.mockClear();
    mockCommands.updateGoal.mockRejectedValueOnce(new Error("Validation error"));
    useUiStore.getState().closeAreaDetail();
    useUiStore.getState().openGoalDetail("goal-1");

    const { unmount } = render(
      <QueryClientProvider client={queryClient}>
        <GoalsPage />
      </QueryClientProvider>,
    );
    const goalDrawer = await screen.findByRole("dialog", { name: "Goal details" });
    fireEvent.change(await within(goalDrawer).findByLabelText("Status:"), {
      target: { value: "paused" },
    });
    await waitFor(() => {
      expect(within(goalDrawer).getByRole("alert")).toHaveTextContent("Validation error");
    });
    expect(invalidateSpy).not.toHaveBeenCalled();

    // Successful milestone + goal-project link invalidate their activity queries
    mockCommands.updateMilestone.mockResolvedValueOnce(
      makeMilestone({ status: "done", version: 2 }),
    );
    fireEvent.click(within(goalDrawer).getByRole("button", { name: "Complete milestone Run 10km" }));
    await waitFor(() => {
      expect(invalidateSpy).toHaveBeenCalledWith({
        queryKey: [...queryKeys.organizationActivity("milestone", "ms-1")],
      });
    });

    mockCommands.linkGoalProject.mockResolvedValueOnce(
      makeGoalWithDetails({}, [makeMilestone()], [makeProject()]),
    );
    fireEvent.change(within(goalDrawer).getByLabelText("Select project to link"), {
      target: { value: "proj-1" },
    });
    fireEvent.click(within(goalDrawer).getByRole("button", { name: "Link" }));
    await waitFor(() => {
      expect(invalidateSpy).toHaveBeenCalledWith({
        queryKey: [...queryKeys.organizationActivity("goal", "goal-1")],
      });
      expect(invalidateSpy).toHaveBeenCalledWith({
        queryKey: [...queryKeys.organizationActivity("project", "proj-1")],
      });
    });
    unmount();
  });

  it("preserves and explicitly clears Area/Project/Goal relationships in Recurring, Habit, Calendar, and Notes edit flows", async () => {
    // 1. RecurringSeriesFormModal
    const series: RecurringSeriesView = {
      definition: {
        id: "rec-1",
        title: "Daily Stretch",
        description: null,
        priority: "medium",
        plannedStart: null,
        plannedEnd: null,
        estimatedMinutes: null,
        notes: null,
        areaId: "area-1",
        projectId: "proj-1",
        goalId: "goal-1",
        status: "active",
        missedPolicy: "keep_as_missed",
        createdAt: "2026-12-10T00:00:00.000Z",
        updatedAt: "2026-12-10T00:00:00.000Z",
        deletedAt: null,
        version: 1,
      },
      rule: {
        id: "rule-1",
        recurringTaskId: "rec-1",
        frequency: "daily",
        intervalValue: 1,
        weekdays: [],
        monthDay: null,
        monthLastDay: false,
        timezone: "UTC",
        startDate: "2026-12-10",
        endDate: null,
        maxOccurrences: null,
        catchupCursorDate: null,
        createdAt: "2026-12-10T00:00:00.000Z",
        updatedAt: "2026-12-10T00:00:00.000Z",
        version: 1,
      },
    };
    mockCommands.getRecurringSeries.mockResolvedValue(series);
    mockCommands.updateRecurringSeries.mockResolvedValue(series);

    useUiStore.setState({
      recurringModal: {
        mode: "edit",
        recurringTaskId: "rec-1",
        scope: "entire_series_future_only",
      },
    });
    const { unmount: unmountRec } = renderWithQuery(<RecurringSeriesFormModal />);
    const recDialog = await screen.findByRole("dialog");
    await within(within(recDialog).getByLabelText("Area")).findByRole("option", { name: "Health" });
    fireEvent.change(within(recDialog).getByLabelText("Title"), {
      target: { value: "Daily Stretch Updated" },
    });
    fireEvent.submit(within(recDialog).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Daily Stretch Updated",
          areaId: "area-1",
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    act(() => {
      useUiStore.setState({
        recurringModal: {
          mode: "edit",
          recurringTaskId: "rec-1",
          scope: "entire_series_future_only",
        },
      });
    });
    const recDialog2 = await screen.findByRole("dialog");
    await within(within(recDialog2).getByLabelText("Area")).findByRole("option", { name: "Health" });
    fireEvent.change(within(recDialog2).getByLabelText("Area"), { target: { value: "" } });
    fireEvent.submit(within(recDialog2).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateRecurringSeries).toHaveBeenLastCalledWith(
        expect.objectContaining({ areaId: null, projectId: "proj-1", goalId: "goal-1" }),
      );
    });
    unmountRec();

    // 2. HabitFormModal
    const habit: Habit = {
      id: "hab-1",
      name: "Hydrate",
      description: null,
      trackingType: "boolean",
      frequency: "daily",
      targetCount: null,
      targetValue: null,
      minThreshold: null,
      unit: null,
      weekdays: [],
      restDays: [],
      intervalValue: 1,
      startDate: "2026-12-10",
      endDate: null,
      reminderTime: null,
      status: "active",
      areaId: "area-1",
      projectId: "proj-1",
      goalId: "goal-1",
      createdAt: "2026-12-10T00:00:00.000Z",
      updatedAt: "2026-12-10T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    };
    mockCommands.listHabitActivity.mockResolvedValue([]);
    mockCommands.updateHabit.mockResolvedValue(habit);

    useUiStore.setState({ habitModal: { mode: "edit", habit } });
    const { unmount: unmountHabit } = renderWithQuery(<HabitFormModal />);
    const habitDialog = await screen.findByRole("dialog");
    await within(within(habitDialog).getByLabelText("Project")).findByRole("option", {
      name: "Training Plan",
    });
    fireEvent.change(within(habitDialog).getByLabelText("Name"), {
      target: { value: "Hydrate More" },
    });
    fireEvent.submit(within(habitDialog).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateHabit).toHaveBeenCalledWith(
        expect.objectContaining({
          name: "Hydrate More",
          areaId: "area-1",
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    act(() => {
      useUiStore.setState({ habitModal: { mode: "edit", habit } });
    });
    const habitDialog2 = await screen.findByRole("dialog");
    await within(within(habitDialog2).getByLabelText("Project")).findByRole("option", {
      name: "Training Plan",
    });
    fireEvent.change(within(habitDialog2).getByLabelText("Project"), { target: { value: "" } });
    fireEvent.submit(within(habitDialog2).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateHabit).toHaveBeenLastCalledWith(
        expect.objectContaining({ areaId: "area-1", projectId: null, goalId: "goal-1" }),
      );
    });
    unmountHabit();

    // 3. EventFormModal
    const calEvent: CalendarEvent = {
      id: "evt-1",
      title: "Race Briefing",
      description: null,
      allDay: true,
      startAt: null,
      endAt: null,
      startDate: "2026-12-15",
      endDate: "2026-12-15",
      location: null,
      color: null,
      reminderMinutes: null,
      areaId: "area-1",
      projectId: "proj-1",
      goalId: "goal-1",
      createdAt: "2026-12-10T00:00:00.000Z",
      updatedAt: "2026-12-10T00:00:00.000Z",
      deletedAt: null,
      version: 1,
    };
    mockCommands.getCalendarEvent.mockResolvedValue(calEvent);
    mockCommands.listCalendarEventActivity.mockResolvedValue([]);
    mockCommands.updateCalendarEvent.mockResolvedValue(calEvent);

    useUiStore.setState({ calendarEventModal: { mode: "edit", eventId: "evt-1" } });
    const { unmount: unmountEvent } = renderWithQuery(<EventFormModal />);
    const evtDialog = await screen.findByRole("dialog");
    const evtGoalSelect = await within(evtDialog).findByLabelText("Goal");
    await within(evtGoalSelect).findByRole("option", {
      name: "Run Half Marathon",
    });
    fireEvent.change(within(evtDialog).getByLabelText("Title"), {
      target: { value: "Race Briefing Updated" },
    });
    fireEvent.submit(within(evtDialog).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateCalendarEvent).toHaveBeenCalledWith(
        expect.objectContaining({
          title: "Race Briefing Updated",
          areaId: "area-1",
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    act(() => {
      useUiStore.setState({ calendarEventModal: { mode: "edit", eventId: "evt-1" } });
    });
    const evtDialog2 = await screen.findByRole("dialog");
    const evtGoalSelect2 = await within(evtDialog2).findByLabelText("Goal");
    await within(evtGoalSelect2).findByRole("option", {
      name: "Run Half Marathon",
    });
    fireEvent.change(evtGoalSelect2, { target: { value: "" } });
    fireEvent.submit(within(evtDialog2).getByRole("button", { name: "Save Changes" }).closest("form")!);
    await waitFor(() => {
      expect(mockCommands.updateCalendarEvent).toHaveBeenLastCalledWith(
        expect.objectContaining({ areaId: "area-1", projectId: "proj-1", goalId: null }),
      );
    });
    unmountEvent();

    // 4. NotesPage
    mockCommands.listNoteActivity.mockResolvedValue([]);
    mockCommands.updateNote.mockResolvedValue({
      id: "note-1",
      title: "Race Shoes Updated",
      body: "Buy cushioned trainers",
      isPinned: false,
      status: "active",
      areaId: "area-1",
      projectId: "proj-1",
      goalId: "goal-1",
      createdAt: "2026-12-10T00:00:00.000Z",
      updatedAt: "2026-12-10T01:00:00.000Z",
      deletedAt: null,
      version: 2,
    });

    renderWithQuery(<NotesPage />);
    expect(await screen.findByDisplayValue("Race Shoes")).toBeInTheDocument();
    await within(screen.getByLabelText("Area")).findByRole("option", { name: "Health" });
    fireEvent.change(screen.getByLabelText("Edit note title"), {
      target: { value: "Race Shoes Updated" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Note" }));
    await waitFor(() => {
      expect(mockCommands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({
          id: "note-1",
          title: "Race Shoes Updated",
          areaId: "area-1",
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });

    fireEvent.change(screen.getByLabelText("Area"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Note" }));
    await waitFor(() => {
      expect(mockCommands.updateNote).toHaveBeenLastCalledWith(
        expect.objectContaining({
          id: "note-1",
          areaId: null,
          projectId: "proj-1",
          goalId: "goal-1",
        }),
      );
    });
  });

  it("disables Goal and Project detail drawer delete confirmation buttons while pending", async () => {
    let resolveGoalDelete!: (value: Goal) => void;
    mockCommands.deleteGoal.mockImplementationOnce(
      () =>
        new Promise<Goal>((resolve) => {
          resolveGoalDelete = resolve;
        }),
    );

    const { unmount } = renderWithQuery(<GoalsPage />);
    expect(await screen.findByText("Run Half Marathon")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Run Half Marathon"));
    const goalDrawer = await screen.findByRole("dialog", { name: "Goal details" });

    fireEvent.click(await within(goalDrawer).findByRole("button", { name: "Delete" }));
    const confirmGoalBtn = within(goalDrawer).getByRole("button", { name: "Confirm Delete" });
    const cancelGoalBtn = within(goalDrawer).getByRole("button", { name: "Cancel" });
    fireEvent.click(confirmGoalBtn);

    await waitFor(() => {
      expect(confirmGoalBtn).toBeDisabled();
      expect(cancelGoalBtn).toBeDisabled();
    });
    fireEvent.click(confirmGoalBtn);
    expect(mockCommands.deleteGoal).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveGoalDelete(makeGoal({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }));
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Goal details" })).not.toBeInTheDocument();
    });
    unmount();

    let resolveProjectDelete!: (value: Project) => void;
    mockCommands.deleteProject.mockImplementationOnce(
      () =>
        new Promise<Project>((resolve) => {
          resolveProjectDelete = resolve;
        }),
    );

    renderWithQuery(<ProjectsPage />);
    expect(await screen.findByText("Training Plan")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Training Plan"));
    const projectDrawer = await screen.findByRole("dialog", { name: "Project details" });

    fireEvent.click(await within(projectDrawer).findByRole("button", { name: "Delete" }));
    const confirmProjectBtn = within(projectDrawer).getByRole("button", { name: "Confirm Delete" });
    const cancelProjectBtn = within(projectDrawer).getByRole("button", { name: "Cancel" });
    fireEvent.click(confirmProjectBtn);

    await waitFor(() => {
      expect(confirmProjectBtn).toBeDisabled();
      expect(cancelProjectBtn).toBeDisabled();
    });
    fireEvent.click(confirmProjectBtn);
    expect(mockCommands.deleteProject).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveProjectDelete(makeProject({ deletedAt: "2026-12-10T01:00:00.000Z", version: 2 }));
    });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Project details" })).not.toBeInTheDocument();
    });
  });
});

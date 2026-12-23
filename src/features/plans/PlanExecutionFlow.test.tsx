import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ActiveTimerView,
  AppSettings,
  Plan,
  PlanDay,
  PlanDaySession,
  PlanEnrollment,
  PlanEnrollmentSummary,
  PlanSessionDetail,
  PlanWithCurriculum,
  TaskExecution,
} from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { GlobalTimerBar } from "../timer/GlobalTimerBar";
import { SwitchTimerModal } from "../timer/SwitchTimerModal";
import { TaskTimeLogsDrawer } from "../timer/TaskTimeLogsDrawer";
import { ActivePlanSessionsSection } from "./ActivePlanSessionsSection";
import { PlanDetailDrawer } from "./PlanDetailDrawer";
import { PlanSessionPanel } from "./PlanSessionPanel";
import { PlansPage } from "./PlansPage";

const mockCommands = vi.hoisted(() => ({
  getSettings: vi.fn(),
  getLogicalToday: vi.fn(),
  getActiveTimer: vi.fn(),
  startTimer: vi.fn(),
  stopActiveTimer: vi.fn(),
  switchTimer: vi.fn(),
  getTaskTimeSummary: vi.fn(),
  getTask: vi.fn(),
  listAreas: vi.fn(),
  listProjects: vi.fn(),
  listGoals: vi.fn(),
  listPlans: vi.fn(),
  getPlanWithCurriculum: vi.fn(),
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
  listPlanActivity: vi.fn(),
}));

vi.mock("../../lib/bindings", () => ({
  commands: mockCommands,
}));

const baseSettings: AppSettings = {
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
  createdAt: "2026-12-10T00:00:00.000Z",
  updatedAt: "2026-12-10T00:00:00.000Z",
  version: 1,
};

function makePlan(overrides: Partial<Plan> = {}): Plan {
  return {
    id: "plan-1",
    areaId: null,
    projectId: null,
    goalId: null,
    title: "Rust Track",
    description: "Learn systems programming",
    status: "ready",
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeDay(dayNumber: number, title: string): PlanDay {
  return {
    id: `day-${dayNumber}`,
    planId: "plan-1",
    dayNumber,
    phaseTitle: dayNumber === 1 ? "Foundations" : "Concurrency",
    phaseOrder: dayNumber === 1 ? 0 : 1,
    title,
    description: null,
    createdAt: "2026-12-10T00:00:00.000Z",
    updatedAt: "2026-12-10T00:00:00.000Z",
    deletedAt: null,
    version: 1,
  };
}

function makeCurriculum(): PlanWithCurriculum {
  return {
    plan: makePlan(),
    days: [
      { day: makeDay(1, "Ownership"), tasks: [] },
      { day: makeDay(2, "Lifetimes"), tasks: [] },
      { day: makeDay(3, "Async"), tasks: [] },
    ],
  };
}

function makeEnrollment(overrides: Partial<PlanEnrollment> = {}): PlanEnrollment {
  return {
    id: "enr-1",
    planId: "plan-1",
    status: "active",
    currentDayNumber: 1,
    startedAt: "2026-12-10T08:00:00.000Z",
    pausedAt: null,
    completedAt: null,
    abandonedAt: null,
    createdAt: "2026-12-10T08:00:00.000Z",
    updatedAt: "2026-12-10T08:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeSession(overrides: Partial<PlanDaySession> = {}): PlanDaySession {
  return {
    id: "sess-1",
    planId: "plan-1",
    enrollmentId: "enr-1",
    planDayId: "day-1",
    dayNumber: 1,
    sessionKind: "progression",
    status: "active",
    openedDate: "2026-12-10",
    snapshotPlanTitle: "Rust Track",
    snapshotDayTitle: "Ownership",
    snapshotPhaseTitle: "Foundations",
    snapshotPhaseOrder: 0,
    notes: null,
    closedAt: null,
    createdAt: "2026-12-10T09:00:00.000Z",
    updatedAt: "2026-12-10T09:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makePlanTask(overrides: Partial<TaskExecution> = {}): TaskExecution {
  return {
    id: "task-p1",
    source: "plan",
    title: "Read Chapter 4",
    description: "Ownership and borrowing",
    status: "todo",
    priority: "medium",
    scheduledDate: "2026-12-10",
    originalDate: "2026-12-10",
    plannedStart: null,
    plannedEnd: null,
    estimatedMinutes: 30,
    notes: null,
    rolloverPolicy: "never",
    sortOrder: 0,
    completedAt: null,
    cancelledAt: null,
    recurringTaskId: null,
    planTaskId: "pt-1",
    planDaySessionId: "sess-1",
    areaId: null,
    projectId: null,
    goalId: null,
    snapshotPlanName: "Rust Track",
    snapshotDayNumber: 1,
    snapshotPhaseTitle: "Foundations",
    createdAt: "2026-12-10T09:00:00.000Z",
    updatedAt: "2026-12-10T09:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

function makeSessionDetail(overrides: Partial<PlanSessionDetail> = {}): PlanSessionDetail {
  return {
    session: makeSession(),
    enrollment: makeEnrollment(),
    tasks: [
      {
        task: makePlanTask(),
        totalTimeSeconds: 0,
        hasActiveTimer: false,
        resources: [
          {
            id: "res-1",
            taskExecutionId: "task-p1",
            sourceResourceId: "src-res-1",
            resourceType: "link",
            title: "Rust Book Ch 4 (Snapshot)",
            url: "https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html",
            notes: "Focus on move semantics",
            sortOrder: 0,
            createdAt: "2026-12-10T09:00:00.000Z",
          },
        ],
      },
    ],
    ...overrides,
  };
}

function renderWithClient(ui: React.ReactElement) {
  const client = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  });
  return render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
}

describe("M8 Phase 4 — Plan Execution Flow", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      editingPlanId: null,
      planModal: null,
      planDetailId: null,
      planSessionId: null,
      pendingTimerSwitchTarget: null,
      timeLogsTaskId: null,
    });
    mockCommands.getSettings.mockResolvedValue(baseSettings);
    mockCommands.getLogicalToday.mockResolvedValue("2026-12-10");
    mockCommands.getActiveTimer.mockResolvedValue(null);
    mockCommands.listAreas.mockResolvedValue([]);
    mockCommands.listProjects.mockResolvedValue([]);
    mockCommands.listGoals.mockResolvedValue([]);
    mockCommands.listPlans.mockResolvedValue([makePlan()]);
    mockCommands.getPlanWithCurriculum.mockResolvedValue(makeCurriculum());
    mockCommands.listPlanEnrollments.mockResolvedValue([]);
    mockCommands.listEnrollmentSessions.mockResolvedValue([]);
    mockCommands.listActivePlanSessions.mockResolvedValue([]);
    mockCommands.listPlanActivity.mockResolvedValue([]);
  });

  it("enrolls, starts Day 1 session, opens PlanSessionDrawer, and inspects closed historical snapshots", async () => {
    const user = userEvent.setup();
    const enr = makeEnrollment();
    const detail = makeSessionDetail();

    mockCommands.enrollInPlan.mockResolvedValue(enr);
    mockCommands.startPlanDaySession.mockResolvedValue(detail);
    mockCommands.getPlanSessionDetail.mockResolvedValue(detail);

    // After enrolling, listPlanEnrollments returns the active enrollment; after starting session, includes activeSessionId
    let enrolled = false;
    let sessionStarted = false;
    mockCommands.enrollInPlan.mockImplementation(async () => {
      enrolled = true;
      return enr;
    });
    mockCommands.startPlanDaySession.mockImplementation(async () => {
      sessionStarted = true;
      return detail;
    });
    mockCommands.listPlanEnrollments.mockImplementation(async () => {
      if (!enrolled) return [];
      const summary: PlanEnrollmentSummary = {
        enrollment: enr,
        planTitle: "Rust Track",
        planStatus: "ready",
        totalDays: 3,
        activeSession: sessionStarted ? detail.session : null,
      };
      return [summary];
    });
    mockCommands.listEnrollmentSessions.mockImplementation(async () =>
      sessionStarted ? [detail.session] : [],
    );

    const { container } = renderWithClient(<PlansPage />);

    await user.click(await screen.findByRole("button", { name: "Manage Rust Track" }));
    const drawer = await screen.findByRole("dialog", { name: "Plan details" });
    expect(container).not.toContainElement(drawer);

    await user.click(within(drawer).getByRole("button", { name: "Enroll in Plan" }));
    await waitFor(() => expect(mockCommands.enrollInPlan).toHaveBeenCalledWith("plan-1"));

    await user.click(await within(drawer).findByRole("button", { name: "Start Day 1" }));
    await waitFor(() =>
      expect(mockCommands.startPlanDaySession).toHaveBeenCalledWith("enr-1", 1),
    );

    const sessionDrawer = await screen.findByRole("dialog", { name: "Plan session details" });
    expect(container).not.toContainElement(sessionDrawer);
    expect(within(sessionDrawer).getByText("Read Chapter 4")).toBeInTheDocument();
    expect(within(sessionDrawer).getByText("Foundations")).toBeInTheDocument();

    // Expand snapshot resources
    await user.click(within(sessionDrawer).getByRole("button", { name: /Resources \(1\)/i }));
    expect(within(sessionDrawer).getByText("Rust Book Ch 4 (Snapshot)")).toBeInTheDocument();
    expect(within(sessionDrawer).getByText("Focus on move semantics")).toBeInTheDocument();
  });

  it("supports Pause, Resume, Jump Forward confirmation, Revisit, Repeat, Complete and Abandon confirmations", async () => {
    const user = userEvent.setup();
    const closedDay2Session = makeSession({
      id: "sess-closed-2",
      dayNumber: 2,
      status: "closed",
      snapshotDayTitle: "Lifetimes",
      closedAt: "2026-12-10T11:00:00.000Z",
    });

    let currentEnr = makeEnrollment({ currentDayNumber: 2, version: 2 });
    mockCommands.listPlanEnrollments.mockImplementation(async () => [
      {
        enrollment: currentEnr,
        planTitle: "Rust Track",
        planStatus: "ready",
        totalDays: 3,
        activeSession: null,
      },
    ]);
    mockCommands.listEnrollmentSessions.mockResolvedValue([closedDay2Session]);
    mockCommands.pauseEnrollment.mockImplementation(async () => {
      currentEnr = { ...currentEnr, status: "paused", version: currentEnr.version + 1 };
      return currentEnr;
    });
    mockCommands.resumeEnrollment.mockImplementation(async () => {
      currentEnr = { ...currentEnr, status: "active", version: currentEnr.version + 1 };
      return currentEnr;
    });
    mockCommands.jumpToPlanDay.mockResolvedValue(
      makeSessionDetail({ session: makeSession({ id: "sess-jump", dayNumber: 3 }) }),
    );
    mockCommands.revisitPlanDay.mockResolvedValue(
      makeSessionDetail({
        session: makeSession({ id: "sess-revisit", dayNumber: 1, sessionKind: "revisit" }),
      }),
    );
    mockCommands.repeatCurrentDay.mockResolvedValue(
      makeSessionDetail({
        session: makeSession({ id: "sess-repeat", dayNumber: 2, sessionKind: "revisit" }),
      }),
    );
    mockCommands.completeEnrollment.mockImplementation(async () => {
      currentEnr = { ...currentEnr, status: "completed", version: currentEnr.version + 1 };
      return currentEnr;
    });
    mockCommands.abandonEnrollment.mockImplementation(async () => {
      currentEnr = { ...currentEnr, status: "abandoned", version: currentEnr.version + 1 };
      return currentEnr;
    });
    mockCommands.getPlanSessionDetail.mockResolvedValue(
      makeSessionDetail({
        session: closedDay2Session,
      }),
    );

    renderWithClient(<PlansPage />);
    await user.click(await screen.findByRole("button", { name: "Manage Rust Track" }));
    const drawer = await screen.findByRole("dialog", { name: "Plan details" });

    // Pause -> Resume
    await user.click(within(drawer).getByRole("button", { name: "Pause" }));
    await waitFor(() => expect(mockCommands.pauseEnrollment).toHaveBeenCalledWith("enr-1", 2));
    await user.click(await within(drawer).findByRole("button", { name: "Resume" }));
    await waitFor(() => expect(mockCommands.resumeEnrollment).toHaveBeenCalledWith("enr-1", 3));

    // Jump Forward confirmation
    await user.click(await within(drawer).findByRole("button", { name: "Jump Forward" }));
    expect(within(drawer).getByText("Jump forward to a later day?")).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Confirm Jump" }));
    await waitFor(() =>
      expect(mockCommands.jumpToPlanDay).toHaveBeenCalledWith({
        enrollmentId: "enr-1",
        expectedVersion: 4,
        targetDayNumber: 3,
      }),
    );

    // Close the opened session drawer before continuing in PlanDetailDrawer
    await user.click(await screen.findByRole("button", { name: "Close session details" }));

    // Revisit Earlier Day
    await user.click(within(drawer).getByRole("button", { name: "Revisit Earlier Day" }));
    await user.click(within(drawer).getByRole("button", { name: "Start Revisit" }));
    await waitFor(() =>
      expect(mockCommands.revisitPlanDay).toHaveBeenCalledWith({
        enrollmentId: "enr-1",
        expectedVersion: 4,
        targetDayNumber: 1,
      }),
    );
    await user.click(await screen.findByRole("button", { name: "Close session details" }));

    // Repeat Current Day
    await user.click(within(drawer).getByRole("button", { name: "Repeat Day 2" }));
    await waitFor(() => expect(mockCommands.repeatCurrentDay).toHaveBeenCalledWith("enr-1", 4));
    await user.click(await screen.findByRole("button", { name: "Close session details" }));

    // Inspect historical closed session
    await user.click(within(drawer).getByRole("button", { name: "Inspect Session" }));
    const histDrawer = await screen.findByRole("dialog", { name: "Plan session details" });
    expect(within(histDrawer).getByText("closed")).toBeInTheDocument();
    await user.click(within(histDrawer).getByRole("button", { name: "Close session details" }));

    // Abandon confirmation
    await user.click(within(drawer).getByRole("button", { name: "Abandon" }));
    expect(within(drawer).getByText("Abandon this enrollment?")).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Cancel" }));

    // Complete Plan confirmation
    await user.click(within(drawer).getByRole("button", { name: "Complete Plan" }));
    expect(within(drawer).getByText("Complete this enrollment?")).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Confirm Complete" }));
    await waitFor(() =>
      expect(mockCommands.completeEnrollment).toHaveBeenCalledWith("enr-1", 4),
    );
  });

  it("handles PlanSessionPanel task status, timer switch modal, and close session cancelUnfinished default false vs true", async () => {
    const user = userEvent.setup();
    const detail = makeSessionDetail();
    const activeTimerOtherTask: ActiveTimerView = {
      timeLog: {
        id: "tl-other",
        taskExecutionId: "other-task",
        entryType: "timer",
        startAt: "2026-12-10T08:50:00.000Z",
        endAt: null,
        durationSeconds: null,
        note: null,
        createdAt: "2026-12-10T08:50:00.000Z",
        updatedAt: "2026-12-10T08:50:00.000Z",
        deletedAt: null,
        version: 1,
      },
      taskTitle: "Other Task",
      taskSource: "manual",
      taskStatus: "in_progress",
      serverNowUtc: "2026-12-10T09:00:00.000Z",
      accumulatedClosedSeconds: 0,
    };

    mockCommands.getActiveTimer.mockResolvedValue(activeTimerOtherTask);
    mockCommands.setPlanTaskStatus.mockResolvedValue(makePlanTask({ status: "done", version: 2 }));
    mockCommands.closePlanDaySession.mockResolvedValue(
      makeSessionDetail({ session: makeSession({ status: "closed" }) }),
    );

    renderWithClient(<PlanSessionPanel detail={detail} />);
    await waitFor(() => expect(mockCommands.getActiveTimer).toHaveBeenCalled());

    // Task completion uses setPlanTaskStatus
    await user.click(screen.getByRole("button", { name: "Complete Read Chapter 4" }));
    await waitFor(() =>
      expect(mockCommands.setPlanTaskStatus).toHaveBeenCalledWith("task-p1", "done"),
    );

    // Timer switch prompt when another timer is active
    await user.click(screen.getByRole("button", { name: "Start timer for Read Chapter 4" }));
    expect(useUiStore.getState().pendingTimerSwitchTarget).toEqual({
      taskId: "task-p1",
      title: "Read Chapter 4",
    });

    // Close Session defaults cancelUnfinished to false
    await user.click(screen.getByRole("button", { name: "Close Session" }));
    const cancelCheckbox = screen.getByRole("checkbox", {
      name: /Cancel remaining unfinished tasks/i,
    });
    expect(cancelCheckbox).not.toBeChecked();
    await user.click(cancelCheckbox);
    expect(cancelCheckbox).toBeChecked();

    await user.click(screen.getByRole("button", { name: "Confirm Close" }));
    await waitFor(() =>
      expect(mockCommands.closePlanDaySession).toHaveBeenCalledWith({
        sessionId: "sess-1",
        expectedVersion: 1,
        cancelUnfinished: true,
        notes: null,
      }),
    );
  });

  it("renders closed-session tasks and time logs as strictly read-only", async () => {
    const user = userEvent.setup();
    const closedTask = makePlanTask({ status: "todo" });
    const closedDetail = makeSessionDetail({
      session: makeSession({ status: "closed", closedAt: "2026-12-10T11:00:00.000Z" }),
      tasks: [
        {
          task: closedTask,
          totalTimeSeconds: 900,
          hasActiveTimer: false,
          resources: [],
        },
      ],
    });
    mockCommands.getTask.mockResolvedValue(closedTask);
    mockCommands.getPlanSessionDetail.mockResolvedValue(closedDetail);
    mockCommands.getTaskTimeSummary.mockResolvedValue({
      taskExecutionId: closedTask.id,
      accumulatedClosedSeconds: 900,
      activeTimer: null,
      logs: [
        {
          id: "ml-1",
          taskExecutionId: closedTask.id,
          entryType: "manual",
          startAt: "2026-12-10T09:00:00.000Z",
          endAt: "2026-12-10T09:15:00.000Z",
          durationSeconds: 900,
          note: "Historical manual entry",
          createdAt: "2026-12-10T09:15:00.000Z",
          updatedAt: "2026-12-10T09:15:00.000Z",
          deletedAt: null,
          version: 1,
        },
      ],
    });

    renderWithClient(
      <>
        <PlanSessionPanel detail={closedDetail} />
        <TaskTimeLogsDrawer />
      </>,
    );

    expect(screen.queryByRole("button", { name: "Complete Read Chapter 4" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel Read Chapter 4" })).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Start timer for Read Chapter 4" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Time logs for Read Chapter 4" }));
    const logsDrawer = await screen.findByRole("dialog");
    expect(
      await within(logsDrawer).findByText(
        "This task belongs to a closed plan session. Historical time logs are read-only.",
      ),
    ).toBeInTheDocument();
    expect(within(logsDrawer).getByText("Historical manual entry")).toBeInTheDocument();
    expect(within(logsDrawer).queryByText("Add Manual Time Entry")).not.toBeInTheDocument();
    expect(within(logsDrawer).queryByRole("button", { name: "Edit time log ml-1" })).not.toBeInTheDocument();
    expect(
      within(logsDrawer).queryByRole("button", { name: "Delete time log ml-1" }),
    ).not.toBeInTheDocument();
  });

  it("hides Enroll in Plan for draft, archived, and 0-day plans, and shows it for ready plans with days", async () => {
    useUiStore.setState({ planDetailId: "plan-1" });

    // 1. Draft plan
    mockCommands.getPlanWithCurriculum.mockResolvedValueOnce({
      plan: makePlan({ status: "draft" }),
      days: [{ day: makeDay(1, "Ownership"), tasks: [] }],
    });
    const { rerender } = renderWithClient(<PlanDetailDrawer />);
    expect(
      await screen.findByText("Mark this plan as Ready before enrolling."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Enroll in Plan" })).not.toBeInTheDocument();

    // 2. Archived plan
    useUiStore.setState({ planDetailId: "plan-2" });
    mockCommands.getPlanWithCurriculum.mockResolvedValueOnce({
      plan: makePlan({ id: "plan-2", status: "archived" }),
      days: [{ day: makeDay(1, "Ownership"), tasks: [] }],
    });
    rerender(
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <PlanDetailDrawer />
      </QueryClientProvider>,
    );
    expect(
      await screen.findByText("Archived plans cannot start new enrollments."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Enroll in Plan" })).not.toBeInTheDocument();

    // 3. Ready plan with 0 days
    useUiStore.setState({ planDetailId: "plan-3" });
    mockCommands.getPlanWithCurriculum.mockResolvedValueOnce({
      plan: makePlan({ id: "plan-3", status: "ready" }),
      days: [],
    });
    rerender(
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <PlanDetailDrawer />
      </QueryClientProvider>,
    );
    expect(
      await screen.findByText("Add at least one curriculum day before enrolling."),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Enroll in Plan" })).not.toBeInTheDocument();

    // 4. Ready plan with active days
    useUiStore.setState({ planDetailId: "plan-4" });
    mockCommands.getPlanWithCurriculum.mockResolvedValueOnce({
      plan: makePlan({ id: "plan-4", status: "ready" }),
      days: [{ day: makeDay(1, "Ownership"), tasks: [] }],
    });
    rerender(
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <PlanDetailDrawer />
      </QueryClientProvider>,
    );
    expect(await screen.findByRole("button", { name: "Enroll in Plan" })).toBeInTheDocument();
  });

  it("refreshes active plan-session timer state across start, global stop, panel stop, and switch", async () => {
    const user = userEvent.setup();
    let activeTimer: ActiveTimerView | null = null;
    const makeRunningTimer = (taskExecutionId: string, taskTitle: string): ActiveTimerView => ({
      timeLog: {
        id: "tl-run",
        taskExecutionId,
        entryType: "timer",
        startAt: "2026-12-10T09:00:00.000Z",
        endAt: null,
        durationSeconds: null,
        note: null,
        createdAt: "2026-12-10T09:00:00.000Z",
        updatedAt: "2026-12-10T09:00:00.000Z",
        deletedAt: null,
        version: 1,
      },
      taskTitle,
      taskSource: taskExecutionId === "task-p1" ? "plan" : "manual",
      taskStatus: "in_progress",
      serverNowUtc: "2026-12-10T09:00:05.000Z",
      accumulatedClosedSeconds: 0,
    });

    mockCommands.getActiveTimer.mockImplementation(async () => activeTimer);
    mockCommands.listActivePlanSessions.mockImplementation(async () => [
      makeSessionDetail({
        tasks: [
          {
            task: makePlanTask(),
            totalTimeSeconds: 0,
            hasActiveTimer: activeTimer?.timeLog.taskExecutionId === "task-p1",
            resources: [],
          },
        ],
      }),
    ]);
    mockCommands.startTimer.mockImplementation(async (taskExecutionId: string) => {
      activeTimer = makeRunningTimer(taskExecutionId, "Read Chapter 4");
      return { activeTimer, taskStatusChanged: true };
    });
    mockCommands.stopActiveTimer.mockImplementation(async () => {
      const stopped = activeTimer?.timeLog ?? null;
      activeTimer = null;
      return stopped;
    });
    mockCommands.switchTimer.mockImplementation(async (targetId: string) => {
      activeTimer = makeRunningTimer(
        targetId,
        targetId === "task-p1" ? "Read Chapter 4" : "Manual Task",
      );
      return { stoppedLog: null, started: { activeTimer, taskStatusChanged: true } };
    });

    renderWithClient(
      <>
        <GlobalTimerBar />
        <ActivePlanSessionsSection />
        <SwitchTimerModal />
      </>,
    );

    // 1. Start plan timer -> session shows Stop
    const startBtn = await screen.findByRole("button", { name: "Start timer for Read Chapter 4" });
    await user.click(startBtn);
    expect(
      await screen.findByRole("button", { name: "Stop timer for Read Chapter 4" }),
    ).toBeInTheDocument();

    // 2. Stop via GlobalTimerBar -> session panel updates back to Start Timer
    await user.click(screen.getByRole("button", { name: "Stop active focus timer" }));
    expect(
      await screen.findByRole("button", { name: "Start timer for Read Chapter 4" }),
    ).toBeInTheDocument();

    // 3. Start again & stop via PlanSessionPanel -> global bar and session both clear
    await user.click(screen.getByRole("button", { name: "Start timer for Read Chapter 4" }));
    await user.click(await screen.findByRole("button", { name: "Stop timer for Read Chapter 4" }));
    expect(
      await screen.findByRole("button", { name: "Start timer for Read Chapter 4" }),
    ).toBeInTheDocument();

    // 4. Switch from another task TO plan task via SwitchTimerModal -> session updates to Stop
    activeTimer = makeRunningTimer("manual-other", "Manual Task");
    useUiStore.getState().openTimerSwitchModal({ taskId: "task-p1", title: "Read Chapter 4" });
    const switchDialog = await screen.findByRole("dialog", { name: "Switch focus timer?" });
    await user.click(within(switchDialog).getByRole("button", { name: "Switch Timer" }));
    expect(
      await screen.findByRole("button", { name: "Stop timer for Read Chapter 4" }),
    ).toBeInTheDocument();
  });
});

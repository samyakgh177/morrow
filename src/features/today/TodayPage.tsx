import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { RefreshCw, Sun } from "lucide-react";
import {
  AlertBanner,
  Badge,
  Button,
  EmptyState,
  LoadingState,
  PageHeader,
} from "../../components/ui";
import { commands, type TaskExecution } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { PendingMissedPanel } from "../recurrence/PendingMissedPanel";
import { TodayHabitsSection } from "../habits/TodayHabitsSection";
import { ActivePlanSessionsSection } from "../plans/ActivePlanSessionsSection";
import { PlanSessionDrawer } from "../plans/PlanSessionDrawer";
import { useActivePlanSessionsQuery } from "../plans/plan-queries";
import { usePendingMissedPromptsQuery } from "../recurrence/recurrence-queries";
import { useManualRolloverTrigger } from "../rollover/useRolloverLifecycle";
import { PendingRolloverPanel } from "../tasks/PendingRolloverPanel";
import { TaskCreateForm } from "../tasks/TaskCreateForm";
import { TaskRow } from "../tasks/TaskRow";
import {
  useLogicalTodayQuery,
  usePendingRolloverQuery,
  useTasksQuery,
} from "../tasks/task-queries";

function filterVisibleTasks(
  tasks: TaskExecution[],
  showCompleted: boolean,
  showCancelled: boolean,
): TaskExecution[] {
  return tasks.filter((t) => {
    if (!showCompleted && t.status === "done") return false;
    if (!showCancelled && t.status === "cancelled") return false;
    return true;
  });
}

function groupPlanTasks(planTasks: TaskExecution[]): Array<{ label: string; tasks: TaskExecution[] }> {
  const groups = new Map<string, TaskExecution[]>();
  for (const task of planTasks) {
    const planName = task.snapshotPlanName ?? "Learning Plan";
    const daySuffix = task.snapshotDayNumber ? ` · Day ${task.snapshotDayNumber}` : "";
    const phaseSuffix = task.snapshotPhaseTitle ? ` (${task.snapshotPhaseTitle})` : "";
    const label = `${planName}${daySuffix}${phaseSuffix}`;
    const bucket = groups.get(label) ?? [];
    bucket.push(task);
    groups.set(label, bucket);
  }
  return Array.from(groups.entries()).map(([label, tasks]) => ({ label, tasks }));
}

export function TodayPage() {
  const { runRollover, isRunning: isRolloverRunning, error: rolloverError } =
    useManualRolloverTrigger();

  useEffect(() => {
    void runRollover(false);
  }, [runRollover]);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const {
    data: logicalToday,
    isLoading: isTodayLoading,
    error: todayError,
  } = useLogicalTodayQuery();

  const {
    data: allTasks,
    isLoading: isTasksLoading,
    error: tasksError,
  } = useTasksQuery({});

  const {
    data: pendingAsks = [],
    error: pendingError,
  } = usePendingRolloverQuery();

  const { data: pendingMissedPrompts = [] } = usePendingMissedPromptsQuery();
  const { data: activePlanSessions = [] } = useActivePlanSessionsQuery();

  if (isTodayLoading || isTasksLoading) {
    return (
      <div className="mx-auto max-w-4xl">
        <LoadingState label="Loading Today…" />
      </div>
    );
  }

  const loadError = todayError ?? tasksError ?? pendingError;
  if (loadError || !logicalToday) {
    return (
      <div className="mx-auto max-w-4xl">
        <AlertBanner tone="danger">
          {getErrorMessage(loadError, "Failed to load Today view.")}
        </AlertBanner>
      </div>
    );
  }

  const showCompleted = settings?.showCompletedTasks ?? true;
  const showCancelled = settings?.showCancelledTasks ?? false;
  const todayLayout = settings?.todayLayout ?? "timeline";

  const todayAll = (allTasks ?? []).filter((t) => t.scheduledDate === logicalToday);
  const visibleToday = filterVisibleTasks(todayAll, showCompleted, showCancelled);

  const activeSessionIds = new Set(activePlanSessions.map((s) => s.session.id));

  const manualTasks = visibleToday.filter((t) => t.source === "manual");
  const planTasks = visibleToday.filter(
    (t) => t.source === "plan" && !activeSessionIds.has(t.planDaySessionId ?? ""),
  );
  const recurringTasks = visibleToday.filter((t) => t.source === "recurring");

  const timedManualTasks = [...manualTasks]
    .filter((t) => t.plannedStart !== null)
    .sort((a, b) => (a.plannedStart ?? "").localeCompare(b.plannedStart ?? "") || a.sortOrder - b.sortOrder);
  const anytimeManualTasks = [...manualTasks]
    .filter((t) => t.plannedStart === null)
    .sort((a, b) => a.sortOrder - b.sortOrder);

  const completedCount = todayAll.filter((t) => t.status === "done").length;
  const planGroups = groupPlanTasks(planTasks);

  const completionPct =
    todayAll.length > 0 ? Math.round((completedCount / todayAll.length) * 100) : 0;

  return (
    <section className="mx-auto max-w-4xl space-y-6">
      <PageHeader
        title="Today"
        meta={
          <>
            <Badge tone="neutral" className="tabular-nums">
              {logicalToday}
            </Badge>
            {todayAll.length > 0 && (
              <Badge tone={completedCount === todayAll.length ? "success" : "accent"} className="tabular-nums">
                {completedCount}/{todayAll.length} done ({completionPct}%)
              </Badge>
            )}
          </>
        }
        description={
          todayAll.length === 0
            ? "No tasks scheduled for this logical day yet."
            : `${completedCount} of ${todayAll.length} completed · Layout: ${
                todayLayout === "grouped_by_plan" ? "Grouped by plan" : "Timeline"
              }`
        }
        actions={
          <Button
            variant="secondary"
            size="sm"
            disabled={isRolloverRunning}
            onClick={() => void runRollover(true)}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${isRolloverRunning ? "animate-spin" : ""}`} />
            {isRolloverRunning ? "Refreshing…" : "Refresh & Rollover"}
          </Button>
        }
      />

      {todayAll.length > 0 && (
        <div
          aria-hidden="true"
          className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]"
        >
          <div
            className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-[var(--duration-normal)] ease-[var(--ease-standard)]"
            style={{ width: `${completionPct}%` }}
          />
        </div>
      )}

      {rolloverError && <AlertBanner tone="danger">{rolloverError}</AlertBanner>}

      <PendingRolloverPanel pendingAsks={pendingAsks} logicalToday={logicalToday} />

      <PendingMissedPanel prompts={pendingMissedPrompts} />

      <TaskCreateForm
        defaultScheduledDate={logicalToday}
        defaultPriority={settings?.defaultPriority ?? "medium"}
        defaultRolloverPolicy={settings?.defaultRolloverPolicy ?? "carry_forward"}
        placeholder={`Add a task for ${logicalToday}…`}
      />

      {visibleToday.length === 0 ? (
        <div className="space-y-6">
          <EmptyState
            icon={<Sun className="h-4 w-4" />}
            title="Your Today list is clear."
            description="Add a manual task above, or check Upcoming to schedule work from your backlog."
          />
          <ActivePlanSessionsSection />
          <TodayHabitsSection logicalToday={logicalToday} />
        </div>
      ) : todayLayout === "grouped_by_plan" ? (
        <div className="space-y-6">
          <ActivePlanSessionsSection />
          <TodayHabitsSection logicalToday={logicalToday} />
          {planGroups.length > 0 && (
            <section aria-label="Plan tasks" className="space-y-3">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Learning Plans
              </h2>
              {planGroups.map((group) => (
                <div key={group.label} className="space-y-2">
                  <h3 className="text-sm font-medium text-[var(--text-primary)]">{group.label}</h3>
                  <ul className="space-y-2">
                    {group.tasks.map((task) => (
                      <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                    ))}
                  </ul>
                </div>
              ))}
            </section>
          )}

          {manualTasks.length > 0 && (
            <section aria-label="Manual tasks" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Manual Tasks
              </h2>
              <ul className="space-y-2">
                {[...timedManualTasks, ...anytimeManualTasks].map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}

          {recurringTasks.length > 0 && (
            <section aria-label="Recurring tasks" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Recurring Tasks
              </h2>
              <ul className="space-y-2">
                {recurringTasks.map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}
        </div>
      ) : (
        <div className="space-y-6">
          <ActivePlanSessionsSection />
          <TodayHabitsSection logicalToday={logicalToday} />
          {timedManualTasks.length > 0 && (
            <section aria-label="Scheduled timeline" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Scheduled Timeline
              </h2>
              <ul className="space-y-2">
                {timedManualTasks.map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}

          {anytimeManualTasks.length > 0 && (
            <section aria-label="Anytime today" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Anytime Today
              </h2>
              <ul className="space-y-2">
                {anytimeManualTasks.map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}

          {planTasks.length > 0 && (
            <section aria-label="Plan tasks" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Plan Tasks
              </h2>
              <ul className="space-y-2">
                {planTasks.map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}

          {recurringTasks.length > 0 && (
            <section aria-label="Recurring tasks" className="space-y-2">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Recurring Tasks
              </h2>
              <ul className="space-y-2">
                {recurringTasks.map((task) => (
                  <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                ))}
              </ul>
            </section>
          )}
        </div>
      )}
      <PlanSessionDrawer />
    </section>
  );
}

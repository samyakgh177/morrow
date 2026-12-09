import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { RefreshCw, Sun } from "lucide-react";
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
      <div className="mx-auto max-w-3xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Today…
      </div>
    );
  }

  const loadError = todayError ?? tasksError ?? pendingError;
  if (loadError || !logicalToday) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-3xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(loadError, "Failed to load Today view.")}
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

  return (
    <section className="mx-auto max-w-3xl space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <Sun className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Today</h1>
            <span className="rounded-full bg-[var(--bg-muted)] px-2.5 py-0.5 text-xs font-medium text-[var(--text-secondary)]">
              {logicalToday}
            </span>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            {todayAll.length === 0
              ? "No tasks scheduled for this logical day yet."
              : `${completedCount} of ${todayAll.length} completed · Layout: ${
                  todayLayout === "grouped_by_plan" ? "Grouped by plan" : "Timeline"
                }`}
          </p>
        </div>

        <button
          type="button"
          disabled={isRolloverRunning}
          onClick={() => void runRollover(true)}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${isRolloverRunning ? "animate-spin" : ""}`} />
          {isRolloverRunning ? "Refreshing…" : "Refresh & Rollover"}
        </button>
      </header>

      {rolloverError && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-xs text-red-700 dark:text-red-300"
        >
          {rolloverError}
        </div>
      )}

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
          <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center">
            <p className="text-sm font-medium">Your Today list is clear.</p>
            <p className="mt-1 text-xs text-[var(--text-secondary)]">
              Add a manual task above, or check Upcoming to schedule work from your backlog.
            </p>
          </div>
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

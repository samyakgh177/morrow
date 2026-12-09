import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { CalendarClock, Inbox, RefreshCw } from "lucide-react";
import { commands, type TaskExecution } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useManualRolloverTrigger } from "../rollover/useRolloverLifecycle";
import { TaskCreateForm } from "../tasks/TaskCreateForm";
import { TaskRow } from "../tasks/TaskRow";
import { useLogicalTodayQuery, useTasksQuery } from "../tasks/task-queries";

function groupByDate(tasks: TaskExecution[]): Array<{ date: string; tasks: TaskExecution[] }> {
  const groups = new Map<string, TaskExecution[]>();
  for (const task of tasks) {
    if (!task.scheduledDate) continue;
    const bucket = groups.get(task.scheduledDate) ?? [];
    bucket.push(task);
    groups.set(task.scheduledDate, bucket);
  }
  return Array.from(groups.entries())
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([date, items]) => ({
      date,
      tasks: [...items].sort((x, y) => x.sortOrder - y.sortOrder),
    }));
}

export function UpcomingPage() {
  const {
    runRollover,
    isRunning: isLifecycleRunning,
    error: lifecycleError,
  } = useManualRolloverTrigger();

  useEffect(() => {
    void runRollover(false).catch(() => {});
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

  if (isTodayLoading || isTasksLoading) {
    return (
      <div className="mx-auto max-w-3xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Upcoming…
      </div>
    );
  }

  const loadError = todayError ?? tasksError;
  if (loadError || !logicalToday) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-3xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(loadError, "Failed to load Upcoming tasks.")}
      </div>
    );
  }

  const showCompleted = settings?.showCompletedTasks ?? true;
  const showCancelled = settings?.showCancelledTasks ?? false;

  const visibleTasks = (allTasks ?? []).filter((t) => {
    if (!showCompleted && t.status === "done") return false;
    if (!showCancelled && t.status === "cancelled") return false;
    return true;
  });

  const futureTasks = visibleTasks.filter(
    (t) => t.scheduledDate !== null && t.scheduledDate > logicalToday,
  );
  const futureGroups = groupByDate(futureTasks);

  const unscheduledTasks = visibleTasks
    .filter((t) => t.source === "manual" && t.scheduledDate === null)
    .sort((a, b) => a.sortOrder - b.sortOrder);

  return (
    <section className="mx-auto max-w-3xl space-y-8">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <CalendarClock className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Upcoming</h1>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            Future scheduled work after {logicalToday} and your unscheduled manual task backlog.
          </p>
        </div>

        <button
          type="button"
          disabled={isLifecycleRunning}
          onClick={() => void runRollover(true).catch(() => {})}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${isLifecycleRunning ? "animate-spin" : ""}`} />
          {isLifecycleRunning ? "Refreshing…" : "Refresh"}
        </button>
      </header>

      {lifecycleError && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-xs text-red-700 dark:text-red-300"
        >
          {lifecycleError}
        </div>
      )}

      <TaskCreateForm
        defaultScheduledDate=""
        defaultPriority={settings?.defaultPriority ?? "medium"}
        defaultRolloverPolicy={settings?.defaultRolloverPolicy ?? "carry_forward"}
        placeholder="Add a future or unscheduled task…"
      />

      <section aria-label="Future scheduled tasks" className="space-y-4">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
          Scheduled Ahead ({futureTasks.length})
        </h2>

        {futureGroups.length === 0 ? (
          <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-center text-sm text-[var(--text-secondary)]">
            No future tasks scheduled after {logicalToday}.
          </div>
        ) : (
          <div className="space-y-5">
            {futureGroups.map((group) => (
              <div key={group.date} className="space-y-2">
                <h3 className="text-sm font-semibold text-[var(--text-primary)]">{group.date}</h3>
                <ul className="space-y-2">
                  {group.tasks.map((task) => (
                    <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
                  ))}
                </ul>
              </div>
            ))}
          </div>
        )}
      </section>

      <section aria-label="Unscheduled backlog" className="space-y-3">
        <div className="flex items-center gap-2">
          <Inbox className="h-4 w-4 text-[var(--text-secondary)]" />
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Unscheduled ({unscheduledTasks.length})
          </h2>
        </div>

        {unscheduledTasks.length === 0 ? (
          <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-center text-sm text-[var(--text-secondary)]">
            No unscheduled manual tasks in your backlog.
          </div>
        ) : (
          <ul className="space-y-2">
            {unscheduledTasks.map((task) => (
              <TaskRow
                key={task.id}
                task={task}
                logicalToday={logicalToday}
                showDateBadge
              />
            ))}
          </ul>
        )}
      </section>
    </section>
  );
}

import { useState } from "react";
import { Plus, RefreshCw } from "lucide-react";
import { formatDisplayDate } from "../../lib/date-format";
import { getErrorMessage } from "../../lib/errors";
import type { TaskExecution_Serialize, TaskStatus } from "../../lib/bindings";
import { RolloverPromptBanner } from "../tasks/RolloverPromptBanner";
import { useRollover } from "../tasks/RolloverProvider";
import { TaskForm, type TaskFormSubmitValues } from "../tasks/TaskForm";
import { TaskRow } from "../tasks/TaskRow";
import {
  buildCompleteReorderedIds,
  filterVisibleTasks,
  groupPlanTasks,
  sortBySortOrder,
  sortTimedTasks,
} from "../tasks/task-grouping";
import { useTaskMutations } from "../tasks/useTaskMutations";
import { useWorkspaceData } from "../tasks/useWorkspaceData";

export function TodayPage() {
  const { settingsQuery, logicalTodayQuery, tasksQuery, pendingRolloverQuery } =
    useWorkspaceData();
  const { isRollingOver, rolloverError, triggerRollover } = useRollover();
  const mutations = useTaskMutations();

  const [isCreating, setIsCreating] = useState(false);
  const [editingTask, setEditingTask] = useState<TaskExecution_Serialize | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const settings = settingsQuery.data;
  const logicalToday = logicalTodayQuery.data ?? null;
  const allTasks = tasksQuery.data ?? [];
  const pendingAsks = pendingRolloverQuery.data ?? [];

  const isLoading =
    settingsQuery.isLoading || logicalTodayQuery.isLoading || tasksQuery.isLoading;
  const loadError =
    settingsQuery.error ?? logicalTodayQuery.error ?? tasksQuery.error ?? pendingRolloverQuery.error;

  const todayAllTasks = logicalToday
    ? allTasks.filter((t) => t.scheduledDate === logicalToday && t.deletedAt === null)
    : [];
  const todayVisibleTasks = filterVisibleTasks(todayAllTasks, settings);

  const completedCount = todayAllTasks.filter((t) => t.status === "done").length;
  const activeOrDoneTotal = todayAllTasks.filter((t) => t.status !== "cancelled").length;

  const isBusy =
    mutations.createTask.isPending ||
    mutations.updateTask.isPending ||
    mutations.setTaskStatus.isPending ||
    mutations.deleteTask.isPending ||
    mutations.duplicateTask.isPending ||
    mutations.reorderTasks.isPending ||
    mutations.confirmRollover.isPending ||
    mutations.dismissRollover.isPending;

  const timeFormat = settings?.timeFormat ?? "24h";
  const todayLayout = settings?.todayLayout ?? "timeline";

  const handleRefresh = async () => {
    setActionError(null);
    await triggerRollover();
    await Promise.all([
      logicalTodayQuery.refetch(),
      tasksQuery.refetch(),
      pendingRolloverQuery.refetch(),
    ]);
  };

  const handleCreateSubmit = async (values: TaskFormSubmitValues) => {
    setActionError(null);
    try {
      await mutations.createTask.mutateAsync({
        title: values.title,
        description: values.description,
        scheduledDate: values.scheduledDate ?? logicalToday,
        plannedStart: values.plannedStart,
        plannedEnd: values.plannedEnd,
        estimatedMinutes: values.estimatedMinutes,
        priority: values.priority,
        rolloverPolicy: values.rolloverPolicy,
        notes: values.notes,
      });
      setIsCreating(false);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to create task."));
    }
  };

  const handleEditSubmit = async (values: TaskFormSubmitValues) => {
    if (!editingTask) {
      return;
    }
    setActionError(null);
    try {
      await mutations.updateTask.mutateAsync({
        id: editingTask.id,
        title: values.title,
        description: values.description,
        scheduledDate: values.scheduledDate,
        plannedStart: values.plannedStart,
        plannedEnd: values.plannedEnd,
        estimatedMinutes: values.estimatedMinutes,
        priority: values.priority,
        rolloverPolicy: values.rolloverPolicy,
        notes: values.notes,
      });
      setEditingTask(null);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update task."));
    }
  };

  const handleStatusChange = async (id: string, nextStatus: TaskStatus) => {
    setActionError(null);
    try {
      await mutations.setTaskStatus.mutateAsync({ id, status: nextStatus });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update task status."));
    }
  };

  const handleDuplicate = async (id: string) => {
    setActionError(null);
    try {
      await mutations.duplicateTask.mutateAsync(id);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to duplicate task."));
    }
  };

  const handleDelete = async (id: string) => {
    setActionError(null);
    try {
      await mutations.deleteTask.mutateAsync(id);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to delete task."));
    }
  };

  const handleReorder = async (
    visibleManualIds: string[],
    taskId: string,
    direction: "up" | "down",
  ) => {
    if (!logicalToday) {
      return;
    }
    const reordered = buildCompleteReorderedIds(
      allTasks,
      logicalToday,
      visibleManualIds,
      taskId,
      direction,
    );
    if (!reordered) {
      return;
    }
    setActionError(null);
    try {
      await mutations.reorderTasks.mutateAsync(reordered);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to reorder tasks."));
    }
  };

  const handleConfirmRollover = async (taskIds: string[]) => {
    setActionError(null);
    try {
      await mutations.confirmRollover.mutateAsync(taskIds);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to carry tasks forward."));
    }
  };

  const handleDismissRollover = async (taskIds: string[]) => {
    setActionError(null);
    try {
      await mutations.dismissRollover.mutateAsync(taskIds);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to dismiss rollover prompt."));
    }
  };

  const manualAndPlanVisible = todayVisibleTasks.filter((t) => t.source !== "recurring");
  const timedToday = sortTimedTasks(manualAndPlanVisible.filter((t) => t.plannedStart !== null));
  const untimedToday = sortBySortOrder(manualAndPlanVisible.filter((t) => t.plannedStart === null));
  const untimedManualIds = untimedToday.filter((t) => t.source === "manual").map((t) => t.id);

  const planGroups = groupPlanTasks(todayVisibleTasks);
  const manualOnlySorted = sortBySortOrder(
    todayVisibleTasks.filter((t) => t.source === "manual"),
  );
  const manualOnlyIds = manualOnlySorted.map((t) => t.id);
  const recurringToday = sortTimedTasks(todayVisibleTasks.filter((t) => t.source === "recurring"));

  return (
    <section className="mx-auto max-w-4xl space-y-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Today</h1>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            {logicalToday ? formatDisplayDate(logicalToday) : "Resolving logical date…"}
            {logicalToday && (
              <span className="ml-3">
                · {completedCount} of {activeOrDoneTotal} done
              </span>
            )}
            <span className="ml-3 rounded-md bg-[var(--bg-muted)] px-2 py-0.5 text-xs">
              {todayLayout === "grouped_by_plan" ? "Grouped by plan" : "Timeline"}
            </span>
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void handleRefresh()}
            disabled={isRollingOver}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${isRollingOver ? "animate-spin" : ""}`} />
            {isRollingOver ? "Refreshing…" : "Refresh"}
          </button>

          <button
            type="button"
            onClick={() => {
              setEditingTask(null);
              setIsCreating((prev) => !prev);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)]"
          >
            <Plus className="h-3.5 w-3.5" />
            New Task
          </button>
        </div>
      </header>

      {(loadError || rolloverError || actionError) && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 p-4 text-sm text-red-700 dark:text-red-300"
        >
          {actionError ??
            rolloverError ??
            getErrorMessage(loadError, "Failed to load Today data.")}
        </div>
      )}

      <RolloverPromptBanner
        pendingTasks={pendingAsks}
        isBusy={isBusy}
        errorMessage={null}
        onConfirm={(ids) => void handleConfirmRollover(ids)}
        onDismiss={(ids) => void handleDismissRollover(ids)}
      />

      {isCreating && settings && (
        <TaskForm
          mode="create"
          defaultScheduledDate={logicalToday}
          defaultPriority={settings.defaultPriority}
          defaultRolloverPolicy={settings.defaultRolloverPolicy}
          isSubmitting={mutations.createTask.isPending}
          errorMessage={actionError}
          onCancel={() => setIsCreating(false)}
          onSubmit={handleCreateSubmit}
        />
      )}

      {editingTask && settings && (
        <TaskForm
          mode="edit"
          initialTask={editingTask}
          defaultPriority={settings.defaultPriority}
          defaultRolloverPolicy={settings.defaultRolloverPolicy}
          isSubmitting={mutations.updateTask.isPending}
          errorMessage={actionError}
          onCancel={() => setEditingTask(null)}
          onSubmit={handleEditSubmit}
        />
      )}

      {isLoading ? (
        <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
          Loading Today’s schedule…
        </div>
      ) : todayVisibleTasks.length === 0 ? (
        <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6">
          <p className="text-sm font-medium">Nothing scheduled for Today yet.</p>
          <p className="text-xs text-[var(--text-secondary)]">
            Add a manual task for {logicalToday ?? "today"} or plan upcoming work from the Upcoming view.
          </p>
          {!isCreating && settings && (
            <button
              type="button"
              onClick={() => setIsCreating(true)}
              className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)]"
            >
              Add Task for Today
            </button>
          )}
        </div>
      ) : todayLayout === "grouped_by_plan" ? (
        <div className="space-y-6">
          {planGroups.length > 0 && (
            <section aria-label="Plan Tasks" className="space-y-4">
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Learning Plans
              </h2>
              {planGroups.map((group) => (
                <div
                  key={group.key}
                  className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)]/40 p-4"
                >
                  <div>
                    <h3 className="text-sm font-semibold">
                      {group.planName}
                      {group.dayNumber !== null ? ` · Day ${group.dayNumber}` : ""}
                    </h3>
                    {group.phaseTitle && (
                      <p className="text-xs text-[var(--text-secondary)]">
                        Phase: {group.phaseTitle}
                      </p>
                    )}
                  </div>
                  <div className="space-y-2">
                    {sortBySortOrder(group.tasks).map((task) => (
                      <TaskRow key={task.id} task={task} timeFormat={timeFormat} />
                    ))}
                  </div>
                </div>
              ))}
            </section>
          )}

          <section aria-label="Manual Tasks Today" className="space-y-2.5">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              Manual Tasks
            </h2>
            {manualOnlySorted.length === 0 ? (
              <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 text-xs text-[var(--text-secondary)]">
                No manual tasks scheduled for Today.
              </p>
            ) : (
              manualOnlySorted.map((task) => {
                const idx = manualOnlyIds.indexOf(task.id);
                return (
                  <TaskRow
                    key={task.id}
                    task={task}
                    timeFormat={timeFormat}
                    logicalToday={logicalToday ?? undefined}
                    isBusy={isBusy}
                    onStatusChange={(id, status) => void handleStatusChange(id, status)}
                    onEdit={(t) => {
                      setIsCreating(false);
                      setEditingTask(t);
                    }}
                    onDuplicate={(id) => void handleDuplicate(id)}
                    onDelete={(id) => void handleDelete(id)}
                    onMoveUp={
                      idx > 0 ? () => void handleReorder(manualOnlyIds, task.id, "up") : undefined
                    }
                    onMoveDown={
                      idx >= 0 && idx < manualOnlyIds.length - 1
                        ? () => void handleReorder(manualOnlyIds, task.id, "down")
                        : undefined
                    }
                  />
                );
              })
            )}
          </section>
        </div>
      ) : (
        <div className="space-y-6">
          <section aria-label="Scheduled Timeline" className="space-y-2.5">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              Scheduled Timeline
            </h2>
            {timedToday.length === 0 ? (
              <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 text-xs text-[var(--text-secondary)]">
                No timed tasks for Today.
              </p>
            ) : (
              timedToday.map((task) => (
                <TaskRow
                  key={task.id}
                  task={task}
                  timeFormat={timeFormat}
                  logicalToday={logicalToday ?? undefined}
                  isBusy={isBusy}
                  onStatusChange={(id, status) => void handleStatusChange(id, status)}
                  onEdit={(t) => {
                    setIsCreating(false);
                    setEditingTask(t);
                  }}
                  onDuplicate={(id) => void handleDuplicate(id)}
                  onDelete={(id) => void handleDelete(id)}
                />
              ))
            )}
          </section>

          <section aria-label="Anytime Today" className="space-y-2.5">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              Anytime Today (No Time Set)
            </h2>
            {untimedToday.length === 0 ? (
              <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 text-xs text-[var(--text-secondary)]">
                No un-timed tasks for Today.
              </p>
            ) : (
              untimedToday.map((task) => {
                const idx = task.source === "manual" ? untimedManualIds.indexOf(task.id) : -1;
                return (
                  <TaskRow
                    key={task.id}
                    task={task}
                    timeFormat={timeFormat}
                    logicalToday={logicalToday ?? undefined}
                    isBusy={isBusy}
                    onStatusChange={(id, status) => void handleStatusChange(id, status)}
                    onEdit={(t) => {
                      setIsCreating(false);
                      setEditingTask(t);
                    }}
                    onDuplicate={(id) => void handleDuplicate(id)}
                    onDelete={(id) => void handleDelete(id)}
                    onMoveUp={
                      idx > 0
                        ? () => void handleReorder(untimedManualIds, task.id, "up")
                        : undefined
                    }
                    onMoveDown={
                      idx >= 0 && idx < untimedManualIds.length - 1
                        ? () => void handleReorder(untimedManualIds, task.id, "down")
                        : undefined
                    }
                  />
                );
              })
            )}
          </section>
        </div>
      )}

      {/* Distinct conceptual sections preserved from Day 1 (never flattened into manual tasks) */}
      <div className="grid grid-cols-1 gap-4 border-t border-[var(--border-subtle)] pt-4 md:grid-cols-3">
        <section
          aria-label="Recurring Due Today"
          className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
        >
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Recurring Tasks
          </h2>
          {recurringToday.length === 0 ? (
            <p className="mt-2 text-xs text-[var(--text-secondary)]">
              No recurring occurrences today (Recurrence arrives in Milestone 4).
            </p>
          ) : (
            <div className="mt-2 space-y-2">
              {recurringToday.map((task) => (
                <TaskRow key={task.id} task={task} timeFormat={timeFormat} />
              ))}
            </div>
          )}
        </section>

        <section
          aria-label="Habits Today"
          className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
        >
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Habits
          </h2>
          <p className="mt-2 text-xs text-[var(--text-secondary)]">
            Habit check-ins and streaks arrive in Milestone 6.
          </p>
        </section>

        <section
          aria-label="Calendar Events Today"
          className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
        >
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Calendar Events
          </h2>
          <p className="mt-2 text-xs text-[var(--text-secondary)]">
            Standalone calendar events arrive in Milestone 5.
          </p>
        </section>
      </div>
    </section>
  );
}

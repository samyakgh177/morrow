import { useState } from "react";
import { Plus } from "lucide-react";
import { formatDisplayDate } from "../../lib/date-format";
import { getErrorMessage } from "../../lib/errors";
import type { TaskExecution_Serialize, TaskStatus } from "../../lib/bindings";
import { TaskForm, type TaskFormSubmitValues } from "../tasks/TaskForm";
import { TaskRow } from "../tasks/TaskRow";
import {
  buildCompleteReorderedIds,
  filterVisibleTasks,
  sortBySortOrder,
} from "../tasks/task-grouping";
import { useTaskMutations } from "../tasks/useTaskMutations";
import { useWorkspaceData } from "../tasks/useWorkspaceData";

export function UpcomingPage() {
  const { settingsQuery, logicalTodayQuery, tasksQuery } = useWorkspaceData();
  const mutations = useTaskMutations();

  const [isCreating, setIsCreating] = useState(false);
  const [editingTask, setEditingTask] = useState<TaskExecution_Serialize | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const settings = settingsQuery.data;
  const logicalToday = logicalTodayQuery.data ?? null;
  const allTasks = tasksQuery.data ?? [];

  const isLoading =
    settingsQuery.isLoading || logicalTodayQuery.isLoading || tasksQuery.isLoading;
  const loadError = settingsQuery.error ?? logicalTodayQuery.error ?? tasksQuery.error;

  const visibleTasks = filterVisibleTasks(allTasks, settings);
  const timeFormat = settings?.timeFormat ?? "24h";

  const futureTasks = logicalToday
    ? visibleTasks.filter(
        (t) => t.scheduledDate !== null && t.scheduledDate > logicalToday,
      )
    : [];

  const dateGroupKeys = Array.from(
    new Set(futureTasks.map((t) => t.scheduledDate as string)),
  ).sort((a, b) => a.localeCompare(b));

  const unscheduledTasks = sortBySortOrder(
    visibleTasks.filter((t) => t.scheduledDate === null),
  );
  const unscheduledManualIds = unscheduledTasks
    .filter((t) => t.source === "manual")
    .map((t) => t.id);

  const isBusy =
    mutations.createTask.isPending ||
    mutations.updateTask.isPending ||
    mutations.setTaskStatus.isPending ||
    mutations.rescheduleTask.isPending ||
    mutations.deleteTask.isPending ||
    mutations.duplicateTask.isPending ||
    mutations.reorderTasks.isPending;

  const handleCreateSubmit = async (values: TaskFormSubmitValues) => {
    setActionError(null);
    try {
      await mutations.createTask.mutateAsync({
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

  const handleScheduleToday = async (id: string) => {
    if (!logicalToday) {
      return;
    }
    setActionError(null);
    try {
      await mutations.rescheduleTask.mutateAsync({
        id,
        scheduledDate: logicalToday,
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to move task to Today."));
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

  const handleReorderGroup = async (
    scheduledDate: string | null,
    visibleManualIds: string[],
    taskId: string,
    direction: "up" | "down",
  ) => {
    const reordered = buildCompleteReorderedIds(
      allTasks,
      scheduledDate,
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

  return (
    <section className="mx-auto max-w-4xl space-y-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Upcoming</h1>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            {logicalToday
              ? `Future scheduled tasks after ${formatDisplayDate(logicalToday)} and unscheduled backlog.`
              : "Loading schedule horizon…"}
          </p>
        </div>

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
      </header>

      {(loadError || actionError) && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 p-4 text-sm text-red-700 dark:text-red-300"
        >
          {actionError ?? getErrorMessage(loadError, "Failed to load upcoming tasks.")}
        </div>
      )}

      {isCreating && settings && (
        <TaskForm
          mode="create"
          defaultScheduledDate={null}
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
          Loading upcoming schedule…
        </div>
      ) : (
        <div className="space-y-8">
          <section aria-label="Future Scheduled Tasks" className="space-y-4">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              Scheduled Ahead
            </h2>

            {dateGroupKeys.length === 0 ? (
              <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 text-xs text-[var(--text-secondary)]">
                No tasks scheduled for future dates yet.
              </p>
            ) : (
              dateGroupKeys.map((dateStr) => {
                const groupTasks = sortBySortOrder(
                  futureTasks.filter((t) => t.scheduledDate === dateStr),
                );
                const manualGroupIds = groupTasks
                  .filter((t) => t.source === "manual")
                  .map((t) => t.id);

                return (
                  <div key={dateStr} className="space-y-2">
                    <h3 className="text-sm font-semibold">
                      {formatDisplayDate(dateStr)}
                      <span className="ml-2 text-xs font-normal text-[var(--text-secondary)]">
                        ({dateStr})
                      </span>
                    </h3>
                    <div className="space-y-2">
                      {groupTasks.map((task) => {
                        const idx =
                          task.source === "manual" ? manualGroupIds.indexOf(task.id) : -1;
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
                                ? () =>
                                    void handleReorderGroup(dateStr, manualGroupIds, task.id, "up")
                                : undefined
                            }
                            onMoveDown={
                              idx >= 0 && idx < manualGroupIds.length - 1
                                ? () =>
                                    void handleReorderGroup(
                                      dateStr,
                                      manualGroupIds,
                                      task.id,
                                      "down",
                                    )
                                : undefined
                            }
                          />
                        );
                      })}
                    </div>
                  </div>
                );
              })
            )}
          </section>

          <section aria-label="Unscheduled Backlog" className="space-y-3 border-t border-[var(--border-subtle)] pt-6">
            <div>
              <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Unscheduled
              </h2>
              <p className="mt-1 text-xs text-[var(--text-secondary)]">
                Backlog tasks with no assigned date yet. They never move automatically.
              </p>
            </div>

            {unscheduledTasks.length === 0 ? (
              <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 text-xs text-[var(--text-secondary)]">
                No unscheduled backlog tasks.
              </p>
            ) : (
              <div className="space-y-2">
                {unscheduledTasks.map((task) => {
                  const idx =
                    task.source === "manual" ? unscheduledManualIds.indexOf(task.id) : -1;
                  return (
                    <TaskRow
                      key={task.id}
                      task={task}
                      timeFormat={timeFormat}
                      logicalToday={logicalToday ?? undefined}
                      isBusy={isBusy}
                      onStatusChange={(id, status) => void handleStatusChange(id, status)}
                      onScheduleToday={(id) => void handleScheduleToday(id)}
                      onEdit={(t) => {
                        setIsCreating(false);
                        setEditingTask(t);
                      }}
                      onDuplicate={(id) => void handleDuplicate(id)}
                      onDelete={(id) => void handleDelete(id)}
                      onMoveUp={
                        idx > 0
                          ? () =>
                              void handleReorderGroup(null, unscheduledManualIds, task.id, "up")
                          : undefined
                      }
                      onMoveDown={
                        idx >= 0 && idx < unscheduledManualIds.length - 1
                          ? () =>
                              void handleReorderGroup(null, unscheduledManualIds, task.id, "down")
                          : undefined
                      }
                    />
                  );
                })}
              </div>
            )}
          </section>
        </div>
      )}
    </section>
  );
}

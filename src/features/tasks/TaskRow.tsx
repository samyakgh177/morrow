import { useState } from "react";
import {
  Calendar,
  Check,
  Clock,
  History,
  Pencil,
  Play,
  RotateCcw,
  SkipForward,
  Square,
  Timer,
  Trash2,
  X,
} from "lucide-react";
import { useQueryClient } from "@tanstack/react-query";
import type { Priority, RolloverPolicy, TaskExecution } from "../../lib/bindings";
import { getErrorMessage, isErrorPayload } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import {
  useDeleteRecurringOccurrenceMutation,
  useSetRecurringOccurrenceStatusMutation,
} from "../recurrence/recurrence-queries";
import {
  useActiveTimerQuery,
  useStartTimerMutation,
  useStopActiveTimerMutation,
} from "../timer/timer-queries";
import {
  useDeleteTaskMutation,
  useRescheduleTaskMutation,
  useSetTaskStatusMutation,
  useUpdateTaskMutation,
} from "./task-queries";

const PRIORITY_STYLES: Record<Priority, string> = {
  low: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
  medium: "bg-[var(--info-bg)] text-[var(--info-text)]",
  high: "bg-[var(--warning-bg)] text-[var(--warning-text)]",
  urgent: "bg-[var(--danger-bg)] text-[var(--danger-text)]",
};

interface TaskRowProps {
  task: TaskExecution;
  logicalToday?: string;
  showDateBadge?: boolean;
}

export function TaskRow({ task, logicalToday, showDateBadge = false }: TaskRowProps) {
  const [isEditing, setIsEditing] = useState(false);
  const [editTitle, setEditTitle] = useState(task.title);
  const [editDate, setEditDate] = useState(task.scheduledDate ?? "");
  const [editStart, setEditStart] = useState(task.plannedStart ?? "");
  const [editEnd, setEditEnd] = useState(task.plannedEnd ?? "");
  const [editPriority, setEditPriority] = useState<Priority>(task.priority);
  const [editPolicy, setEditPolicy] = useState<RolloverPolicy>(task.rolloverPolicy);
  const [editAreaId, setEditAreaId] = useState<string | null>(task.areaId ?? null);
  const [editProjectId, setEditProjectId] = useState<string | null>(task.projectId ?? null);
  const [editGoalId, setEditGoalId] = useState<string | null>(task.goalId ?? null);
  const [actionError, setActionError] = useState<string | null>(null);

  const statusMutation = useSetTaskStatusMutation();
  const updateMutation = useUpdateTaskMutation();
  const rescheduleMutation = useRescheduleTaskMutation();
  const deleteMutation = useDeleteTaskMutation();
  const recurringStatusMutation = useSetRecurringOccurrenceStatusMutation();
  const deleteRecurringMutation = useDeleteRecurringOccurrenceMutation();
  const queryClient = useQueryClient();
  const { data: activeTimer } = useActiveTimerQuery();
  const startTimerMutation = useStartTimerMutation();
  const stopTimerMutation = useStopActiveTimerMutation();
  const openTimerSwitchModal = useUiStore((s) => s.openTimerSwitchModal);
  const openTaskTimeLogs = useUiStore((s) => s.openTaskTimeLogs);
  const openRecurringOccurrenceEdit = useUiStore((s) => s.openRecurringOccurrenceEdit);

  const isManual = task.source === "manual";
  const isRecurring = task.source === "recurring";
  const isPlan = task.source === "plan";
  const isDone = task.status === "done";
  const isCancelled = task.status === "cancelled";
  const isMissed = task.status === "missed";
  const isSkipped = task.status === "skipped";
  const isInProgress = task.status === "in_progress";
  const isTimerEligible =
    !isPlan && task.deletedAt === null && (task.status === "todo" || task.status === "in_progress");
  const isTimerActiveOnThisTask = activeTimer?.timeLog.taskExecutionId === task.id;
  const isCarriedOver =
    Boolean(task.originalDate) &&
    Boolean(task.scheduledDate) &&
    task.originalDate !== task.scheduledDate;

  const isBusy =
    statusMutation.isPending ||
    updateMutation.isPending ||
    rescheduleMutation.isPending ||
    deleteMutation.isPending ||
    recurringStatusMutation.isPending ||
    deleteRecurringMutation.isPending ||
    startTimerMutation.isPending ||
    stopTimerMutation.isPending;

  const handleTimerAction = async () => {
    if (!isTimerEligible) return;
    setActionError(null);

    if (isTimerActiveOnThisTask) {
      try {
        await stopTimerMutation.mutateAsync(null);
      } catch (err) {
        setActionError(getErrorMessage(err, "Failed to stop focus timer."));
      }
      return;
    }

    if (activeTimer && activeTimer.timeLog.taskExecutionId !== task.id) {
      openTimerSwitchModal({ taskId: task.id, title: task.title });
      return;
    }

    try {
      await startTimerMutation.mutateAsync({ taskExecutionId: task.id, note: null });
    } catch (err) {
      if (isErrorPayload(err) && err.code === "TIMER_ALREADY_RUNNING") {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.activeTimer] });
      }
      setActionError(getErrorMessage(err, "Failed to start focus timer."));
    }
  };

  const handleToggleDone = async () => {
    if (!isManual && !isRecurring) return;
    setActionError(null);
    try {
      if (isRecurring) {
        await recurringStatusMutation.mutateAsync({
          occurrenceId: task.id,
          status: isDone ? "todo" : "done",
        });
      } else {
        await statusMutation.mutateAsync({
          id: task.id,
          status: isDone ? "todo" : "done",
        });
      }
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update task status."));
    }
  };

  const handleSkipRecurring = async () => {
    if (!isRecurring) return;
    setActionError(null);
    try {
      await recurringStatusMutation.mutateAsync({
        occurrenceId: task.id,
        status: "skipped",
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to skip recurring occurrence."));
    }
  };

  const handleToggleInProgress = async () => {
    if (!isManual || isDone || isCancelled) return;
    setActionError(null);
    try {
      await statusMutation.mutateAsync({
        id: task.id,
        status: isInProgress ? "todo" : "in_progress",
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update task status."));
    }
  };

  const handleScheduleToday = async () => {
    if (!isManual || !logicalToday) return;
    setActionError(null);
    try {
      await rescheduleMutation.mutateAsync({
        id: task.id,
        scheduledDate: logicalToday,
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to schedule task for today."));
    }
  };

  const handleDelete = async () => {
    if (!isManual && !isRecurring) return;
    setActionError(null);
    try {
      if (isRecurring) {
        await deleteRecurringMutation.mutateAsync(task.id);
      } else {
        await deleteMutation.mutateAsync(task.id);
      }
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to delete task."));
    }
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isManual) return;
    setActionError(null);
    try {
      await updateMutation.mutateAsync({
        id: task.id,
        title: editTitle,
        scheduledDate: editDate.trim() === "" ? null : editDate.trim(),
        plannedStart: editStart.trim() === "" ? null : editStart.trim(),
        plannedEnd: editEnd.trim() === "" ? null : editEnd.trim(),
        priority: editPriority,
        rolloverPolicy: editPolicy,
        areaId: editAreaId,
        projectId: editProjectId,
        goalId: editGoalId,
      });
      setIsEditing(false);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to save task changes."));
    }
  };

  const startEditing = () => {
    setEditTitle(task.title);
    setEditDate(task.scheduledDate ?? "");
    setEditStart(task.plannedStart ?? "");
    setEditEnd(task.plannedEnd ?? "");
    setEditPriority(task.priority);
    setEditPolicy(task.rolloverPolicy);
    setEditAreaId(task.areaId ?? null);
    setEditProjectId(task.projectId ?? null);
    setEditGoalId(task.goalId ?? null);
    setActionError(null);
    setIsEditing(true);
  };

  const timeRange =
    task.plannedStart && task.plannedEnd
      ? `${task.plannedStart}–${task.plannedEnd}`
      : task.plannedStart
        ? task.plannedStart
        : null;

  return (
    <li
      data-testid={`task-row-${task.id}`}
      className={`rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 shadow-[var(--shadow-xs)] transition-[border-color,background-color,opacity] duration-[var(--duration-normal)] ease-[var(--ease-standard)] hover:border-[var(--border-strong)] ${
        isDone || isCancelled ? "opacity-80" : ""
      }`}
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 flex-1 items-start gap-3">
          {isPlan ? (
            <span
              aria-label={`Plan task status: ${task.status}`}
              className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-md border opacity-60 ${
                isDone
                  ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-canvas)]"
              }`}
            >
              {isDone && <Check className="h-3.5 w-3.5" />}
            </span>
          ) : (
            <button
              type="button"
              disabled={(!isManual && !isRecurring) || isBusy || isCancelled}
              onClick={handleToggleDone}
              aria-label={isDone ? `Reopen "${task.title}"` : `Complete "${task.title}"`}
              className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-md border transition-[background-color,border-color,transform] duration-[var(--duration-fast)] ease-[var(--ease-standard)] active:scale-95 ${
                isDone
                  ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--accent)]"
              } disabled:cursor-not-allowed disabled:opacity-50 disabled:active:scale-100`}
            >
              {isDone && <Check className="morrow-check-pop h-3.5 w-3.5" />}
            </button>
          )}

          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <span
                className={`text-sm font-medium transition-colors duration-[var(--duration-fast)] ${
                  isDone || isCancelled ? "line-through text-[var(--text-secondary)]" : "text-[var(--text-primary)]"
                }`}
              >
                {task.title}
              </span>

              <span
                className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                  PRIORITY_STYLES[task.priority]
                }`}
              >
                {task.priority}
              </span>

              {task.source !== "manual" && (
                <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium capitalize text-[var(--text-secondary)]">
                  {task.source}
                  {task.snapshotPlanName ? ` · ${task.snapshotPlanName}` : ""}
                </span>
              )}

              {isInProgress && (
                <span className="rounded-full bg-[var(--accent)]/15 px-2 py-0.5 text-[11px] font-medium text-[var(--accent)]">
                  In progress
                </span>
              )}

              {isCancelled && (
                <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                  Cancelled
                </span>
              )}

              {isMissed && (
                <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                  Missed
                </span>
              )}

              {isSkipped && (
                <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                  Skipped
                </span>
              )}

              {task.rolloverPolicy !== "carry_forward" && isManual && (
                <span className="rounded-full border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                  Rollover: {task.rolloverPolicy}
                </span>
              )}
            </div>

            {task.description && (
              <p className="mt-1 text-xs text-[var(--text-secondary)]">{task.description}</p>
            )}

            <div className="mt-1.5 flex flex-wrap items-center gap-3 text-xs text-[var(--text-secondary)]">
              <span className="inline-flex items-center gap-1">
                <Clock className="h-3.5 w-3.5" />
                {timeRange ?? "No planned time"}
              </span>

              {showDateBadge && (
                <span className="inline-flex items-center gap-1">
                  <Calendar className="h-3.5 w-3.5" />
                  {task.scheduledDate ?? "Unscheduled"}
                </span>
              )}

              {task.estimatedMinutes && <span>{task.estimatedMinutes}m est.</span>}

              {isCarriedOver && (
                <span className="inline-flex items-center gap-1 text-amber-700 dark:text-amber-300">
                  <RotateCcw className="h-3 w-3" />
                  Carried from {task.originalDate}
                </span>
              )}
            </div>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          {isTimerEligible && (
            <button
              type="button"
              disabled={isBusy}
              onClick={handleTimerAction}
              aria-label={
                isTimerActiveOnThisTask
                  ? `Stop focus timer for "${task.title}"`
                  : `Start focus timer for "${task.title}"`
              }
              title={
                isTimerActiveOnThisTask
                  ? "Stop focus timer"
                  : activeTimer
                    ? "Switch focus timer to this task"
                    : "Start focus timer"
              }
              className={`rounded-md p-1.5 disabled:opacity-50 ${
                isTimerActiveOnThisTask
                  ? "bg-emerald-500/15 text-emerald-700 hover:bg-emerald-500/25 dark:text-emerald-300"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
              }`}
            >
              {isTimerActiveOnThisTask ? (
                <Square className="h-3.5 w-3.5 fill-current" />
              ) : (
                <Timer className="h-3.5 w-3.5" />
              )}
            </button>
          )}

          <button
            type="button"
            disabled={isBusy}
            onClick={() => openTaskTimeLogs(task.id)}
            aria-label={`Time logs for "${task.title}"`}
            title="Time logs"
            className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
          >
            <History className="h-3.5 w-3.5" />
          </button>

          {isRecurring && (
            <>
              {(task.status === "todo" || task.status === "in_progress" || isMissed) && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={handleSkipRecurring}
                  aria-label={`Skip "${task.title}"`}
                  title="Skip occurrence"
                  className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
                >
                  <SkipForward className="h-3.5 w-3.5" />
                </button>
              )}

              <button
                type="button"
                disabled={isBusy}
                onClick={() => openRecurringOccurrenceEdit(task)}
                aria-label={`Edit "${task.title}"`}
                title="Edit recurring occurrence or series"
                className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
              >
                <Pencil className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={handleDelete}
                aria-label={`Delete "${task.title}"`}
                title="Delete occurrence"
                className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400 disabled:opacity-50"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            </>
          )}

          {isManual && (
            <>
              {!isDone && !isCancelled && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={handleToggleInProgress}
                  aria-label={isInProgress ? `Pause "${task.title}"` : `Start "${task.title}"`}
                  title={isInProgress ? "Move back to To Do" : "Mark In Progress"}
                  className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
                >
                  <Play className={`h-3.5 w-3.5 ${isInProgress ? "fill-current text-[var(--accent)]" : ""}`} />
                </button>
              )}

              {task.scheduledDate === null && logicalToday && !isDone && !isCancelled && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={handleScheduleToday}
                  className="rounded-md border border-[var(--border-subtle)] px-2 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
                >
                  Schedule Today
                </button>
              )}

              <button
                type="button"
                disabled={isBusy}
                onClick={startEditing}
                aria-label={`Edit "${task.title}"`}
                className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
              >
                <Pencil className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={handleDelete}
                aria-label={`Delete "${task.title}"`}
                className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400 disabled:opacity-50"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            </>
          )}
        </div>
      </div>

      {actionError && (
        <p role="alert" className="mt-2 text-xs text-red-600 dark:text-red-400">
          {actionError}
        </p>
      )}

      {isEditing && isManual && (
        <form
          onSubmit={handleSaveEdit}
          className="mt-3 grid grid-cols-1 gap-3 border-t border-[var(--border-subtle)] pt-3 sm:grid-cols-3"
        >
          <label className="flex flex-col gap-1 text-xs sm:col-span-3">
            <span className="font-medium text-[var(--text-secondary)]">Title</span>
            <input
              type="text"
              value={editTitle}
              onChange={(e) => setEditTitle(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Scheduled Date</span>
            <input
              type="date"
              value={editDate}
              onChange={(e) => setEditDate(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Start (HH:MM)</span>
            <input
              type="text"
              placeholder="09:00"
              value={editStart}
              onChange={(e) => setEditStart(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">End (HH:MM)</span>
            <input
              type="text"
              placeholder="10:00"
              value={editEnd}
              onChange={(e) => setEditEnd(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Priority</span>
            <select
              value={editPriority}
              onChange={(e) => setEditPriority(e.target.value as Priority)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            >
              <option value="low">Low</option>
              <option value="medium">Medium</option>
              <option value="high">High</option>
              <option value="urgent">Urgent</option>
            </select>
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Rollover Policy</span>
            <select
              value={editPolicy}
              onChange={(e) => setEditPolicy(e.target.value as RolloverPolicy)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            >
              <option value="carry_forward">Carry forward</option>
              <option value="ask">Ask</option>
              <option value="never">Never</option>
            </select>
          </label>

          <div className="sm:col-span-3">
            <RelationshipPickers
              compact
              idPrefix={`task-edit-${task.id}`}
              areaId={editAreaId}
              projectId={editProjectId}
              goalId={editGoalId}
              onAreaChange={setEditAreaId}
              onProjectChange={setEditProjectId}
              onGoalChange={setEditGoalId}
            />
          </div>

          <div className="flex items-end justify-end gap-2 sm:col-span-3">
            <button
              type="button"
              onClick={() => setIsEditing(false)}
              className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
            >
              <X className="h-3.5 w-3.5" />
              Cancel
            </button>
            <button
              type="submit"
              disabled={isBusy}
              className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
            >
              Save
            </button>
          </div>
        </form>
      )}
    </li>
  );
}

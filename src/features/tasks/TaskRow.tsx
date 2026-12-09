import {
  ArrowDown,
  ArrowUp,
  Ban,
  CheckCircle2,
  Circle,
  Clock,
  Copy,
  Pencil,
  Play,
  RotateCcw,
  Trash2,
} from "lucide-react";
import { formatWallClockTime } from "../../lib/date-format";
import type {
  Priority,
  TaskExecution_Serialize,
  TaskStatus,
  TimeFormat,
} from "../../lib/bindings";

interface TaskRowProps {
  task: TaskExecution_Serialize;
  timeFormat: TimeFormat;
  logicalToday?: string;
  isBusy?: boolean;
  onStatusChange?: (id: string, nextStatus: TaskStatus) => void;
  onEdit?: (task: TaskExecution_Serialize) => void;
  onDuplicate?: (id: string) => void;
  onDelete?: (id: string) => void;
  onScheduleToday?: (id: string) => void;
  onMoveUp?: () => void;
  onMoveDown?: () => void;
}

const PRIORITY_STYLES: Record<Priority, { label: string; className: string }> = {
  low: {
    label: "Low",
    className: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
  },
  medium: {
    label: "Medium",
    className: "bg-sky-500/10 text-sky-700 dark:text-sky-300",
  },
  high: {
    label: "High",
    className: "bg-amber-500/15 text-amber-800 dark:text-amber-300",
  },
  urgent: {
    label: "Urgent",
    className: "bg-red-500/15 text-red-700 dark:text-red-300",
  },
};

export function TaskRow({
  task,
  timeFormat,
  logicalToday,
  isBusy = false,
  onStatusChange,
  onEdit,
  onDuplicate,
  onDelete,
  onScheduleToday,
  onMoveUp,
  onMoveDown,
}: TaskRowProps) {
  const isManual = task.source === "manual";
  const isDone = task.status === "done";
  const isCancelled = task.status === "cancelled";
  const isInProgress = task.status === "in_progress";
  const priorityStyle = PRIORITY_STYLES[task.priority];

  const carriedFromOriginal =
    task.originalDate !== null &&
    task.scheduledDate !== null &&
    task.originalDate !== task.scheduledDate;

  const togglePrimaryDone = () => {
    if (!isManual || !onStatusChange) {
      return;
    }
    onStatusChange(task.id, isDone ? "todo" : "done");
  };

  return (
    <article
      data-task-id={task.id}
      data-task-source={task.source}
      className="group flex items-start justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 transition-colors hover:border-[var(--accent)]/40"
    >
      <div className="flex min-w-0 flex-1 items-start gap-3">
        <button
          type="button"
          onClick={togglePrimaryDone}
          disabled={!isManual || isBusy || !onStatusChange || isCancelled}
          aria-label={isDone ? `Reopen ${task.title}` : `Complete ${task.title}`}
          className="mt-0.5 shrink-0 text-[var(--text-secondary)] hover:text-[var(--accent)] disabled:cursor-not-allowed disabled:opacity-40"
        >
          {isDone ? (
            <CheckCircle2 className="h-5 w-5 text-[var(--accent)]" />
          ) : (
            <Circle className="h-5 w-5" />
          )}
        </button>

        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <span
              className={`text-sm font-medium ${
                isDone || isCancelled ? "line-through text-[var(--text-secondary)]" : ""
              }`}
            >
              {task.title}
            </span>

            {task.source === "plan" && (
              <span className="rounded-md bg-violet-500/10 px-2 py-0.5 text-[11px] font-medium text-violet-700 dark:text-violet-300">
                {task.snapshotPlanName ?? "Learning Plan"}
                {task.snapshotDayNumber !== null ? ` · Day ${task.snapshotDayNumber}` : ""}
              </span>
            )}

            {task.source === "recurring" && (
              <span className="rounded-md bg-indigo-500/10 px-2 py-0.5 text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                Recurring
              </span>
            )}

            <span className={`rounded-md px-2 py-0.5 text-[11px] font-medium ${priorityStyle.className}`}>
              {priorityStyle.label}
            </span>

            {isInProgress && (
              <span className="rounded-md bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                In progress
              </span>
            )}

            {isCancelled && (
              <span className="rounded-md bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                Cancelled
              </span>
            )}

            {isManual && task.rolloverPolicy !== "carry_forward" && (
              <span className="rounded-md border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-secondary)]">
                Rollover: {task.rolloverPolicy === "ask" ? "Ask" : "Never"}
              </span>
            )}
          </div>

          {task.description && (
            <p className="text-xs text-[var(--text-secondary)]">{task.description}</p>
          )}

          <div className="flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-secondary)]">
            <span className="inline-flex items-center gap-1">
              <Clock className="h-3 w-3" />
              {task.plannedStart
                ? `${formatWallClockTime(task.plannedStart, timeFormat)}${
                    task.plannedEnd ? ` – ${formatWallClockTime(task.plannedEnd, timeFormat)}` : ""
                  }`
                : "Anytime (no time set)"}
            </span>

            {task.estimatedMinutes !== null && <span>{task.estimatedMinutes}m est</span>}

            {carriedFromOriginal && (
              <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5">
                Carried from {task.originalDate}
              </span>
            )}

            {task.notes && <span className="truncate">Note: {task.notes}</span>}
          </div>
        </div>
      </div>

      {isManual && (
        <div className="flex shrink-0 flex-wrap items-center gap-1">
          {onScheduleToday && logicalToday && task.scheduledDate === null && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onScheduleToday(task.id)}
              className="rounded-md border border-[var(--border-subtle)] px-2 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              Move to Today
            </button>
          )}

          {onStatusChange && (task.status === "todo" || task.status === "in_progress") && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() =>
                onStatusChange(task.id, isInProgress ? "todo" : "in_progress")
              }
              aria-label={isInProgress ? `Pause ${task.title}` : `Start ${task.title}`}
              title={isInProgress ? "Mark Todo" : "Mark In Progress"}
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <Play className="h-3.5 w-3.5" />
            </button>
          )}

          {onStatusChange && isCancelled && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onStatusChange(task.id, "todo")}
              aria-label={`Restore ${task.title} to todo`}
              title="Reopen to Todo"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          )}

          {onStatusChange && (task.status === "todo" || task.status === "in_progress") && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onStatusChange(task.id, "cancelled")}
              aria-label={`Cancel ${task.title}`}
              title="Cancel task"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <Ban className="h-3.5 w-3.5" />
            </button>
          )}

          {onMoveUp && (
            <button
              type="button"
              disabled={isBusy}
              onClick={onMoveUp}
              aria-label={`Move ${task.title} up`}
              title="Move up"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <ArrowUp className="h-3.5 w-3.5" />
            </button>
          )}

          {onMoveDown && (
            <button
              type="button"
              disabled={isBusy}
              onClick={onMoveDown}
              aria-label={`Move ${task.title} down`}
              title="Move down"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <ArrowDown className="h-3.5 w-3.5" />
            </button>
          )}

          {onEdit && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onEdit(task)}
              aria-label={`Edit ${task.title}`}
              title="Edit task"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <Pencil className="h-3.5 w-3.5" />
            </button>
          )}

          {onDuplicate && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onDuplicate(task.id)}
              aria-label={`Duplicate ${task.title}`}
              title="Duplicate task"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-40"
            >
              <Copy className="h-3.5 w-3.5" />
            </button>
          )}

          {onDelete && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onDelete(task.id)}
              aria-label={`Delete ${task.title}`}
              title="Delete task"
              className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-red-500/10 hover:text-red-600 disabled:opacity-40 dark:hover:text-red-400"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      )}
    </article>
  );
}

import { CalendarArrowUp, X } from "lucide-react";
import type { TaskExecution_Serialize } from "../../lib/bindings";

interface RolloverPromptBannerProps {
  pendingTasks: TaskExecution_Serialize[];
  isBusy: boolean;
  errorMessage: string | null;
  onConfirm: (taskIds: string[]) => void;
  onDismiss: (taskIds: string[]) => void;
}

export function RolloverPromptBanner({
  pendingTasks,
  isBusy,
  errorMessage,
  onConfirm,
  onDismiss,
}: RolloverPromptBannerProps) {
  if (pendingTasks.length === 0 && !errorMessage) {
    return null;
  }

  const allIds = pendingTasks.map((t) => t.id);

  return (
    <section
      aria-label="Pending Rollover Decisions"
      className="space-y-3 rounded-xl border border-amber-500/35 bg-amber-500/5 p-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold">Overdue Tasks Awaiting Your Decision</h2>
          <p className="text-xs text-[var(--text-secondary)]">
            Carry forward unfinished tasks to Today, or dismiss them to keep them on their original date.
          </p>
        </div>

        {pendingTasks.length > 1 && (
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onConfirm(allIds)}
              className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
            >
              Carry All to Today
            </button>
            <button
              type="button"
              disabled={isBusy}
              onClick={() => onDismiss(allIds)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:opacity-50"
            >
              Dismiss All
            </button>
          </div>
        )}
      </div>

      {errorMessage && (
        <div
          role="alert"
          className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {errorMessage}
        </div>
      )}

      <ul className="space-y-2">
        {pendingTasks.map((task) => (
          <li
            key={task.id}
            className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
          >
            <div className="min-w-0 flex-1">
              <p className="truncate text-sm font-medium">{task.title}</p>
              <p className="text-[11px] text-[var(--text-secondary)]">
                Scheduled {task.scheduledDate ?? "unscheduled"}
                {task.originalDate && task.originalDate !== task.scheduledDate
                  ? ` · Original ${task.originalDate}`
                  : ""}
                {` · Priority: ${task.priority}`}
              </p>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onConfirm([task.id])}
                aria-label={`Carry ${task.title} to Today`}
                className="inline-flex items-center gap-1 rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
              >
                <CalendarArrowUp className="h-3.5 w-3.5" />
                Carry to Today
              </button>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => onDismiss([task.id])}
                aria-label={`Dismiss rollover for ${task.title}`}
                className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:opacity-50"
              >
                <X className="h-3.5 w-3.5" />
                Dismiss
              </button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

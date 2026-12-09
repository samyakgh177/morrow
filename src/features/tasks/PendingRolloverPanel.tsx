import { useState } from "react";
import { RotateCcw } from "lucide-react";
import type { TaskExecution } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useConfirmRolloverMutation, useDismissRolloverMutation } from "./task-queries";

interface PendingRolloverPanelProps {
  pendingAsks: TaskExecution[];
  logicalToday: string;
}

export function PendingRolloverPanel({
  pendingAsks,
  logicalToday,
}: PendingRolloverPanelProps) {
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const confirmMutation = useConfirmRolloverMutation();
  const dismissMutation = useDismissRolloverMutation();

  if (pendingAsks.length === 0) {
    return null;
  }

  const isBusy = confirmMutation.isPending || dismissMutation.isPending;
  const allIds = pendingAsks.map((t) => t.id);

  const handleConfirm = async (ids: string[]) => {
    setErrorMsg(null);
    try {
      await confirmMutation.mutateAsync(ids);
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to carry forward selected task(s)."));
    }
  };

  const handleDismiss = async (ids: string[]) => {
    setErrorMsg(null);
    try {
      await dismissMutation.mutateAsync(ids);
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to dismiss rollover prompt(s)."));
    }
  };

  return (
    <section
      aria-label="Pending rollover tasks"
      className="space-y-3 rounded-xl border border-amber-500/40 bg-amber-500/10 p-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <RotateCcw className="h-4 w-4 text-amber-700 dark:text-amber-300" />
          <h2 className="text-sm font-semibold">
            Overdue tasks awaiting rollover ({pendingAsks.length})
          </h2>
        </div>

        {pendingAsks.length > 1 && (
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={isBusy}
              onClick={() => handleConfirm(allIds)}
              className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
            >
              Carry all to {logicalToday}
            </button>
            <button
              type="button"
              disabled={isBusy}
              onClick={() => handleDismiss(allIds)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:opacity-50"
            >
              Dismiss all
            </button>
          </div>
        )}
      </div>

      <ul className="space-y-2">
        {pendingAsks.map((task) => (
          <li
            key={task.id}
            className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
          >
            <div className="min-w-0">
              <p className="text-sm font-medium">{task.title}</p>
              <p className="text-xs text-[var(--text-secondary)]">
                Scheduled for {task.scheduledDate ?? "unknown"} · Priority: {task.priority}
              </p>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={isBusy}
                onClick={() => handleConfirm([task.id])}
                className="rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
              >
                Carry to Today
              </button>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => handleDismiss([task.id])}
                className="rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
              >
                Dismiss
              </button>
            </div>
          </li>
        ))}
      </ul>

      {errorMsg && (
        <p role="alert" className="text-xs text-red-700 dark:text-red-300">
          {errorMsg}
        </p>
      )}
    </section>
  );
}

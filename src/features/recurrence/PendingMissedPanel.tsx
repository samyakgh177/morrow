import { useState } from "react";
import { AlertCircle, RefreshCw } from "lucide-react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, type TaskExecution } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useSetRecurringOccurrenceStatusMutation } from "./recurrence-queries";

export function PendingMissedPanel({ prompts }: { prompts: TaskExecution[] }) {
  const queryClient = useQueryClient();
  const statusMutation = useSetRecurringOccurrenceStatusMutation();
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [isRefreshing, setIsRefreshing] = useState(false);

  if (prompts.length === 0) {
    return null;
  }

  const hasMoreCap = prompts.length >= 100;

  const handleResolve = async (occurrenceId: string, status: "done" | "missed" | "skipped") => {
    setErrorMsg(null);
    try {
      await statusMutation.mutateAsync({ occurrenceId, status });
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to update missed occurrence."));
    }
  };

  const handleRefresh = async () => {
    setErrorMsg(null);
    setIsRefreshing(true);
    try {
      const result = await commands.evaluateRecurrence();
      queryClient.setQueryData(queryKeys.pendingMissedPrompts, result.pendingMissedPrompts);
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to refresh missed occurrences."));
    } finally {
      setIsRefreshing(false);
    }
  };

  return (
    <section
      aria-label="Pending Missed Recurring Prompts"
      className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-4"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-amber-700 dark:text-amber-300" />
          <div>
            <h2 className="text-sm font-semibold text-[var(--text-primary)]">
              Missed Recurring Occurrences ({prompts.length})
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              Choose whether to complete, keep missed, or skip past occurrences with the &ldquo;ask&rdquo; policy.
            </p>
          </div>
        </div>
        {hasMoreCap && (
          <button
            type="button"
            disabled={isRefreshing}
            onClick={handleRefresh}
            className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium"
          >
            <RefreshCw className={`h-3 w-3 ${isRefreshing ? "animate-spin" : ""}`} />
            Refresh
          </button>
        )}
      </div>

      {hasMoreCap && (
        <p className="mt-2 rounded-lg bg-[var(--bg-surface)]/80 px-3 py-1.5 text-xs text-amber-800 dark:text-amber-200">
          Showing the first 100 pending missed occurrences. Resolve prompts or refresh to load additional items.
        </p>
      )}

      {errorMsg && (
        <p role="alert" className="mt-2 text-xs text-red-700 dark:text-red-300">
          {errorMsg}
        </p>
      )}

      <ul className="mt-3 space-y-2">
        {prompts.map((occ) => (
          <li
            key={occ.id}
            className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
          >
            <div className="min-w-0">
              <p className="truncate text-sm font-medium">{occ.title}</p>
              <p className="text-xs text-[var(--text-secondary)]">
                Scheduled: {occ.scheduledDate ?? occ.originalDate}
              </p>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={statusMutation.isPending}
                onClick={() => handleResolve(occ.id, "done")}
                className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
              >
                Complete
              </button>
              <button
                type="button"
                disabled={statusMutation.isPending}
                onClick={() => handleResolve(occ.id, "missed")}
                className="rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
              >
                Keep Missed
              </button>
              <button
                type="button"
                disabled={statusMutation.isPending}
                onClick={() => handleResolve(occ.id, "skipped")}
                className="rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
              >
                Skip
              </button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

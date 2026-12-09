import { useRef, useState } from "react";
import { Pause, Pencil, Play, Plus, Repeat, Square, Trash2 } from "lucide-react";
import type { RecurringSeriesView, RecurringTask, RecurringTaskStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useDeleteSeriesMutation,
  useEndSeriesMutation,
  usePauseSeriesMutation,
  useRecurringSeriesListQuery,
  useResumeSeriesMutation,
} from "./recurrence-queries";

function describeRule(series: RecurringSeriesView): string {
  const { rule } = series;
  const every = rule.intervalValue > 1 ? `Every ${rule.intervalValue} ` : "Every ";
  switch (rule.frequency) {
    case "daily":
      return rule.weekdays.length > 0
        ? `${every}day(s) on ${rule.weekdays.join(", ")}`
        : rule.intervalValue > 1
          ? `Every ${rule.intervalValue} days`
          : "Daily";
    case "weekly":
      return `${rule.intervalValue > 1 ? `Every ${rule.intervalValue} weeks` : "Weekly"}${
        rule.weekdays.length > 0 ? ` (${rule.weekdays.join(", ")})` : ""
      }`;
    case "monthly":
      return `${rule.intervalValue > 1 ? `Every ${rule.intervalValue} months` : "Monthly"} (${
        rule.monthLastDay ? "last day" : `day ${rule.monthDay ?? "start"}`
      })`;
    case "yearly":
      return rule.intervalValue > 1 ? `Every ${rule.intervalValue} years` : "Yearly";
    case "interval":
      return `Every ${rule.intervalValue} day(s)`;
  }
}

export function RecurringPage() {
  const [statusFilter, setStatusFilter] = useState<RecurringTaskStatus | "all">("all");
  const [actionError, setActionError] = useState<string | null>(null);
  const [deletingSeries, setDeletingSeries] = useState<RecurringTask | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const deleteDialogRef = useRef<HTMLDivElement>(null);
  const cancelDeleteBtnRef = useRef<HTMLButtonElement>(null);
  const openRecurringModal = useUiStore((s) => s.openRecurringModal);

  const {
    data: seriesList = [],
    isLoading,
    error: loadError,
  } = useRecurringSeriesListQuery(false, statusFilter === "all" ? null : statusFilter);

  const pauseMutation = usePauseSeriesMutation();
  const resumeMutation = useResumeSeriesMutation();
  const endMutation = useEndSeriesMutation();
  const deleteMutation = useDeleteSeriesMutation();

  const isBusy =
    pauseMutation.isPending ||
    resumeMutation.isPending ||
    endMutation.isPending ||
    deleteMutation.isPending;

  useModalFocusTrap({
    isOpen: deletingSeries !== null,
    isBusy: deleteMutation.isPending,
    onClose: () => {
      setDeletingSeries(null);
      setDeleteError(null);
    },
    containerRef: deleteDialogRef,
    initialFocusRef: cancelDeleteBtnRef,
  });

  const runAction = async (fn: () => Promise<unknown>, fallback: string) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, fallback));
    }
  };

  return (
    <section className="mx-auto max-w-3xl space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <Repeat className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Recurring Tasks</h1>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            Reusable schedules generating independent daily occurrences without rollover.
          </p>
        </div>

        <button
          type="button"
          onClick={() => openRecurringModal({ mode: "create" })}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)]"
        >
          <Plus className="h-3.5 w-3.5" />
          New Recurring Task
        </button>
      </header>

      <div className="flex flex-wrap gap-2">
        {(["all", "active", "paused", "ended"] as const).map((status) => (
          <button
            key={status}
            type="button"
            onClick={() => setStatusFilter(status)}
            className={`rounded-lg border px-3 py-1 text-xs font-medium capitalize ${
              statusFilter === status
                ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
            }`}
          >
            {status}
          </button>
        ))}
      </div>

      {actionError && (
        <p
          role="alert"
          className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {actionError}
        </p>
      )}

      {isLoading ? (
        <p className="text-sm text-[var(--text-secondary)]">Loading recurring series…</p>
      ) : loadError ? (
        <p role="alert" className="text-sm text-red-600 dark:text-red-400">
          {getErrorMessage(loadError, "Failed to load recurring tasks.")}
        </p>
      ) : seriesList.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-center text-sm text-[var(--text-secondary)]">
          No recurring task series yet. Create one to automatically populate Today and Upcoming.
        </div>
      ) : (
        <ul className="space-y-3">
          {seriesList.map((series) => {
            const { definition, rule } = series;
            return (
              <li
                key={definition.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-sm font-semibold">{definition.title}</span>
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium capitalize text-[var(--text-secondary)]">
                        {definition.status}
                      </span>
                      <span className="rounded-full border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        Missed: {definition.missedPolicy.replace(/_/g, " ")}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-[var(--text-secondary)]">
                      {describeRule(series)} · Starts {rule.startDate}
                      {rule.endDate ? ` · Ends ${rule.endDate}` : ""}
                      {rule.maxOccurrences ? ` · Max ${rule.maxOccurrences}` : ""} · {rule.timezone}
                    </p>
                  </div>

                  <div className="flex shrink-0 items-center gap-1">
                    {definition.status === "active" && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          runAction(
                            () => pauseMutation.mutateAsync(definition.id),
                            "Failed to pause series.",
                          )
                        }
                        aria-label={`Pause "${definition.title}"`}
                        title="Pause series"
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pause className="h-3.5 w-3.5" />
                      </button>
                    )}

                    {definition.status === "paused" && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          runAction(
                            () => resumeMutation.mutateAsync(definition.id),
                            "Failed to resume series.",
                          )
                        }
                        aria-label={`Resume "${definition.title}"`}
                        title="Resume series"
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Play className="h-3.5 w-3.5" />
                      </button>
                    )}

                    {definition.status !== "ended" && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() =>
                          runAction(
                            () => endMutation.mutateAsync(definition.id),
                            "Failed to end series.",
                          )
                        }
                        aria-label={`End "${definition.title}"`}
                        title="End series"
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Square className="h-3.5 w-3.5" />
                      </button>
                    )}

                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={() =>
                        openRecurringModal({
                          mode: "edit",
                          recurringTaskId: definition.id,
                          scope: "entire_series_future_only",
                        })
                      }
                      aria-label={`Edit "${definition.title}"`}
                      title="Edit series (future only)"
                      className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <Pencil className="h-3.5 w-3.5" />
                    </button>

                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={() => {
                        setDeleteError(null);
                        setDeletingSeries(definition);
                      }}
                      aria-label={`Delete "${definition.title}"`}
                      title="Delete series"
                      className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-red-500/10 hover:text-red-600"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      {deletingSeries && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget && !deleteMutation.isPending) {
              setDeletingSeries(null);
              setDeleteError(null);
            }
          }}
        >
          <div
            ref={deleteDialogRef}
            role="dialog"
            aria-modal="true"
            aria-label="Delete recurring series"
            tabIndex={-1}
            className="w-full max-w-md space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-2xl"
          >
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              Delete &ldquo;{deletingSeries.title}&rdquo;?
            </h2>
            <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
              Eligibility uses each occurrence&apos;s <strong>original recurrence date</strong>, not
              its current scheduled date. Past original occurrences are preserved even if
              rescheduled into the future. Eligible future unworked{" "}
              <code className="rounded bg-[var(--bg-muted)] px-1 py-0.5">todo</code> occurrences
              are removed, while future occurrences with time logs or other work history (in
              progress, completed, skipped, missed, or cancelled) are preserved.
            </p>

            {deleteError && (
              <div
                role="alert"
                className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
              >
                {deleteError}
              </div>
            )}

            <div className="flex justify-end gap-2">
              <button
                ref={cancelDeleteBtnRef}
                type="button"
                disabled={deleteMutation.isPending}
                onClick={() => {
                  setDeletingSeries(null);
                  setDeleteError(null);
                }}
                className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={deleteMutation.isPending}
                onClick={async () => {
                  setDeleteError(null);
                  try {
                    await deleteMutation.mutateAsync(deletingSeries.id);
                    setDeletingSeries(null);
                  } catch (err) {
                    setDeleteError(getErrorMessage(err, "Failed to delete series."));
                  }
                }}
                className="rounded-lg bg-red-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
              >
                {deleteMutation.isPending ? "Deleting…" : "Confirm Delete"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

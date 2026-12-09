import { useEffect, useRef, useState } from "react";
import { Repeat, X } from "lucide-react";
import type { Priority, RecurrenceEditScope } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { useUpdateRecurringOccurrenceMutation } from "./recurrence-queries";

export function RecurringEditScopeModal() {
  const occurrence = useUiStore((s) => s.editingRecurringOccurrence);
  const closeModal = useUiStore((s) => s.closeRecurringOccurrenceEdit);
  const openRecurringModal = useUiStore((s) => s.openRecurringModal);

  const updateOccurrenceMutation = useUpdateRecurringOccurrenceMutation();

  const [scope, setScope] = useState<RecurrenceEditScope>("this_occurrence_only");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<Priority>("medium");
  const [scheduledDate, setScheduledDate] = useState("");
  const [plannedStart, setPlannedStart] = useState("");
  const [plannedEnd, setPlannedEnd] = useState("");
  const [estimatedMinutes, setEstimatedMinutes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const titleInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = occurrence !== null;

  useModalFocusTrap({
    isOpen,
    isBusy: updateOccurrenceMutation.isPending,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: titleInputRef,
  });

  useEffect(() => {
    if (!occurrence) {
      setFormError(null);
      return;
    }
    setScope("this_occurrence_only");
    setTitle(occurrence.title);
    setDescription(occurrence.description ?? "");
    setPriority(occurrence.priority);
    setScheduledDate(occurrence.scheduledDate ?? "");
    setPlannedStart(occurrence.plannedStart ?? "");
    setPlannedEnd(occurrence.plannedEnd ?? "");
    setEstimatedMinutes(
      occurrence.estimatedMinutes !== null ? String(occurrence.estimatedMinutes) : "",
    );
    setFormError(null);
  }, [occurrence]);

  if (!occurrence) {
    return null;
  }

  const handleContinueSeriesScope = (nextScope: "this_and_future" | "entire_series_future_only") => {
    if (!occurrence.recurringTaskId) return;
    const anchor = occurrence.originalDate ?? occurrence.scheduledDate;
    closeModal();
    openRecurringModal({
      mode: "edit",
      recurringTaskId: occurrence.recurringTaskId,
      scope: nextScope,
      anchorDate: anchor,
    });
  };

  const handleSaveSingle = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (scope !== "this_occurrence_only") {
      handleContinueSeriesScope(scope);
      return;
    }

    const parsedEst = estimatedMinutes.trim()
      ? Number.parseInt(estimatedMinutes.trim(), 10)
      : null;

    try {
      await updateOccurrenceMutation.mutateAsync({
        occurrenceId: occurrence.id,
        title: title.trim(),
        description: description.trim() || null,
        priority,
        scheduledDate: scheduledDate.trim() || undefined,
        plannedStart: plannedStart.trim() || null,
        plannedEnd: plannedEnd.trim() || null,
        estimatedMinutes: parsedEst,
      });
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to update recurring occurrence."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[1px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !updateOccurrenceMutation.isPending) {
          closeModal();
        }
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="edit-scope-heading"
        tabIndex={-1}
        className="w-full max-w-md rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-2xl"
      >
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Repeat className="h-4 w-4 text-[var(--accent)]" />
            <h2 id="edit-scope-heading" className="text-sm font-semibold">
              Edit Recurring Occurrence
            </h2>
          </div>
          <button
            type="button"
            disabled={updateOccurrenceMutation.isPending}
            onClick={closeModal}
            aria-label="Close edit scope dialog"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <fieldset className="mt-3 space-y-1.5">
          <legend className="text-xs font-medium text-[var(--text-secondary)]">Edit scope</legend>
          {(
            [
              ["this_occurrence_only", "This occurrence only"],
              ["this_and_future", "This and future occurrences"],
              ["entire_series_future_only", "Entire series, future only"],
            ] as const
          ).map(([value, label]) => (
            <label
              key={value}
              className="flex cursor-pointer items-center gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            >
              <input
                type="radio"
                name="recurrence-edit-scope"
                value={value}
                checked={scope === value}
                onChange={() => setScope(value)}
              />
              <span>{label}</span>
            </label>
          ))}
        </fieldset>

        <form onSubmit={handleSaveSingle} className="mt-4 space-y-3">
          {scope === "this_occurrence_only" ? (
            <>
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Title</span>
                <input
                  ref={titleInputRef}
                  type="text"
                  required
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                />
              </label>

              <div className="grid grid-cols-2 gap-2.5">
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Scheduled date</span>
                  <input
                    type="date"
                    value={scheduledDate}
                    onChange={(e) => setScheduledDate(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                  />
                </label>

                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Priority</span>
                  <select
                    value={priority}
                    onChange={(e) => setPriority(e.target.value as Priority)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                  >
                    <option value="low">Low</option>
                    <option value="medium">Medium</option>
                    <option value="high">High</option>
                    <option value="urgent">Urgent</option>
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-3 gap-2">
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Start</span>
                  <input
                    type="time"
                    value={plannedStart}
                    onChange={(e) => setPlannedStart(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">End</span>
                  <input
                    type="time"
                    value={plannedEnd}
                    onChange={(e) => setPlannedEnd(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Est. min</span>
                  <input
                    type="number"
                    min={1}
                    value={estimatedMinutes}
                    onChange={(e) => setEstimatedMinutes(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                  />
                </label>
              </div>
            </>
          ) : (
            <p className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs text-[var(--text-secondary)]">
              {scope === "this_and_future"
                ? `Continue to edit the series definition and all work-free occurrences from ${
                    occurrence.originalDate ?? occurrence.scheduledDate ?? "this date"
                  } onward.`
                : "Continue to edit the series definition and all future work-free occurrences from Today onward."}
            </p>
          )}

          {formError && (
            <p
              role="alert"
              className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {formError}
            </p>
          )}

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              disabled={updateOccurrenceMutation.isPending}
              onClick={closeModal}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={updateOccurrenceMutation.isPending}
              className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
            >
              {scope === "this_occurrence_only"
                ? updateOccurrenceMutation.isPending
                  ? "Saving..."
                  : "Save Occurrence"
                : "Continue to Series Editor"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

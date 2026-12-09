import { useEffect, useRef, useState } from "react";
import { Pencil, RotateCcw, Trash2, X } from "lucide-react";
import type { HabitLog, HabitLogStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useDeleteHabitLogMutation,
  useHabitLogsQuery,
  useLogHabitMutation,
  useRestoreHabitLogMutation,
  useUpdateHabitLogMutation,
} from "./habit-queries";

export function HabitLogModal() {
  const modal = useUiStore((s) => s.habitLogModal);
  const closeModal = useUiStore((s) => s.closeHabitLogModal);

  const [logDate, setLogDate] = useState("");
  const [status, setStatus] = useState<HabitLogStatus>("completed");
  const [numericValue, setNumericValue] = useState("");
  const [durationSeconds, setDurationSeconds] = useState("");
  const [note, setNote] = useState("");
  const [editingLog, setEditingLog] = useState<HabitLog | null>(null);
  const [editValue, setEditValue] = useState("");
  const [editNote, setEditNote] = useState("");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const firstInputRef = useRef<HTMLInputElement | null>(null);

  const logMutation = useLogHabitMutation();
  const updateLogMutation = useUpdateHabitLogMutation();
  const deleteLogMutation = useDeleteHabitLogMutation();
  const restoreLogMutation = useRestoreHabitLogMutation();

  const isOpen = modal !== null;
  const isBusy =
    logMutation.isPending ||
    updateLogMutation.isPending ||
    deleteLogMutation.isPending ||
    restoreLogMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: firstInputRef,
  });

  useEffect(() => {
    if (!modal) {
      setFormError(null);
      setEditingLog(null);
      return;
    }
    setLogDate(modal.defaultDate);
    setStatus("completed");
    setNumericValue("");
    setDurationSeconds("");
    setNote("");
    setEditingLog(null);
    setIncludeDeleted(false);
    setFormError(null);
  }, [modal]);

  const {
    data: dayLogs = [],
    isLoading: isLogsLoading,
    isError: isLogsError,
    error: logsError,
    refetch: refetchLogs,
  } = useHabitLogsQuery(
    {
      habitId: modal?.habit.id ?? "",
      dateFrom: logDate || undefined,
      dateTo: logDate || undefined,
      includeDeleted,
    },
    Boolean(modal && logDate),
  );

  if (!modal) {
    return null;
  }

  const { habit } = modal;

  const handleLogSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (!logDate) {
      setFormError("Log date is required.");
      return;
    }

    let parsedNumeric: number | null = null;
    let parsedDuration: number | null = null;

    if (status === "completed") {
      if (habit.trackingType === "numeric") {
        parsedNumeric = Number.parseFloat(numericValue.trim());
        if (!Number.isFinite(parsedNumeric) || parsedNumeric < 0) {
          setFormError("Enter a valid numeric value (>= 0).");
          return;
        }
      } else if (habit.trackingType === "duration") {
        parsedDuration = Number.parseInt(durationSeconds.trim(), 10);
        if (!Number.isFinite(parsedDuration) || parsedDuration < 0) {
          setFormError("Enter a valid duration in seconds (>= 0).");
          return;
        }
      }
    }

    try {
      await logMutation.mutateAsync({
        habitId: habit.id,
        logDate,
        status,
        numericValue: parsedNumeric,
        durationSeconds: parsedDuration,
        note: note.trim() || null,
      });
      setNumericValue("");
      setDurationSeconds("");
      setNote("");
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to log habit entry."));
    }
  };

  const handleSaveEdit = async (log: HabitLog) => {
    setFormError(null);
    try {
      await updateLogMutation.mutateAsync({
        id: log.id,
        expectedVersion: log.version,
        numericValue:
          habit.trackingType === "numeric" && log.status === "completed"
            ? Number.parseFloat(editValue.trim())
            : undefined,
        durationSeconds:
          habit.trackingType === "duration" && log.status === "completed"
            ? Number.parseInt(editValue.trim(), 10)
            : undefined,
        note: editNote.trim() || null,
      });
      setEditingLog(null);
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to update habit log."));
    }
  };

  const activeLogs = dayLogs.filter((l) => l.deletedAt === null);
  const numericTotal = activeLogs
    .filter((l) => l.status === "completed" && l.numericValue !== null)
    .reduce((acc, l) => acc + (l.numericValue ?? 0), 0);
  const durationTotal = activeLogs
    .filter((l) => l.status === "completed" && l.durationSeconds !== null)
    .reduce((acc, l) => acc + (l.durationSeconds ?? 0), 0);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          closeModal();
        }
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={`Log ${habit.name}`}
        className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl"
      >
        <div className="flex items-center justify-between gap-2">
          <div>
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              Log: {habit.name}
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              Type: {habit.trackingType}
              {habit.targetValue !== null
                ? ` · Target: ${habit.targetValue}${habit.unit ? ` ${habit.unit}` : ""}`
                : ""}
            </p>
          </div>
          <button
            type="button"
            disabled={isBusy}
            onClick={closeModal}
            aria-label="Close habit log dialog"
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleLogSubmit} className="mt-4 space-y-3">
          <div className="grid grid-cols-2 gap-3">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Log date</span>
              <input
                ref={firstInputRef}
                type="date"
                required
                value={logDate}
                onChange={(e) => setLogDate(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Status</span>
              <select
                value={status}
                onChange={(e) => setStatus(e.target.value as HabitLogStatus)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              >
                <option value="completed">Completed</option>
                <option value="skipped">Skipped</option>
                <option value="rest">Rest</option>
              </select>
            </label>
          </div>

          {status === "completed" && habit.trackingType === "numeric" && (
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">
                Value{habit.unit ? ` (${habit.unit})` : ""}
              </span>
              <input
                type="number"
                step="any"
                min={0}
                required
                value={numericValue}
                onChange={(e) => setNumericValue(e.target.value)}
                placeholder="e.g. 0.5"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          )}

          {status === "completed" && habit.trackingType === "duration" && (
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Duration (seconds)</span>
              <input
                type="number"
                min={0}
                required
                value={durationSeconds}
                onChange={(e) => setDurationSeconds(e.target.value)}
                placeholder="e.g. 600"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          )}

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Note (optional)</span>
            <input
              type="text"
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder="Optional reflection"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            />
          </label>

          {formError && (
            <p
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {formError}
            </p>
          )}

          <div className="flex justify-end">
            <button
              type="submit"
              disabled={isBusy}
              className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
            >
              Record Entry
            </button>
          </div>
        </form>

        <div className="mt-5 border-t border-[var(--border-subtle)] pt-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <h3 className="font-semibold text-[var(--text-primary)]">
              Entries for {logDate} ({dayLogs.length})
            </h3>
            <div className="flex items-center gap-3">
              {habit.trackingType === "numeric" && (
                <span className="text-[var(--text-secondary)]">
                  Total: {numericTotal}
                  {habit.unit ? ` ${habit.unit}` : ""}
                </span>
              )}
              {habit.trackingType === "duration" && (
                <span className="text-[var(--text-secondary)]">
                  Total: {durationTotal}s
                </span>
              )}
              <label className="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
                <input
                  type="checkbox"
                  checked={includeDeleted}
                  onChange={(e) => setIncludeDeleted(e.target.checked)}
                />
                <span>Show deleted entries</span>
              </label>
            </div>
          </div>

          {isLogsLoading ? (
            <p className="mt-2 text-xs text-[var(--text-secondary)]">Loading logs…</p>
          ) : isLogsError ? (
            <div
              role="alert"
              className="mt-2 flex items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              <span>{getErrorMessage(logsError, "Failed to load habit logs.")}</span>
              <button
                type="button"
                onClick={() => void refetchLogs()}
                className="rounded border border-red-400/60 px-2 py-0.5 text-[11px] font-medium hover:bg-red-500/10"
              >
                Retry
              </button>
            </div>
          ) : dayLogs.length === 0 ? (
            <p className="mt-2 text-xs text-[var(--text-secondary)]">
              No entries recorded for {logDate}.
            </p>
          ) : (
            <ul className="mt-2 space-y-2">
              {dayLogs.map((log) => {
                const isDeleted = log.deletedAt !== null;
                return (
                <li
                  key={log.id}
                  className={`rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 text-xs ${
                    isDeleted ? "opacity-65" : ""
                  }`}
                >
                  {editingLog?.id === log.id ? (
                    <div className="space-y-2">
                      {log.status === "completed" && habit.trackingType !== "boolean" && (
                        <input
                          type="number"
                          step="any"
                          min={0}
                          aria-label="Edit log value"
                          value={editValue}
                          onChange={(e) => setEditValue(e.target.value)}
                          className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                        />
                      )}
                      <input
                        type="text"
                        aria-label="Edit log note"
                        value={editNote}
                        onChange={(e) => setEditNote(e.target.value)}
                        placeholder="Note"
                        className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                      />
                      <div className="flex justify-end gap-1.5">
                        <button
                          type="button"
                          onClick={() => setEditingLog(null)}
                          className="rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px]"
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleSaveEdit(log)}
                          className="rounded bg-[var(--accent)] px-2 py-1 text-[11px] text-[var(--accent-foreground)]"
                        >
                          Save
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div className="flex items-center justify-between gap-2">
                      <div>
                        <span className="font-medium capitalize text-[var(--text-primary)]">
                          {log.status}
                        </span>
                        {isDeleted && (
                          <span className="ml-2 rounded-full bg-red-500/15 px-1.5 py-0.5 text-[10px] font-medium text-red-700 dark:text-red-300">
                            Deleted
                          </span>
                        )}
                        {log.numericValue !== null && (
                          <span className="ml-2 text-[var(--text-secondary)]">
                            {log.numericValue}
                            {habit.unit ? ` ${habit.unit}` : ""}
                          </span>
                        )}
                        {log.durationSeconds !== null && (
                          <span className="ml-2 text-[var(--text-secondary)]">
                            {log.durationSeconds}s
                          </span>
                        )}
                        {log.note && (
                          <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                            {log.note}
                          </p>
                        )}
                      </div>
                      <div className="flex items-center gap-1">
                        {isDeleted ? (
                          <button
                            type="button"
                            aria-label="Restore log entry"
                            disabled={isBusy}
                            onClick={async () => {
                              setFormError(null);
                              try {
                                await restoreLogMutation.mutateAsync({
                                  id: log.id,
                                  expectedVersion: log.version,
                                });
                              } catch (err) {
                                setFormError(
                                  getErrorMessage(err, "Failed to restore habit log."),
                                );
                              }
                            }}
                            className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                          >
                            <RotateCcw className="h-3 w-3" />
                            Restore
                          </button>
                        ) : (
                          <>
                            <button
                              type="button"
                              aria-label="Edit log entry"
                              onClick={() => {
                                setEditingLog(log);
                                setEditValue(
                                  log.numericValue !== null
                                    ? String(log.numericValue)
                                    : log.durationSeconds !== null
                                      ? String(log.durationSeconds)
                                      : "",
                                );
                                setEditNote(log.note ?? "");
                              }}
                              className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                            >
                              <Pencil className="h-3.5 w-3.5" />
                            </button>
                            <button
                              type="button"
                              aria-label="Delete log entry"
                              disabled={isBusy}
                              onClick={async () => {
                                setFormError(null);
                                try {
                                  await deleteLogMutation.mutateAsync({
                                    id: log.id,
                                    expectedVersion: log.version,
                                  });
                                } catch (err) {
                                  setFormError(
                                    getErrorMessage(err, "Failed to delete habit log."),
                                  );
                                }
                              }}
                              className="rounded p-1 text-red-600 hover:bg-red-500/10 dark:text-red-300"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          </>
                        )}
                      </div>
                    </div>
                  )}
                </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>
    </div>
  );
}

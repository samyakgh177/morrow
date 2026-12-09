import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clock, Pencil, Plus, Trash2, X } from "lucide-react";
import { commands, type TaskTimeLog } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import {
  computeElapsedSeconds,
  configuredLocalInputToUtcIso,
  formatElapsedDuration,
  formatSummaryDuration,
  formatTimestampInTimeZone,
  utcIsoToConfiguredLocalInput,
} from "./time-format";
import {
  useCreateManualTimeLogMutation,
  useDeleteManualTimeLogMutation,
  useTaskTimeSummaryQuery,
  useUpdateManualTimeLogMutation,
} from "./timer-queries";
import { useModalFocusTrap } from "./useModalFocusTrap";

export function TaskTimeLogsDrawer() {
  const taskId = useUiStore((s) => s.timeLogsTaskId);
  const closeDrawer = useUiStore((s) => s.closeTaskTimeLogs);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });
  const timeZone = settings?.timezone ?? "UTC";

  const { data: summary, isLoading, error: loadError } = useTaskTimeSummaryQuery(taskId);
  const { data: task } = useQuery({
    queryKey: [...queryKeys.tasks, "detail", taskId],
    queryFn: () => commands.getTask(taskId!),
    enabled: taskId !== null,
  });

  const createMutation = useCreateManualTimeLogMutation();
  const updateMutation = useUpdateManualTimeLogMutation();
  const deleteMutation = useDeleteManualTimeLogMutation();

  const [nowMs, setNowMs] = useState(() => Date.now());
  const [startLocal, setStartLocal] = useState("");
  const [endLocal, setEndLocal] = useState("");
  const [noteInput, setNoteInput] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);

  const [editingLogId, setEditingLogId] = useState<string | null>(null);
  const [editInitialStartLocal, setEditInitialStartLocal] = useState("");
  const [editInitialEndLocal, setEditInitialEndLocal] = useState("");
  const [editStartLocal, setEditStartLocal] = useState("");
  const [editEndLocal, setEditEndLocal] = useState("");
  const [editInitialNote, setEditInitialNote] = useState("");
  const [editNote, setEditNote] = useState("");
  const [editClearNote, setEditClearNote] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);
  const [rowError, setRowError] = useState<string | null>(null);

  const drawerRef = useRef<HTMLDivElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);

  const isOpen = taskId !== null;
  const isBusy =
    createMutation.isPending || updateMutation.isPending || deleteMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeDrawer,
    containerRef: drawerRef,
    initialFocusRef: closeButtonRef,
  });

  useEffect(() => {
    if (!isOpen) {
      setStartLocal("");
      setEndLocal("");
      setNoteInput("");
      setCreateError(null);
      setEditingLogId(null);
      setEditError(null);
      setRowError(null);
      return undefined;
    }
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [isOpen]);

  if (!taskId) {
    return null;
  }

  const activeSessionSeconds = summary?.activeTimer
    ? computeElapsedSeconds(summary.activeTimer.startAt, nowMs)
    : null;
  const canAddManualEntry =
    task === undefined || (task.deletedAt === null && (task.status === "todo" || task.status === "in_progress"));

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreateError(null);

    const parsedStart = configuredLocalInputToUtcIso(startLocal, timeZone);
    if (!parsedStart.ok) {
      setCreateError(parsedStart.error);
      return;
    }
    const parsedEnd = configuredLocalInputToUtcIso(endLocal, timeZone);
    if (!parsedEnd.ok) {
      setCreateError(parsedEnd.error);
      return;
    }

    const startMs = Date.parse(parsedStart.utcIso);
    const endMs = Date.parse(parsedEnd.utcIso);
    const currentMs = Date.now();
    if (startMs > currentMs || endMs > currentMs) {
      setCreateError("Manual time entries cannot have start or end timestamps in the future.");
      return;
    }
    if (endMs <= startMs || Math.floor((endMs - startMs) / 1000) < 1) {
      setCreateError("Manual time entries must be at least 1 second long.");
      return;
    }

    try {
      await createMutation.mutateAsync({
        taskExecutionId: taskId,
        startAt: parsedStart.utcIso,
        endAt: parsedEnd.utcIso,
        note: noteInput.trim() || null,
      });
      setStartLocal("");
      setEndLocal("");
      setNoteInput("");
    } catch (err) {
      setCreateError(getErrorMessage(err, "Failed to log manual time entry."));
    }
  };

  const beginEdit = (log: TaskTimeLog) => {
    setEditError(null);
    setRowError(null);
    const initialStart = utcIsoToConfiguredLocalInput(log.startAt, timeZone);
    const initialEnd = log.endAt ? utcIsoToConfiguredLocalInput(log.endAt, timeZone) : "";
    const initialNote = log.note ?? "";
    setEditingLogId(log.id);
    setEditInitialStartLocal(initialStart);
    setEditInitialEndLocal(initialEnd);
    setEditStartLocal(initialStart);
    setEditEndLocal(initialEnd);
    setEditInitialNote(initialNote);
    setEditNote(initialNote);
    setEditClearNote(false);
  };

  const handleSaveEdit = async (e: React.FormEvent, log: TaskTimeLog) => {
    e.preventDefault();
    setEditError(null);

    let nextStartAt: string | undefined;
    let nextEndAt: string | undefined;

    if (editStartLocal !== editInitialStartLocal) {
      const parsedStart = configuredLocalInputToUtcIso(editStartLocal, timeZone);
      if (!parsedStart.ok) {
        setEditError(parsedStart.error);
        return;
      }
      nextStartAt = parsedStart.utcIso;
    }

    if (editEndLocal !== editInitialEndLocal) {
      const parsedEnd = configuredLocalInputToUtcIso(editEndLocal, timeZone);
      if (!parsedEnd.ok) {
        setEditError(parsedEnd.error);
        return;
      }
      nextEndAt = parsedEnd.utcIso;
    }

    const effectiveStartMs = Date.parse(nextStartAt ?? log.startAt);
    const effectiveEndMs = Date.parse(nextEndAt ?? log.endAt ?? "");
    const currentMs = Date.now();

    if (effectiveStartMs > currentMs || effectiveEndMs > currentMs) {
      setEditError("Manual time entries cannot have start or end timestamps in the future.");
      return;
    }
    if (
      !Number.isFinite(effectiveEndMs) ||
      effectiveEndMs <= effectiveStartMs ||
      Math.floor((effectiveEndMs - effectiveStartMs) / 1000) < 1
    ) {
      setEditError("Manual time entries must be at least 1 second long.");
      return;
    }

    const trimmedEditNote = editNote.trim();
    const notePatch: string | null | undefined = editClearNote
      ? null
      : editNote !== editInitialNote
        ? trimmedEditNote === ""
          ? null
          : trimmedEditNote
        : undefined;

    try {
      await updateMutation.mutateAsync({
        id: log.id,
        expectedVersion: log.version,
        ...(nextStartAt !== undefined ? { startAt: nextStartAt } : {}),
        ...(nextEndAt !== undefined ? { endAt: nextEndAt } : {}),
        ...(notePatch !== undefined ? { note: notePatch } : {}),
      });
      setEditingLogId(null);
    } catch (err) {
      setEditError(getErrorMessage(err, "Failed to update manual time entry."));
    }
  };

  const handleDelete = async (log: TaskTimeLog) => {
    setRowError(null);
    try {
      await deleteMutation.mutateAsync({
        id: log.id,
        expectedVersion: log.version,
      });
    } catch (err) {
      setRowError(getErrorMessage(err, "Failed to delete manual time entry."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40 backdrop-blur-[1px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          closeDrawer();
        }
      }}
    >
      <div
        ref={drawerRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="time-logs-drawer-heading"
        tabIndex={-1}
        className="flex h-full w-full max-w-lg flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl"
      >
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <Clock className="h-4 w-4 text-[var(--accent)]" />
              <h2 id="time-logs-drawer-heading" className="truncate text-base font-semibold">
                {task ? task.title : "Task Time Logs"}
              </h2>
            </div>
            <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
              Times shown in configured timezone: <span className="font-medium">{timeZone}</span>
            </p>
          </div>
          <button
            ref={closeButtonRef}
            type="button"
            disabled={isBusy}
            onClick={closeDrawer}
            aria-label="Close time logs drawer"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="grid grid-cols-2 gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-5 py-3">
          <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2">
            <p className="text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
              Current session
            </p>
            <p aria-live="off" className="mt-0.5 font-mono text-sm font-semibold">
              {activeSessionSeconds !== null
                ? formatElapsedDuration(activeSessionSeconds)
                : "Not running"}
            </p>
          </div>
          <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2">
            <p className="text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
              Logged total
            </p>
            <p className="mt-0.5 text-sm font-semibold">
              {summary ? formatSummaryDuration(summary.accumulatedClosedSeconds) : "—"}
            </p>
          </div>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto px-5 py-4">
          {canAddManualEntry && (
            <form
              onSubmit={handleCreate}
              className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5"
            >
              <div className="flex items-center gap-1.5 text-xs font-semibold">
                <Plus className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>Add Manual Time Entry</span>
              </div>

              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Start</span>
                  <input
                    type="datetime-local"
                    step="0.001"
                    required
                    value={startLocal}
                    onChange={(e) => setStartLocal(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                  />
                </label>

                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">End</span>
                  <input
                    type="datetime-local"
                    step="0.001"
                    required
                    value={endLocal}
                    onChange={(e) => setEndLocal(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                  />
                </label>
              </div>

              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Note (optional)</span>
                <input
                  type="text"
                  value={noteInput}
                  onChange={(e) => setNoteInput(e.target.value)}
                  placeholder="What did you work on?"
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                />
              </label>

              {createError && (
                <p
                  role="alert"
                  className="rounded-lg border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-xs text-red-700 dark:text-red-300"
                >
                  {createError}
                </p>
              )}

              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={createMutation.isPending}
                  className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
                >
                  {createMutation.isPending ? "Saving..." : "Log Time"}
                </button>
              </div>
            </form>
          )}

          {rowError && (
            <p
              role="alert"
              className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {rowError}
            </p>
          )}

          {isLoading ? (
            <p className="text-xs text-[var(--text-secondary)]">Loading time logs...</p>
          ) : loadError ? (
            <p role="alert" className="text-xs text-red-600 dark:text-red-400">
              {getErrorMessage(loadError, "Failed to load task time logs.")}
            </p>
          ) : !summary || summary.logs.length === 0 ? (
            <p className="rounded-xl border border-dashed border-[var(--border-subtle)] px-4 py-6 text-center text-xs text-[var(--text-secondary)]">
              No time logged for this task yet. Start a focus timer or add a manual entry.
            </p>
          ) : (
            <ul className="space-y-2.5">
              {summary.logs.map((log) => {
                const isManualEntry = log.entryType === "manual";
                const isEditingThis = editingLogId === log.id;

                return (
                  <li
                    key={log.id}
                    className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium capitalize text-[var(--text-secondary)]">
                            {log.entryType}
                          </span>
                          <span className="text-xs font-semibold">
                            {log.durationSeconds !== null
                              ? formatSummaryDuration(log.durationSeconds)
                              : "Running"}
                          </span>
                        </div>
                        <p className="mt-1 font-mono text-[11px] text-[var(--text-secondary)]">
                          {formatTimestampInTimeZone(log.startAt, timeZone)} →{" "}
                          {log.endAt
                            ? formatTimestampInTimeZone(log.endAt, timeZone)
                            : "Active"}
                        </p>
                        {log.note && (
                          <p className="mt-1 text-xs text-[var(--text-primary)]">{log.note}</p>
                        )}
                      </div>

                      {isManualEntry && !isEditingThis && (
                        <div className="flex shrink-0 items-center gap-1">
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => beginEdit(log)}
                            aria-label={`Edit time log ${log.id}`}
                            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
                          >
                            <Pencil className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => handleDelete(log)}
                            aria-label={`Delete time log ${log.id}`}
                            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-red-500/10 hover:text-red-600 disabled:opacity-50"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      )}
                    </div>

                    {isManualEntry && isEditingThis && (
                      <form
                        onSubmit={(e) => handleSaveEdit(e, log)}
                        className="mt-3 space-y-2.5 border-t border-[var(--border-subtle)] pt-3"
                      >
                        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                          <label className="flex flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit Start</span>
                            <input
                              type="datetime-local"
                              step="0.001"
                              required
                              value={editStartLocal}
                              onChange={(e) => setEditStartLocal(e.target.value)}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                          <label className="flex flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit End</span>
                            <input
                              type="datetime-local"
                              step="0.001"
                              required
                              value={editEndLocal}
                              onChange={(e) => setEditEndLocal(e.target.value)}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                        </div>

                        <div className="flex items-end gap-2">
                          <label className="flex flex-1 flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit Note</span>
                            <input
                              type="text"
                              value={editNote}
                              onChange={(e) => {
                                setEditNote(e.target.value);
                                setEditClearNote(false);
                              }}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                          {log.note && (
                            <button
                              type="button"
                              onClick={() => {
                                setEditNote("");
                                setEditClearNote(true);
                              }}
                              className="rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                            >
                              Clear note
                            </button>
                          )}
                        </div>

                        {editError && (
                          <p
                            role="alert"
                            className="rounded-lg border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-xs text-red-700 dark:text-red-300"
                          >
                            {editError}
                          </p>
                        )}

                        <div className="flex justify-end gap-2">
                          <button
                            type="button"
                            disabled={updateMutation.isPending}
                            onClick={() => setEditingLogId(null)}
                            className="rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs text-[var(--text-secondary)]"
                          >
                            Cancel
                          </button>
                          <button
                            type="submit"
                            disabled={updateMutation.isPending}
                            className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
                          >
                            {updateMutation.isPending ? "Saving..." : "Save"}
                          </button>
                        </div>
                      </form>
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

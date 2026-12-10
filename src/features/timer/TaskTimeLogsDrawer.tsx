import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clock, Pencil, Plus, Trash2, X } from "lucide-react";
import { commands, type TaskTimeLog } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { usePlanSessionDetailQuery } from "../plans/plan-queries";
import {
  addMinutesToTimeString,
  computeElapsedSeconds,
  configuredDateInputForInstant,
  formatElapsedDuration,
  formatSummaryDuration,
  formatTimestampInTimeZone,
  resolveConfiguredDateAndTimeRange,
  splitConfiguredLocalInput,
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
  const { data: planSessionDetail } = usePlanSessionDetailQuery(
    task?.source === "plan" ? (task.planDaySessionId ?? undefined) : undefined,
  );
  const isClosedPlanTask =
    task?.source === "plan" && planSessionDetail?.session.status !== "active";

  const createMutation = useCreateManualTimeLogMutation();
  const updateMutation = useUpdateManualTimeLogMutation();
  const deleteMutation = useDeleteManualTimeLogMutation();

  const [nowMs, setNowMs] = useState(() => Date.now());
  const [entryDate, setEntryDate] = useState("");
  const [startTime, setStartTime] = useState("");
  const [endTime, setEndTime] = useState("");
  const [noteInput, setNoteInput] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);

  const [editingLogId, setEditingLogId] = useState<string | null>(null);
  const [editInitialDate, setEditInitialDate] = useState("");
  const [editInitialEndDate, setEditInitialEndDate] = useState("");
  const [editInitialStartTime, setEditInitialStartTime] = useState("");
  const [editInitialEndTime, setEditInitialEndTime] = useState("");
  const [editDate, setEditDate] = useState("");
  const [editStartTime, setEditStartTime] = useState("");
  const [editEndTime, setEditEndTime] = useState("");
  const [editInitialNote, setEditInitialNote] = useState("");
  const [editNote, setEditNote] = useState("");
  const [editClearNote, setEditClearNote] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);
  const [rowError, setRowError] = useState<string | null>(null);

  const drawerRef = useRef<HTMLDivElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const endTimeInputRef = useRef<HTMLInputElement | null>(null);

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
      setEntryDate("");
      setStartTime("");
      setEndTime("");
      setNoteInput("");
      setCreateError(null);
      setEditingLogId(null);
      setEditError(null);
      setRowError(null);
      return undefined;
    }
    const now = Date.now();
    setNowMs(now);
    setEntryDate(configuredDateInputForInstant(now, timeZone));
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [isOpen, timeZone]);

  if (!taskId) {
    return null;
  }

  const activeSessionSeconds = summary?.activeTimer
    ? computeElapsedSeconds(summary.activeTimer.startAt, nowMs)
    : null;
  const canAddManualEntry =
    !isClosedPlanTask &&
    (task === undefined ||
      (task.deletedAt === null && (task.status === "todo" || task.status === "in_progress")));

  const createPreview =
    entryDate && startTime && endTime
      ? resolveConfiguredDateAndTimeRange({
          date: entryDate,
          startTime,
          endTime,
          timeZone,
        })
      : null;

  const editPreview =
    editDate && editStartTime && editEndTime
      ? resolveConfiguredDateAndTimeRange({
          date: editDate,
          startTime: editStartTime,
          endTime: editEndTime,
          timeZone,
        })
      : null;

  const handleStartTimeChange = (nextStartTime: string) => {
    setStartTime(nextStartTime);
    setCreateError(null);
    if (!nextStartTime) return;

    const plus30 = addMinutesToTimeString(nextStartTime, 30);
    if (plus30) {
      setEndTime(plus30.time);
    }

    const endInput = endTimeInputRef.current;
    if (endInput) {
      endInput.focus();
      try {
        (endInput as HTMLInputElement & { showPicker?: () => void }).showPicker?.();
      } catch {
        // Ignore if browser/test environment disallows programmatic showPicker().
      }
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreateError(null);

    const resolved = resolveConfiguredDateAndTimeRange({
      date: entryDate,
      startTime,
      endTime,
      timeZone,
    });
    if (!resolved.ok) {
      setCreateError(resolved.error);
      return;
    }

    const startMs = Date.parse(resolved.startUtcIso);
    const endMs = Date.parse(resolved.endUtcIso);
    const currentMs = Date.now();
    if (startMs > currentMs || endMs > currentMs) {
      setCreateError("Manual time entries cannot have start or end timestamps in the future.");
      return;
    }

    try {
      await createMutation.mutateAsync({
        taskExecutionId: taskId,
        startAt: resolved.startUtcIso,
        endAt: resolved.endUtcIso,
        note: noteInput.trim() || null,
      });
      setStartTime("");
      setEndTime("");
      setNoteInput("");
    } catch (err) {
      setCreateError(getErrorMessage(err, "Failed to log manual time entry."));
    }
  };

  const beginEdit = (log: TaskTimeLog) => {
    setEditError(null);
    setRowError(null);
    const startParts = splitConfiguredLocalInput(
      utcIsoToConfiguredLocalInput(log.startAt, timeZone),
    );
    const endParts = log.endAt
      ? splitConfiguredLocalInput(utcIsoToConfiguredLocalInput(log.endAt, timeZone))
      : { date: startParts.date, time: "" };
    const initialNote = log.note ?? "";

    setEditingLogId(log.id);
    setEditInitialDate(startParts.date);
    setEditInitialEndDate(endParts.date);
    setEditInitialStartTime(startParts.time);
    setEditInitialEndTime(endParts.time);
    setEditDate(startParts.date);
    setEditStartTime(startParts.time);
    setEditEndTime(endParts.time);
    setEditInitialNote(initialNote);
    setEditNote(initialNote);
    setEditClearNote(false);
  };

  const handleSaveEdit = async (e: React.FormEvent, log: TaskTimeLog) => {
    e.preventDefault();
    setEditError(null);

    const startUnchanged = editDate === editInitialDate && editStartTime === editInitialStartTime;
    const resolved =
      startUnchanged && editEndTime === editInitialEndTime
        ? null
        : resolveConfiguredDateAndTimeRange({
            date: editDate,
            startTime: editStartTime,
            endTime: editEndTime,
            timeZone,
          });

    if (resolved && !resolved.ok) {
      setEditError(resolved.error);
      return;
    }

    const nextStartAt =
      !startUnchanged && resolved && resolved.ok ? resolved.startUtcIso : undefined;
    const endUnchanged =
      resolved === null ||
      (resolved.ok &&
        resolved.endDate === editInitialEndDate &&
        editEndTime === editInitialEndTime);
    const nextEndAt =
      !endUnchanged && resolved && resolved.ok ? resolved.endUtcIso : undefined;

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
        className="morrow-drawer-enter flex h-full w-full max-w-lg flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-elevated)] shadow-[var(--shadow-lg)]"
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
          {isClosedPlanTask && (
            <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-xs text-[var(--text-secondary)]">
              This task belongs to a closed plan session. Historical time logs are read-only.
            </div>
          )}
          {canAddManualEntry && (
            <form
              onSubmit={handleCreate}
              className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5"
            >
              <div className="flex items-center justify-between gap-2 text-xs font-semibold">
                <div className="flex items-center gap-1.5">
                  <Plus className="h-3.5 w-3.5 text-[var(--accent)]" />
                  <span>Add Manual Time Entry</span>
                </div>
                {createPreview && createPreview.ok && (
                  <span
                    data-testid="create-duration-preview"
                    className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)]"
                  >
                    Duration: {formatSummaryDuration(createPreview.durationSeconds)}
                    {createPreview.crossesMidnight ? " (+1 day)" : ""}
                  </span>
                )}
              </div>

              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Date</span>
                  <input
                    type="date"
                    required
                    value={entryDate}
                    onChange={(e) => {
                      setEntryDate(e.target.value);
                      setCreateError(null);
                    }}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                  />
                </label>

                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Start time</span>
                  <input
                    type="time"
                    step="1"
                    required
                    value={startTime}
                    onChange={(e) => handleStartTimeChange(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                  />
                </label>

                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">End time</span>
                  <input
                    ref={endTimeInputRef}
                    type="time"
                    step="1"
                    required
                    value={endTime}
                    onChange={(e) => {
                      setEndTime(e.target.value);
                      setCreateError(null);
                    }}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                  />
                </label>
              </div>

              {createPreview && !createPreview.ok && (
                <p
                  role="alert"
                  className="text-xs text-amber-700 dark:text-amber-300"
                >
                  {createPreview.error}
                </p>
              )}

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

                      {isManualEntry && !isClosedPlanTask && !isEditingThis && (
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

                    {isManualEntry && !isClosedPlanTask && isEditingThis && (
                      <form
                        onSubmit={(e) => handleSaveEdit(e, log)}
                        className="mt-3 space-y-2.5 border-t border-[var(--border-subtle)] pt-3"
                      >
                        <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                          <label className="flex flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit Date</span>
                            <input
                              type="date"
                              required
                              value={editDate}
                              onChange={(e) => {
                                setEditDate(e.target.value);
                                setEditError(null);
                              }}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                          <label className="flex flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit Start</span>
                            <input
                              type="time"
                              step="0.001"
                              required
                              value={editStartTime}
                              onChange={(e) => {
                                setEditStartTime(e.target.value);
                                setEditError(null);
                              }}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                          <label className="flex flex-col gap-1 text-xs">
                            <span className="text-[var(--text-secondary)]">Edit End</span>
                            <input
                              type="time"
                              step="0.001"
                              required
                              value={editEndTime}
                              onChange={(e) => {
                                setEditEndTime(e.target.value);
                                setEditError(null);
                              }}
                              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          </label>
                        </div>

                        {editPreview && editPreview.ok && (
                          <p className="text-[11px] text-[var(--text-secondary)]">
                            Duration: {formatSummaryDuration(editPreview.durationSeconds)}
                            {editPreview.crossesMidnight ? " (+1 day)" : ""}
                          </p>
                        )}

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

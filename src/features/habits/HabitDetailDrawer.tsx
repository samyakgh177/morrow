import { useEffect, useRef, useState } from "react";
import { Flame, History, Pencil, RotateCcw, Trash2, Trophy, X } from "lucide-react";
import type { Habit, HabitLog, HabitLogStatus, HabitPeriodState } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useDeleteHabitLogMutation,
  useHabitActivityQuery,
  useHabitLogsQuery,
  useHabitProgressQuery,
  useLogHabitMutation,
  useRestoreHabitLogMutation,
  useUpdateHabitLogMutation,
} from "./habit-queries";

const PERIOD_STATE_STYLES: Record<HabitPeriodState, { label: string; className: string }> = {
  completed: {
    label: "Completed",
    className: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
  },
  rest: {
    label: "Rest",
    className: "bg-sky-500/15 text-sky-700 dark:text-sky-300",
  },
  skipped: {
    label: "Skipped",
    className: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  },
  incomplete: {
    label: "Incomplete",
    className: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
  },
};

interface HabitDetailDrawerProps {
  habits: Habit[];
}

export function HabitDetailDrawer({ habits }: HabitDetailDrawerProps) {
  const habitId = useUiStore((s) => s.habitDetailId);
  const closeDrawer = useUiStore((s) => s.closeHabitDetail);
  const habit = habits.find((h) => h.id === habitId) ?? null;

  const {
    data: progress,
    isLoading: isProgressLoading,
    isError: isProgressError,
    error: progressError,
    refetch: refetchProgress,
  } = useHabitProgressQuery(habitId ?? undefined);

  const [includeDeleted, setIncludeDeleted] = useState(false);
  const {
    data: logs = [],
    isLoading: isLogsLoading,
    isError: isLogsError,
    error: logsError,
    refetch: refetchLogs,
  } = useHabitLogsQuery(
    { habitId: habitId ?? "", includeDeleted },
    Boolean(habitId),
  );

  const {
    data: activityEvents = [],
    isLoading: isActivityLoading,
    isError: isActivityError,
    error: activityError,
    refetch: refetchActivity,
  } = useHabitActivityQuery(habitId ?? undefined);

  const logMutation = useLogHabitMutation();
  const updateLogMutation = useUpdateHabitLogMutation();
  const deleteLogMutation = useDeleteHabitLogMutation();
  const restoreLogMutation = useRestoreHabitLogMutation();

  const [backdateDate, setBackdateDate] = useState("");
  const [backdateStatus, setBackdateStatus] = useState<HabitLogStatus>("completed");
  const [backdateValue, setBackdateValue] = useState("");
  const [backdateNote, setBackdateNote] = useState("");
  const [editingLog, setEditingLog] = useState<HabitLog | null>(null);
  const [editValue, setEditValue] = useState("");
  const [editNote, setEditNote] = useState("");
  const [actionError, setActionError] = useState<string | null>(null);

  const drawerRef = useRef<HTMLDivElement | null>(null);
  const closeBtnRef = useRef<HTMLButtonElement | null>(null);

  const isBusy =
    logMutation.isPending ||
    updateLogMutation.isPending ||
    deleteLogMutation.isPending ||
    restoreLogMutation.isPending;

  useModalFocusTrap({
    isOpen: habitId !== null,
    isBusy,
    onClose: closeDrawer,
    containerRef: drawerRef,
    initialFocusRef: closeBtnRef,
  });

  useEffect(() => {
    setIncludeDeleted(false);
    setEditingLog(null);
    setActionError(null);
    setBackdateValue("");
    setBackdateNote("");
    setBackdateStatus("completed");
  }, [habitId]);

  useEffect(() => {
    if (progress?.logicalToday && !backdateDate) {
      setBackdateDate(progress.logicalToday);
    }
  }, [progress?.logicalToday, backdateDate]);

  if (!habitId || !habit) {
    return null;
  }

  const handleBackdateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setActionError(null);
    if (!backdateDate) {
      setActionError("Log date is required.");
      return;
    }

    let numVal: number | null = null;
    let durVal: number | null = null;
    if (backdateStatus === "completed") {
      if (habit.trackingType === "numeric") {
        numVal = Number.parseFloat(backdateValue.trim());
        if (!Number.isFinite(numVal) || numVal < 0) {
          setActionError("Enter a valid numeric value (>= 0).");
          return;
        }
      } else if (habit.trackingType === "duration") {
        durVal = Number.parseInt(backdateValue.trim(), 10);
        if (!Number.isFinite(durVal) || durVal < 0) {
          setActionError("Enter a valid duration in seconds (>= 0).");
          return;
        }
      }
    }

    try {
      await logMutation.mutateAsync({
        habitId: habit.id,
        logDate: backdateDate,
        status: backdateStatus,
        numericValue: numVal,
        durationSeconds: durVal,
        note: backdateNote.trim() || null,
      });
      setBackdateValue("");
      setBackdateNote("");
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to record backdated entry."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40"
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
        aria-label={`Habit history: ${habit.name}`}
        className="flex h-full w-full max-w-xl flex-col overflow-y-auto border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-2xl"
      >
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] pb-3">
          <div>
            <h2 className="text-lg font-semibold text-[var(--text-primary)]">
              {habit.name}
            </h2>
            <p className="text-xs capitalize text-[var(--text-secondary)]">
              {habit.trackingType} · {habit.frequency}
            </p>
          </div>
          <button
            ref={closeBtnRef}
            type="button"
            disabled={isBusy}
            onClick={closeDrawer}
            aria-label="Close habit history"
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 space-y-5">
          {/* Streaks & Current Period */}
          <section aria-label="Habit streaks and progress" className="space-y-3">
            {isProgressLoading ? (
              <p className="text-xs text-[var(--text-secondary)]">Loading progress…</p>
            ) : isProgressError || !progress ? (
              <div
                role="alert"
                className="flex items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
              >
                <span>{getErrorMessage(progressError, "Failed to load habit progress.")}</span>
                <button
                  type="button"
                  onClick={() => void refetchProgress()}
                  className="rounded border border-red-400/60 px-2 py-0.5 text-[11px] font-medium"
                >
                  Retry
                </button>
              </div>
            ) : (
              <>
                <div className="grid grid-cols-3 gap-2.5">
                  <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
                    <div className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
                      <Flame className="h-3.5 w-3.5 text-amber-500" />
                      Current Streak
                    </div>
                    <p className="mt-1 text-xl font-semibold text-[var(--text-primary)]">
                      {progress.currentStreak}
                    </p>
                  </div>
                  <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
                    <div className="flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
                      <Trophy className="h-3.5 w-3.5 text-[var(--accent)]" />
                      Best Streak
                    </div>
                    <p className="mt-1 text-xl font-semibold text-[var(--text-primary)]">
                      {progress.bestStreak}
                    </p>
                  </div>
                  <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
                    <div className="text-[11px] text-[var(--text-secondary)]">
                      Current Period
                    </div>
                    <div className="mt-1 flex items-center gap-1.5">
                      <span
                        className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
                          PERIOD_STATE_STYLES[progress.currentPeriod.state].className
                        }`}
                      >
                        {PERIOD_STATE_STYLES[progress.currentPeriod.state].label}
                      </span>
                      <span className="text-xs font-medium text-[var(--text-primary)]">
                        {progress.currentPeriod.completedCount}/{progress.currentPeriod.targetCount}
                      </span>
                    </div>
                    {progress.currentPeriod.todayNumericTotal !== null && (
                      <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                        Today: {progress.currentPeriod.todayNumericTotal}
                        {habit.unit ? ` ${habit.unit}` : ""}
                      </p>
                    )}
                    {progress.currentPeriod.todayDurationSeconds !== null && (
                      <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                        Today: {progress.currentPeriod.todayDurationSeconds}s
                      </p>
                    )}
                  </div>
                </div>

                {progress.recentPeriods.length > 0 && (
                  <div className="space-y-1.5">
                    <h3 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                      Recent Periods
                    </h3>
                    <div className="flex flex-wrap gap-1.5">
                      {progress.recentPeriods.map((period) => {
                        const style = PERIOD_STATE_STYLES[period.state];
                        return (
                          <span
                            key={`${period.periodStart}-${period.periodEnd}`}
                            title={`${period.periodStart} – ${period.periodEnd}: ${style.label} (${period.completedCount}/${period.targetCount})`}
                            className={`rounded-md px-2 py-1 text-[11px] font-medium ${style.className}`}
                          >
                            {period.periodStart === period.periodEnd
                              ? period.periodStart
                              : `${period.periodStart}..${period.periodEnd.slice(5)}`}{" "}
                            · {style.label}
                          </span>
                        );
                      })}
                    </div>
                  </div>
                )}
              </>
            )}
          </section>

          {/* Backdate / Record Historical Log */}
          <form
            onSubmit={handleBackdateSubmit}
            className="space-y-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
          >
            <h3 className="text-xs font-semibold text-[var(--text-primary)]">
              Record / Backdate Entry
            </h3>
            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1 text-[11px]">
                <span className="text-[var(--text-secondary)]">Date</span>
                <input
                  type="date"
                  required
                  value={backdateDate}
                  onChange={(e) => setBackdateDate(e.target.value)}
                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px]">
                <span className="text-[var(--text-secondary)]">Status</span>
                <select
                  value={backdateStatus}
                  onChange={(e) => setBackdateStatus(e.target.value as HabitLogStatus)}
                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                >
                  <option value="completed">Completed</option>
                  <option value="skipped">Skipped</option>
                  <option value="rest">Rest</option>
                </select>
              </label>
            </div>

            {backdateStatus === "completed" && habit.trackingType !== "boolean" && (
              <label className="flex flex-col gap-1 text-[11px]">
                <span className="text-[var(--text-secondary)]">
                  {habit.trackingType === "numeric"
                    ? `Value${habit.unit ? ` (${habit.unit})` : ""}`
                    : "Duration (seconds)"}
                </span>
                <input
                  type="number"
                  step={habit.trackingType === "numeric" ? "any" : 1}
                  min={0}
                  required
                  value={backdateValue}
                  onChange={(e) => setBackdateValue(e.target.value)}
                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                />
              </label>
            )}

            <div className="flex items-center gap-2">
              <input
                type="text"
                placeholder="Optional note"
                value={backdateNote}
                onChange={(e) => setBackdateNote(e.target.value)}
                className="flex-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
              />
              <button
                type="submit"
                disabled={isBusy}
                className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
              >
                Save Entry
              </button>
            </div>
          </form>

          {actionError && (
            <p
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {actionError}
            </p>
          )}

          {/* Historical Log Entries */}
          <section aria-label="Historical log entries" className="space-y-2">
            <div className="flex items-center justify-between text-xs">
              <h3 className="font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                Log History ({logs.length})
              </h3>
              <label className="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
                <input
                  type="checkbox"
                  checked={includeDeleted}
                  onChange={(e) => setIncludeDeleted(e.target.checked)}
                />
                <span>Show deleted</span>
              </label>
            </div>

            {isLogsLoading ? (
              <p className="text-xs text-[var(--text-secondary)]">Loading log history…</p>
            ) : isLogsError ? (
              <div
                role="alert"
                className="flex items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
              >
                <span>{getErrorMessage(logsError, "Failed to load log history.")}</span>
                <button
                  type="button"
                  onClick={() => void refetchLogs()}
                  className="rounded border border-red-400/60 px-2 py-0.5 text-[11px] font-medium"
                >
                  Retry
                </button>
              </div>
            ) : logs.length === 0 ? (
              <p className="text-xs text-[var(--text-secondary)]">
                No habit logs recorded yet.
              </p>
            ) : (
              <ul className="space-y-1.5">
                {logs.map((log) => {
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
                              aria-label="Edit historical log value"
                              value={editValue}
                              onChange={(e) => setEditValue(e.target.value)}
                              className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                            />
                          )}
                          <input
                            type="text"
                            aria-label="Edit historical log note"
                            value={editNote}
                            onChange={(e) => setEditNote(e.target.value)}
                            className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                          />
                          <div className="flex justify-end gap-1.5">
                            <button
                              type="button"
                              onClick={() => setEditingLog(null)}
                              className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px]"
                            >
                              Cancel
                            </button>
                            <button
                              type="button"
                              onClick={async () => {
                                setActionError(null);
                                try {
                                  await updateLogMutation.mutateAsync({
                                    id: log.id,
                                    expectedVersion: log.version,
                                    numericValue:
                                      habit.trackingType === "numeric" &&
                                      log.status === "completed"
                                        ? Number.parseFloat(editValue.trim())
                                        : undefined,
                                    durationSeconds:
                                      habit.trackingType === "duration" &&
                                      log.status === "completed"
                                        ? Number.parseInt(editValue.trim(), 10)
                                        : undefined,
                                    note: editNote.trim() || null,
                                  });
                                  setEditingLog(null);
                                } catch (err) {
                                  setActionError(
                                    getErrorMessage(err, "Failed to update log."),
                                  );
                                }
                              }}
                              className="rounded bg-[var(--accent)] px-2 py-0.5 text-[11px] text-[var(--accent-foreground)]"
                            >
                              Save
                            </button>
                          </div>
                        </div>
                      ) : (
                        <div className="flex items-center justify-between gap-2">
                          <div>
                            <span className="font-medium text-[var(--text-primary)]">
                              {log.logDate}
                            </span>
                            <span className="ml-2 capitalize text-[var(--text-secondary)]">
                              {log.status}
                            </span>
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
                            {isDeleted && (
                              <span className="ml-2 rounded-full bg-red-500/15 px-1.5 py-0.5 text-[10px] font-medium text-red-700 dark:text-red-300">
                                Deleted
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
                                aria-label={`Restore log ${log.logDate}`}
                                disabled={isBusy}
                                onClick={async () => {
                                  setActionError(null);
                                  try {
                                    await restoreLogMutation.mutateAsync({
                                      id: log.id,
                                      expectedVersion: log.version,
                                    });
                                  } catch (err) {
                                    setActionError(
                                      getErrorMessage(err, "Failed to restore log."),
                                    );
                                  }
                                }}
                                className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] font-medium hover:bg-[var(--bg-muted)]"
                              >
                                <RotateCcw className="h-3 w-3" />
                                Restore
                              </button>
                            ) : (
                              <>
                                <button
                                  type="button"
                                  aria-label={`Edit log ${log.logDate}`}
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
                                  aria-label={`Delete log ${log.logDate}`}
                                  disabled={isBusy}
                                  onClick={async () => {
                                    setActionError(null);
                                    try {
                                      await deleteLogMutation.mutateAsync({
                                        id: log.id,
                                        expectedVersion: log.version,
                                      });
                                    } catch (err) {
                                      setActionError(
                                        getErrorMessage(err, "Failed to delete log."),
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
          </section>

          {/* Lifecycle Activity History */}
          <section aria-label="Lifecycle activity history" className="space-y-1.5 border-t border-[var(--border-subtle)] pt-3">
            <h3 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
              <History className="h-3.5 w-3.5" />
              Activity History ({activityEvents.length})
            </h3>
            {isActivityLoading ? (
              <p className="text-xs text-[var(--text-secondary)]">
                Loading activity history…
              </p>
            ) : isActivityError ? (
              <div
                role="alert"
                className="flex items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
              >
                <span>
                  {getErrorMessage(activityError, "Failed to load activity history.")}
                </span>
                <button
                  type="button"
                  onClick={() => void refetchActivity()}
                  className="rounded border border-red-400/60 px-2 py-0.5 text-[11px] font-medium"
                >
                  Retry
                </button>
              </div>
            ) : activityEvents.length === 0 ? (
              <p className="text-xs text-[var(--text-secondary)]">
                No activity events recorded.
              </p>
            ) : (
              <ul className="space-y-1 text-[11px] text-[var(--text-secondary)]">
                {activityEvents.map((act) => (
                  <li key={act.id} className="flex items-center justify-between gap-2">
                    <span className="font-medium capitalize text-[var(--text-primary)]">
                      {act.eventType}
                    </span>
                    <span>{act.occurredAt}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}

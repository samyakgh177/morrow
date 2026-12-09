import { useState } from "react";
import { Check, Flame, Moon, Plus, SkipForward, Trash2 } from "lucide-react";
import type { DailyHabitSummary, HabitLogStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import {
  useDeleteHabitLogMutation,
  useHabitsForDateQuery,
  useLogHabitMutation,
} from "./habit-queries";

interface TodayHabitsSectionProps {
  logicalToday: string;
}

export function TodayHabitsSection({ logicalToday }: TodayHabitsSectionProps) {
  const {
    data: items = [],
    isLoading,
    isError,
    error,
    refetch,
  } = useHabitsForDateQuery(logicalToday);

  const logMutation = useLogHabitMutation();
  const deleteLogMutation = useDeleteHabitLogMutation();

  const [entryInputs, setEntryInputs] = useState<Record<string, string>>({});
  const [confirmClearHabitId, setConfirmClearHabitId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const isBusy = logMutation.isPending || deleteLogMutation.isPending;

  const runAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Habit check-in failed."));
    }
  };

  const handleBooleanToggle = (item: DailyHabitSummary) => {
    const completedLog = item.logs.find((l) => l.status === "completed");
    if (completedLog) {
      void runAction(() =>
        deleteLogMutation.mutateAsync({
          id: completedLog.id,
          expectedVersion: completedLog.version,
        }),
      );
    } else {
      void runAction(() =>
        logMutation.mutateAsync({
          habitId: item.habit.id,
          logDate: logicalToday,
          status: "completed",
          numericValue: null,
          durationSeconds: null,
          note: null,
        }),
      );
    }
  };

  const handleStatusMark = (habitId: string, status: Extract<HabitLogStatus, "skipped" | "rest">) => {
    void runAction(() =>
      logMutation.mutateAsync({
        habitId,
        logDate: logicalToday,
        status,
        numericValue: null,
        durationSeconds: null,
        note: null,
      }),
    );
  };

  const handleIncrementalSubmit = (e: React.FormEvent, item: DailyHabitSummary) => {
    e.preventDefault();
    const raw = (entryInputs[item.habit.id] ?? "").trim();
    if (!raw) {
      setActionError(`Enter a value for ${item.habit.name}.`);
      return;
    }

    if (item.habit.trackingType === "numeric") {
      const val = Number.parseFloat(raw);
      if (!Number.isFinite(val) || val < 0) {
        setActionError("Enter a valid numeric value (>= 0).");
        return;
      }
      void runAction(async () => {
        await logMutation.mutateAsync({
          habitId: item.habit.id,
          logDate: logicalToday,
          status: "completed",
          numericValue: val,
          durationSeconds: null,
          note: null,
        });
        setEntryInputs((prev) => ({ ...prev, [item.habit.id]: "" }));
      });
    } else if (item.habit.trackingType === "duration") {
      const secs = Number.parseInt(raw, 10);
      if (!Number.isFinite(secs) || secs < 0) {
        setActionError("Enter a valid duration in seconds (>= 0).");
        return;
      }
      void runAction(async () => {
        await logMutation.mutateAsync({
          habitId: item.habit.id,
          logDate: logicalToday,
          status: "completed",
          numericValue: null,
          durationSeconds: secs,
          note: null,
        });
        setEntryInputs((prev) => ({ ...prev, [item.habit.id]: "" }));
      });
    }
  };

  return (
    <section
      aria-label="Habit checklist"
      className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
    >
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Flame className="h-4 w-4 text-[var(--accent)]" />
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Habit Checklist
          </h2>
        </div>
        {items.length > 0 && (
          <span className="text-xs text-[var(--text-secondary)]">
            {items.filter((i) => i.todayQualified).length}/{items.length} qualified
          </span>
        )}
      </div>

      {actionError && (
        <div
          role="alert"
          className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {actionError}
        </div>
      )}

      {isLoading ? (
        <p className="text-xs text-[var(--text-secondary)]">Loading habits…</p>
      ) : isError ? (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          <span>{getErrorMessage(error, "Failed to load habits.")}</span>
          <button
            type="button"
            onClick={() => void refetch()}
            className="rounded border border-red-400/60 px-2 py-0.5 text-[11px] font-medium"
          >
            Retry
          </button>
        </div>
      ) : items.length === 0 ? (
        <p className="text-xs text-[var(--text-secondary)]">
          No active habits for today.
        </p>
      ) : (
        <ul className="space-y-2">
          {items.map((item) => {
            const { habit } = item;
            const isNeutral = !item.isScheduled || item.isRestDay;
            const isBoolCompleted =
              habit.trackingType === "boolean" && item.logStatus === "completed";
            const activeLogs = item.logs.filter((l) => l.deletedAt === null);
            const nonCompletedLog =
              item.logStatus === "skipped" || item.logStatus === "rest"
                ? activeLogs[0]
                : undefined;
            const isConfirmingClear = confirmClearHabitId === habit.id;

            const clearSummaryDetail =
              habit.trackingType === "numeric" && item.logStatus === "completed"
                ? ` (${item.numericTotal}${habit.unit ? ` ${habit.unit}` : ""} total)`
                : habit.trackingType === "duration" && item.logStatus === "completed"
                  ? ` (${item.durationTotalSeconds}s total)`
                  : "";

            return (
              <li
                key={habit.id}
                className="flex flex-wrap items-center justify-between gap-2.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2"
              >
                <div className="flex min-w-0 flex-1 items-center gap-2.5">
                  {habit.trackingType === "boolean" && (
                    <button
                      type="button"
                      disabled={isBusy}
                      aria-pressed={isBoolCompleted}
                      aria-label={
                        isBoolCompleted
                          ? `Undo ${habit.name}`
                          : `Complete ${habit.name}`
                      }
                      onClick={() => handleBooleanToggle(item)}
                      className={`flex h-5 w-5 shrink-0 items-center justify-center rounded border transition-colors ${
                        isBoolCompleted
                          ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:border-[var(--accent)]"
                      }`}
                    >
                      {isBoolCompleted && <Check className="h-3.5 w-3.5" />}
                    </button>
                  )}

                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span
                        className={`text-sm font-medium ${
                          item.todayQualified
                            ? "text-[var(--text-secondary)] line-through"
                            : "text-[var(--text-primary)]"
                        }`}
                      >
                        {habit.name}
                      </span>
                      <span className="rounded-full bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                        {habit.frequency}
                      </span>
                      {isNeutral && (
                        <span className="rounded-full bg-sky-500/15 px-1.5 py-0.5 text-[10px] font-medium text-sky-700 dark:text-sky-300">
                          {item.isRestDay ? "Rest day" : "Unscheduled"}
                        </span>
                      )}
                      {item.logStatus === "skipped" && (
                        <span className="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-300">
                          Skipped
                        </span>
                      )}
                      {item.logStatus === "rest" && (
                        <span className="rounded-full bg-sky-500/15 px-1.5 py-0.5 text-[10px] font-medium text-sky-700 dark:text-sky-300">
                          Rest logged
                        </span>
                      )}
                    </div>

                    <div className="mt-0.5 flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-secondary)]">
                      {habit.trackingType === "numeric" && (
                        <span>
                          Today: {item.numericTotal}
                          {habit.targetValue !== null ? ` / ${habit.targetValue}` : ""}
                          {habit.unit ? ` ${habit.unit}` : ""}
                          {habit.minThreshold !== null ? ` (min ${habit.minThreshold})` : ""}
                        </span>
                      )}
                      {habit.trackingType === "duration" && (
                        <span>
                          Today: {item.durationTotalSeconds}s
                          {habit.targetValue !== null ? ` / ${habit.targetValue}s` : ""}
                        </span>
                      )}
                      {habit.frequency !== "daily" && habit.frequency !== "custom" && (
                        <span>
                          Period: {item.periodCompletedCount}/{item.periodTargetCount} (
                          {item.periodState})
                        </span>
                      )}
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  {(habit.trackingType === "numeric" ||
                    habit.trackingType === "duration") && (
                    <form
                      onSubmit={(e) => handleIncrementalSubmit(e, item)}
                      className="flex items-center gap-1"
                    >
                      <input
                        type="number"
                        step={habit.trackingType === "numeric" ? "any" : 1}
                        min={0}
                        aria-label={`Add ${habit.name} entry`}
                        placeholder={
                          habit.trackingType === "numeric"
                            ? habit.unit ?? "Value"
                            : "sec"
                        }
                        value={entryInputs[habit.id] ?? ""}
                        onChange={(e) =>
                          setEntryInputs((prev) => ({
                            ...prev,
                            [habit.id]: e.target.value,
                          }))
                        }
                        className="w-20 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                      />
                      <button
                        type="submit"
                        disabled={isBusy}
                        aria-label={`Log ${habit.name}`}
                        className="inline-flex items-center gap-1 rounded bg-[var(--accent)]/15 px-2 py-1 text-xs font-medium text-[var(--accent)] hover:bg-[var(--accent)]/25 disabled:opacity-50"
                      >
                        <Plus className="h-3 w-3" />
                        Add
                      </button>
                    </form>
                  )}

                  {nonCompletedLog ? (
                    <button
                      type="button"
                      disabled={isBusy}
                      aria-label={`Remove ${habit.name} log`}
                      onClick={() => setConfirmClearHabitId(habit.id)}
                      className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <Trash2 className="h-3 w-3" />
                      Clear
                    </button>
                  ) : (
                    <>
                      {activeLogs.length > 0 && (
                        <button
                          type="button"
                          disabled={isBusy}
                          aria-label={`Remove ${habit.name} log`}
                          onClick={() => setConfirmClearHabitId(habit.id)}
                          className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Trash2 className="h-3 w-3" />
                          Clear
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={isBusy}
                        aria-label={`Skip ${habit.name}`}
                        onClick={() => handleStatusMark(habit.id, "skipped")}
                        className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <SkipForward className="h-3 w-3" />
                        Skip
                      </button>
                      <button
                        type="button"
                        disabled={isBusy}
                        aria-label={`Rest ${habit.name}`}
                        onClick={() => handleStatusMark(habit.id, "rest")}
                        className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Moon className="h-3 w-3" />
                        Rest
                      </button>
                    </>
                  )}
                </div>

                {isConfirmingClear && activeLogs.length > 0 && (
                  <div
                    role="region"
                    aria-label={`Confirm clear ${habit.name}`}
                    className="flex w-full flex-wrap items-center justify-between gap-2 rounded border border-amber-400/50 bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-[var(--text-primary)]"
                  >
                    <span>
                      Clear {activeLogs.length} active {item.logStatus ?? ""}{" "}
                      {activeLogs.length === 1 ? "entry" : "entries"}
                      {clearSummaryDetail} for {habit.name}?
                    </span>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        disabled={isBusy}
                        aria-label={`Cancel clear ${habit.name}`}
                        onClick={() => setConfirmClearHabitId(null)}
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px]"
                      >
                        Cancel
                      </button>
                      <button
                        type="button"
                        disabled={isBusy}
                        aria-label={`Confirm clear ${habit.name}`}
                        onClick={() =>
                          void runAction(async () => {
                            for (const log of activeLogs) {
                              await deleteLogMutation.mutateAsync({
                                id: log.id,
                                expectedVersion: log.version,
                              });
                            }
                            setConfirmClearHabitId(null);
                          })
                        }
                        className="rounded bg-red-600 px-2 py-0.5 text-[11px] font-medium text-white hover:bg-red-700"
                      >
                        Confirm Clear
                      </button>
                    </div>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

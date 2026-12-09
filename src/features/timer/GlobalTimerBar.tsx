import { useEffect, useState } from "react";
import { Clock, Square } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import {
  computeElapsedSeconds,
  formatElapsedDuration,
  formatSummaryDuration,
} from "./time-format";
import { useActiveTimerQuery, useStopActiveTimerMutation } from "./timer-queries";

export function GlobalTimerBar() {
  const { data: activeTimer } = useActiveTimerQuery();
  const stopMutation = useStopActiveTimerMutation();
  const openTaskTimeLogs = useUiStore((s) => s.openTaskTimeLogs);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [stopError, setStopError] = useState<string | null>(null);

  useEffect(() => {
    if (!activeTimer) return undefined;
    setNowMs(Date.now());
    const intervalId = window.setInterval(() => {
      setNowMs(Date.now());
    }, 1000);
    return () => window.clearInterval(intervalId);
  }, [activeTimer]);

  if (!activeTimer) {
    return null;
  }

  const sessionSeconds = computeElapsedSeconds(activeTimer.timeLog.startAt, nowMs);
  const totalWithSession = activeTimer.accumulatedClosedSeconds + sessionSeconds;

  const handleStop = async () => {
    setStopError(null);
    try {
      await stopMutation.mutateAsync(null);
    } catch (err) {
      setStopError(getErrorMessage(err, "Failed to stop active focus timer."));
    }
  };

  return (
    <section
      aria-label="Active Focus Timer"
      className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-2.5"
    >
      <div className="flex min-w-0 items-center gap-3">
        <span
          aria-hidden="true"
          className="inline-block h-2.5 w-2.5 shrink-0 rounded-full bg-emerald-500"
        />
        <div className="min-w-0">
          <p className="truncate text-sm font-medium text-[var(--text-primary)]">
            {activeTimer.taskTitle}
          </p>
          <p className="text-xs text-[var(--text-secondary)]">
            Session{" "}
            <span aria-live="off" className="font-mono font-semibold text-[var(--text-primary)]">
              {formatElapsedDuration(sessionSeconds)}
            </span>
            <span className="mx-2 text-[var(--border-subtle)]">|</span>
            <span>
              Task logged {formatSummaryDuration(activeTimer.accumulatedClosedSeconds)} (
              {formatSummaryDuration(totalWithSession)} with session)
            </span>
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {stopError && (
          <span role="alert" className="text-xs text-red-600 dark:text-red-400">
            {stopError}
          </span>
        )}
        <button
          type="button"
          onClick={() => openTaskTimeLogs(activeTimer.timeLog.taskExecutionId)}
          className="inline-flex items-center gap-1.5 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
        >
          <Clock className="h-3.5 w-3.5" />
          Time logs
        </button>
        <button
          type="button"
          onClick={handleStop}
          disabled={stopMutation.isPending}
          aria-label="Stop active focus timer"
          className="inline-flex items-center gap-1.5 rounded-md bg-red-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-60"
        >
          <Square className="h-3 w-3 fill-current" />
          {stopMutation.isPending ? "Stopping..." : "Stop"}
        </button>
      </div>
    </section>
  );
}

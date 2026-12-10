import { useEffect, useState } from "react";
import { Clock, Square } from "lucide-react";
import { Button } from "../../components/ui";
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
      className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-6 py-2.5 shadow-[var(--shadow-xs)]"
    >
      <div className="flex min-w-0 items-center gap-3">
        <span
          aria-hidden="true"
          className="inline-block h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--success-text)]"
        />
        <div className="min-w-0">
          <p className="truncate text-sm font-medium text-[var(--text-primary)]">
            {activeTimer.taskTitle}
          </p>
          <p className="text-xs text-[var(--text-secondary)]">
            Session{" "}
            <span
              aria-live="off"
              className="font-mono font-semibold tabular-nums text-[var(--text-primary)]"
            >
              {formatElapsedDuration(sessionSeconds)}
            </span>
            <span className="mx-2 text-[var(--border-strong)]">|</span>
            <span className="tabular-nums">
              Task logged {formatSummaryDuration(activeTimer.accumulatedClosedSeconds)} (
              {formatSummaryDuration(totalWithSession)} with session)
            </span>
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2">
        {stopError && (
          <span role="alert" className="text-xs text-[var(--danger-text)]">
            {stopError}
          </span>
        )}
        <Button
          variant="secondary"
          size="sm"
          onClick={() => openTaskTimeLogs(activeTimer.timeLog.taskExecutionId)}
        >
          <Clock className="h-3.5 w-3.5" />
          Time logs
        </Button>
        <Button
          variant="danger"
          size="sm"
          onClick={handleStop}
          disabled={stopMutation.isPending}
          aria-label="Stop active focus timer"
        >
          <Square className="h-3 w-3 fill-current" />
          {stopMutation.isPending ? "Stopping..." : "Stop"}
        </Button>
      </div>
    </section>
  );
}

import { useCallback, useEffect } from "react";
import { useQueryClient, type QueryClient } from "@tanstack/react-query";
import { commands, type RolloverSummary } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";

let inFlightLifecycle: Promise<RolloverSummary> | null = null;
let lastCompletedAtMs = 0;
const AUTO_COALESCE_MS = 400;

/**
 * Resets module-level coalescing state between unit tests.
 */
export function resetRolloverLifecycleForTests() {
  inFlightLifecycle = null;
  lastCompletedAtMs = 0;
}

/**
 * Shared coalesced lifecycle coordinator running `runRollover` and `evaluateRecurrence`
 * sequentially so startup, Today mount, and window-focus triggers never overlap or race.
 */
export async function triggerRolloverRun(
  queryClient: QueryClient,
  options?: { force?: boolean },
): Promise<RolloverSummary | null> {
  const force = options?.force ?? false;
  const setRolloverStatus = useUiStore.getState().setRolloverStatus;

  if (inFlightLifecycle) {
    return inFlightLifecycle;
  }

  const now = Date.now();
  if (!force && now - lastCompletedAtMs < AUTO_COALESCE_MS) {
    return null;
  }

  setRolloverStatus({ isRunning: true, error: null });

  const runPromise = (async () => {
    const summary = await commands.runRollover();
    queryClient.setQueryData(queryKeys.logicalToday, summary.logicalToday);
    queryClient.setQueryData(queryKeys.pendingRollover, summary.pendingAsks);

    let recurrenceTasksChanged = false;
    if (typeof commands.evaluateRecurrence === "function") {
      const evalResult = await commands.evaluateRecurrence();
      queryClient.setQueryData(queryKeys.pendingMissedPrompts, evalResult.pendingMissedPrompts);
      recurrenceTasksChanged =
        evalResult.generatedCount > 0 ||
        evalResult.autoMissedCount > 0 ||
        evalResult.autoSkippedCount > 0;

      if (recurrenceTasksChanged) {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] });
      }
      if (evalResult.stoppedActiveTimer) {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
      }
    }

    if (summary.carriedOver.length > 0 || recurrenceTasksChanged) {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    }

    lastCompletedAtMs = Date.now();
    setRolloverStatus({ isRunning: false, error: null });
    return summary;
  })()
    .catch((err) => {
      setRolloverStatus({
        isRunning: false,
        error: getErrorMessage(err, "Failed to run daily planning lifecycle."),
      });
      throw err;
    })
    .finally(() => {
      inFlightLifecycle = null;
    });

  inFlightLifecycle = runPromise;
  return runPromise;
}

/**
 * Mounts application-level rollover + recurrence evaluation triggers:
 * once on startup and whenever the window regains focus.
 */
export function useAppRolloverLifecycle() {
  const queryClient = useQueryClient();

  useEffect(() => {
    void triggerRolloverRun(queryClient).catch(() => {});

    const onFocus = () => {
      void triggerRolloverRun(queryClient).catch(() => {});
    };

    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [queryClient]);
}

/**
 * Provides an explicit manual trigger for Today/Upcoming views and refresh actions.
 */
export function useManualRolloverTrigger() {
  const queryClient = useQueryClient();
  const isRunning = useUiStore((s) => s.rolloverRunning);
  const error = useUiStore((s) => s.rolloverError);

  const runRollover = useCallback(
    (force = true) => triggerRolloverRun(queryClient, { force }),
    [queryClient],
  );

  return { runRollover, isRunning, error };
}

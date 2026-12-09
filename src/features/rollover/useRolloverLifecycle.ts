import { useCallback, useEffect } from "react";
import { useQueryClient, type QueryClient } from "@tanstack/react-query";
import { commands, type RolloverSummary } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";

let inFlightRollover: Promise<RolloverSummary> | null = null;
let lastCompletedAtMs = 0;
const AUTO_COALESCE_MS = 400;

/**
 * Resets module-level coalescing state between unit tests.
 */
export function resetRolloverLifecycleForTests() {
  inFlightRollover = null;
  lastCompletedAtMs = 0;
}

/**
 * Triggers `runRollover` explicitly while coalescing overlapping lifecycle calls
 * (e.g. startup + initial Today mount + window focus) so duplicate IPC calls do not race.
 */
export async function triggerRolloverRun(
  queryClient: QueryClient,
  options?: { force?: boolean },
): Promise<RolloverSummary | null> {
  const force = options?.force ?? false;
  const setRolloverStatus = useUiStore.getState().setRolloverStatus;

  if (inFlightRollover) {
    return inFlightRollover;
  }

  const now = Date.now();
  if (!force && now - lastCompletedAtMs < AUTO_COALESCE_MS) {
    return null;
  }

  setRolloverStatus({ isRunning: true, error: null });

  const runPromise = commands
    .runRollover()
    .then(async (summary) => {
      lastCompletedAtMs = Date.now();
      queryClient.setQueryData(queryKeys.logicalToday, summary.logicalToday);
      queryClient.setQueryData(queryKeys.pendingRollover, summary.pendingAsks);
      if (summary.carriedOver.length > 0) {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
      }
      setRolloverStatus({ isRunning: false, error: null });
      return summary;
    })
    .catch((err) => {
      setRolloverStatus({
        isRunning: false,
        error: getErrorMessage(err, "Failed to run task rollover."),
      });
      throw err;
    })
    .finally(() => {
      inFlightRollover = null;
    });

  inFlightRollover = runPromise;
  return runPromise;
}

/**
 * Mounts application-level rollover triggers: once on startup and whenever the window regains focus.
 */
export function useAppRolloverLifecycle() {
  const queryClient = useQueryClient();

  useEffect(() => {
    void triggerRolloverRun(queryClient).catch(() => {});

    const onFocus = () => {
      void triggerRolloverRun(queryClient).catch(() => {});
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        void triggerRolloverRun(queryClient).catch(() => {});
      }
    };

    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [queryClient]);
}

export function useManualRolloverTrigger() {
  const queryClient = useQueryClient();
  const isRunning = useUiStore((s) => s.rolloverRunning);
  const error = useUiStore((s) => s.rolloverError);

  const runRollover = useCallback(
    (force = true) => triggerRolloverRun(queryClient, { force }).catch(() => null),
    [queryClient],
  );

  return { runRollover, isRunning, error };
}

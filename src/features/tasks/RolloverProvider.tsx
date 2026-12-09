import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { commands, tauriEvents, type RolloverSummary_Serialize } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";

interface RolloverContextValue {
  isRollingOver: boolean;
  rolloverError: string | null;
  triggerRollover: () => Promise<RolloverSummary_Serialize | null>;
}

const RolloverContext = createContext<RolloverContextValue>({
  isRollingOver: false,
  rolloverError: null,
  triggerRollover: async () => null,
});

export function useRollover() {
  return useContext(RolloverContext);
}

/**
 * Coordinates explicit `run_rollover` calls on startup, focus regain, Today navigation,
 * and manual refresh with a singleflight lock so lifecycle events cannot send overlapping calls.
 */
export function RolloverProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const activeRoute = useUiStore((s) => s.activeRoute);
  const previousRouteRef = useRef(activeRoute);
  const inFlightRef = useRef<Promise<RolloverSummary_Serialize | null> | null>(null);
  const lastCompletedAtRef = useRef<number>(0);

  const [isRollingOver, setIsRollingOver] = useState(false);
  const [rolloverError, setRolloverError] = useState<string | null>(null);

  const runExplicitRollover = useCallback(
    async (forceCooldownBypass = false): Promise<RolloverSummary_Serialize | null> => {
      if (typeof commands.runRollover !== "function") {
        return null;
      }
      if (inFlightRef.current) {
        return inFlightRef.current;
      }

      const now = Date.now();
      // Coalesce burst events (e.g., Tauri windowFocus + DOM window focus in the same tick).
      if (!forceCooldownBypass && now - lastCompletedAtRef.current < 250) {
        return null;
      }

      const promise = (async () => {
        setIsRollingOver(true);
        setRolloverError(null);
        try {
          const summary = await commands.runRollover();
          queryClient.setQueryData(queryKeys.logicalToday, summary.logicalToday);
          queryClient.setQueryData(queryKeys.rolloverPending, summary.pendingAsks);
          if (summary.carriedOver.length > 0) {
            void queryClient.invalidateQueries({ queryKey: [...queryKeys.tasksRoot] });
          }
          return summary;
        } catch (err) {
          setRolloverError(getErrorMessage(err, "Failed to run rollover."));
          return null;
        } finally {
          lastCompletedAtRef.current = Date.now();
          inFlightRef.current = null;
          setIsRollingOver(false);
        }
      })();

      inFlightRef.current = promise;
      return promise;
    },
    [queryClient],
  );

  // 1. Run once on application startup (coalesced across StrictMode remounts via cooldown).
  useEffect(() => {
    void runExplicitRollover(false);
  }, [runExplicitRollover]);

  // 2. Run when transitioning onto the Today view after initial mount.
  useEffect(() => {
    const prev = previousRouteRef.current;
    previousRouteRef.current = activeRoute;
    if (prev !== "today" && activeRoute === "today") {
      void runExplicitRollover(false);
    }
  }, [activeRoute, runExplicitRollover]);

  // 3. Run when the application window regains focus (Tauri event + browser focus fallback).
  useEffect(() => {
    let active = true;
    let unlistenTauri: (() => void) | undefined;

    const handleFocus = () => {
      void runExplicitRollover(false);
    };

    window.addEventListener("focus", handleFocus);

    if (tauriEvents?.windowFocus?.listen) {
      tauriEvents.windowFocus
        .listen(() => {
          void runExplicitRollover(false);
        })
        .then((unlisten) => {
          if (active) {
            unlistenTauri = unlisten;
          } else {
            unlisten();
          }
        })
        .catch(() => {
          // Non-Tauri unit test environments ignore IPC listener unavailability.
        });
    }

    return () => {
      active = false;
      window.removeEventListener("focus", handleFocus);
      unlistenTauri?.();
    };
  }, [runExplicitRollover]);

  const triggerRollover = useCallback(() => runExplicitRollover(true), [runExplicitRollover]);

  return (
    <RolloverContext.Provider value={{ isRollingOver, rolloverError, triggerRollover }}>
      {children}
    </RolloverContext.Provider>
  );
}

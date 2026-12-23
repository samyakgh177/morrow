import { createPortal } from "react-dom";
import { useRef } from "react";
import { X } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { PlanSessionPanel } from "./PlanSessionPanel";
import { usePlanSessionDetailQuery } from "./plan-queries";

export function PlanSessionDrawer() {
  const sessionId = useUiStore((s) => s.planSessionId);
  const closeDrawer = useUiStore((s) => s.closePlanSession);

  const containerRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const { data: detail, isLoading, error, refetch } = usePlanSessionDetailQuery(
    sessionId ?? undefined,
  );

  useModalFocusTrap({
    isOpen: sessionId !== null,
    isBusy: false,
    onClose: closeDrawer,
    containerRef,
    initialFocusRef: closeBtnRef,
  });

  if (sessionId === null) return null;

  return createPortal(
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          closeDrawer();
        }
      }}
    >
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-label="Plan session details"
        tabIndex={-1}
        className="flex h-full w-full max-w-2xl flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl outline-none"
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <h2 className="truncate text-base font-semibold text-[var(--text-primary)]">
            {detail
              ? `${detail.session.snapshotPlanTitle ?? "Learning Plan"} · Day ${detail.session.dayNumber}`
              : "Plan Session"}
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={closeDrawer}
            aria-label="Close session details"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5">
          {isLoading ? (
            <p className="text-sm text-[var(--text-secondary)]">Loading session…</p>
          ) : error ? (
            <div
              role="alert"
              className="space-y-2 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              <p>{getErrorMessage(error, "Failed to load session details.")}</p>
              <button
                type="button"
                onClick={() => void refetch()}
                className="rounded border border-red-400/50 px-2 py-0.5 font-medium"
              >
                Retry
              </button>
            </div>
          ) : detail ? (
            <PlanSessionPanel detail={detail} />
          ) : null}
        </div>
      </div>
    </div>,
    document.body,
  );
}

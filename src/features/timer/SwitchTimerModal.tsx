import { useEffect, useRef, useState } from "react";
import { ArrowRightLeft, X } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { computeElapsedSeconds, formatElapsedDuration } from "./time-format";
import { useActiveTimerQuery, useSwitchTimerMutation } from "./timer-queries";
import { useModalFocusTrap } from "./useModalFocusTrap";

export function SwitchTimerModal() {
  const target = useUiStore((s) => s.pendingTimerSwitchTarget);
  const closeModal = useUiStore((s) => s.closeTimerSwitchModal);
  const { data: activeTimer } = useActiveTimerQuery();
  const switchMutation = useSwitchTimerMutation();

  const [noteForStopped, setNoteForStopped] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [nowMs, setNowMs] = useState(() => Date.now());

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const noteInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = target !== null;

  useModalFocusTrap({
    isOpen,
    isBusy: switchMutation.isPending,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: noteInputRef,
  });

  useEffect(() => {
    if (!isOpen) {
      setNoteForStopped("");
      setErrorMsg(null);
      return undefined;
    }
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [isOpen]);

  if (!target) {
    return null;
  }

  const currentTitle = activeTimer?.taskTitle ?? "Current active task";
  const currentElapsed = activeTimer
    ? formatElapsedDuration(computeElapsedSeconds(activeTimer.timeLog.startAt, nowMs))
    : "00:00:00";

  const handleConfirm = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    try {
      await switchMutation.mutateAsync({
        targetTaskExecutionId: target.taskId,
        noteForStopped: noteForStopped.trim() || null,
      });
      closeModal();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to switch focus timer."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[1px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !switchMutation.isPending) {
          closeModal();
        }
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="switch-timer-heading"
        tabIndex={-1}
        className="morrow-dialog-enter max-h-[90vh] w-full max-w-md overflow-y-auto rounded-[var(--radius-xl)] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-5 shadow-[var(--shadow-lg)]"
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2">
            <ArrowRightLeft className="h-4 w-4 text-[var(--accent)]" />
            <h2 id="switch-timer-heading" className="text-sm font-semibold">
              Switch focus timer?
            </h2>
          </div>
          <button
            type="button"
            disabled={switchMutation.isPending}
            onClick={closeModal}
            aria-label="Close switch timer dialog"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="mt-2.5 text-sm text-[var(--text-secondary)]">
          Stopping{" "}
          <span className="font-medium text-[var(--text-primary)]">{currentTitle}</span> (
          <span aria-live="off" className="font-mono">
            {currentElapsed}
          </span>
          ) and starting a focus timer on{" "}
          <span className="font-medium text-[var(--text-primary)]">{target.title}</span>.
        </p>

        <form onSubmit={handleConfirm} className="mt-4 space-y-3">
          <div>
            <label
              htmlFor="switch-timer-stop-note"
              className="block text-xs font-medium text-[var(--text-secondary)]"
            >
              Optional note for stopped session
            </label>
            <input
              id="switch-timer-stop-note"
              ref={noteInputRef}
              type="text"
              value={noteForStopped}
              onChange={(e) => setNoteForStopped(e.target.value)}
              placeholder="What did you wrap up?"
              className="mt-1 w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm focus:border-[var(--accent)] focus:outline-none"
            />
          </div>

          {errorMsg && (
            <p
              role="alert"
              className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {errorMsg}
            </p>
          )}

          <div className="flex items-center justify-end gap-2 pt-1">
            <button
              type="button"
              disabled={switchMutation.isPending}
              onClick={closeModal}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={switchMutation.isPending}
              className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)] hover:opacity-95 disabled:opacity-60"
            >
              {switchMutation.isPending ? "Switching..." : "Switch Timer"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

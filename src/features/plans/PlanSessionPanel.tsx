import { useState } from "react";
import {
  BookOpen,
  Check,
  ChevronDown,
  ChevronRight,
  Clock,
  ExternalLink,
  History,
  Play,
  Square,
  X,
} from "lucide-react";
import type { PlanSessionDetail, TaskExecution } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import {
  useActiveTimerQuery,
  useStartTimerMutation,
  useStopActiveTimerMutation,
} from "../timer/timer-queries";
import {
  useClosePlanDaySessionMutation,
  useSetPlanTaskStatusMutation,
} from "./plan-queries";

function formatDurationSeconds(totalSeconds: number): string {
  if (totalSeconds <= 0) return "0m";
  const hours = Math.floor(totalSeconds / 3600);
  const mins = Math.floor((totalSeconds % 3600) / 60);
  if (hours > 0) {
    return `${hours}h ${mins}m`;
  }
  return `${Math.max(1, mins)}m`;
}

interface PlanSessionPanelProps {
  detail: PlanSessionDetail;
  onOpenDetail?: (sessionId: string) => void;
}

export function PlanSessionPanel({ detail, onOpenDetail }: PlanSessionPanelProps) {
  const { session, tasks } = detail;
  const isClosed = session.status === "closed";

  const { data: activeTimer } = useActiveTimerQuery();
  const startTimerMutation = useStartTimerMutation();
  const stopTimerMutation = useStopActiveTimerMutation();
  const setStatusMutation = useSetPlanTaskStatusMutation();
  const closeSessionMutation = useClosePlanDaySessionMutation();

  const openTimerSwitchModal = useUiStore((s) => s.openTimerSwitchModal);
  const openTaskTimeLogs = useUiStore((s) => s.openTaskTimeLogs);

  const [expandedResources, setExpandedResources] = useState<Record<string, boolean>>({});
  const [showCloseConfirm, setShowCloseConfirm] = useState(false);
  const [cancelUnfinished, setCancelUnfinished] = useState(false);
  const [closeNotes, setCloseNotes] = useState("");
  const [actionError, setActionError] = useState<string | null>(null);

  const doneCount = tasks.filter((t) => t.task.status === "done").length;

  const isBusy =
    setStatusMutation.isPending ||
    startTimerMutation.isPending ||
    stopTimerMutation.isPending ||
    closeSessionMutation.isPending;

  const handleToggleDone = async (task: TaskExecution) => {
    if (isClosed) return;
    setActionError(null);
    try {
      await setStatusMutation.mutateAsync({
        taskId: task.id,
        status: task.status === "done" ? "todo" : "done",
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update plan task status."));
    }
  };

  const handleCancelTask = async (task: TaskExecution) => {
    if (isClosed) return;
    setActionError(null);
    try {
      await setStatusMutation.mutateAsync({
        taskId: task.id,
        status: "cancelled",
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to cancel plan task."));
    }
  };

  const handleTimerClick = async (task: TaskExecution) => {
    if (isClosed) return;
    setActionError(null);
    const isRunningOnThis = activeTimer?.timeLog.taskExecutionId === task.id;
    try {
      if (isRunningOnThis) {
        await stopTimerMutation.mutateAsync(null);
      } else if (activeTimer) {
        openTimerSwitchModal({ taskId: task.id, title: task.title });
      } else {
        await startTimerMutation.mutateAsync({ taskExecutionId: task.id });
      }
    } catch (err) {
      setActionError(getErrorMessage(err, "Timer action failed."));
    }
  };

  const handleConfirmClose = async () => {
    setActionError(null);
    try {
      await closeSessionMutation.mutateAsync({
        sessionId: session.id,
        expectedVersion: session.version,
        cancelUnfinished,
        notes: closeNotes.trim() || null,
      });
      setShowCloseConfirm(false);
      setCancelUnfinished(false);
      setCloseNotes("");
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to close session."));
    }
  };

  return (
    <article
      aria-label={`Plan session: ${session.snapshotPlanTitle ?? "Learning Plan"} Day ${session.dayNumber}`}
      className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <BookOpen className="h-4 w-4 text-[var(--accent)]" />
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {session.snapshotPlanTitle ?? "Learning Plan"}
            </h3>
            <span className="rounded bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)]">
              Day {session.dayNumber}
              {session.snapshotDayTitle ? ` · ${session.snapshotDayTitle}` : ""}
            </span>
            {session.snapshotPhaseTitle && (
              <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                {session.snapshotPhaseTitle}
              </span>
            )}
            <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[11px] font-medium capitalize text-sky-700 dark:text-sky-300">
              {session.sessionKind}
            </span>
            <span
              className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                isClosed
                  ? "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                  : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
              }`}
            >
              {session.status}
            </span>
          </div>
          <p className="text-xs text-[var(--text-secondary)]">
            Opened {session.openedDate}
            {session.closedAt ? ` · Closed ${session.closedAt.slice(0, 10)}` : ""} · {doneCount}/
            {tasks.length} tasks done
          </p>
        </div>

        <div className="flex items-center gap-2">
          {onOpenDetail && (
            <button
              type="button"
              onClick={() => onOpenDetail(session.id)}
              className="rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
            >
              Details
            </button>
          )}
          {!isClosed && !showCloseConfirm && (
            <button
              type="button"
              disabled={isBusy}
              onClick={() => setShowCloseConfirm(true)}
              className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"
            >
              Close Session
            </button>
          )}
        </div>
      </div>

      {actionError && (
        <div
          role="alert"
          className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {actionError}
        </div>
      )}

      {showCloseConfirm && !isClosed && (
        <div className="space-y-2.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
          <p className="font-medium text-[var(--text-primary)]">
            Close Day {session.dayNumber} session?
          </p>
          <label className="flex items-start gap-2 text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={cancelUnfinished}
              onChange={(e) => setCancelUnfinished(e.target.checked)}
              className="mt-0.5"
            />
            <span>
              Cancel remaining unfinished tasks
              <span className="block text-[11px] opacity-85">
                {cancelUnfinished
                  ? "Remaining todo and in-progress tasks will be marked cancelled."
                  : "Unfinished tasks remain preserved in this session's history and are not moved to the next day."}
              </span>
            </span>
          </label>
          <input
            type="text"
            value={closeNotes}
            onChange={(e) => setCloseNotes(e.target.value)}
            placeholder="Optional session wrap-up notes"
            aria-label="Session close notes"
            className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              disabled={closeSessionMutation.isPending}
              onClick={() => setShowCloseConfirm(false)}
              className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-xs text-[var(--text-secondary)]"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={closeSessionMutation.isPending}
              onClick={() => void handleConfirmClose()}
              className="rounded bg-[var(--accent)] px-3 py-1 text-xs font-medium text-white disabled:opacity-50"
            >
              {closeSessionMutation.isPending ? "Closing…" : "Confirm Close"}
            </button>
          </div>
        </div>
      )}

      {tasks.length === 0 ? (
        <p className="text-xs text-[var(--text-secondary)]">No tasks in this session.</p>
      ) : (
        <ul className="space-y-2">
          {tasks.map(({ task, resources, totalTimeSeconds, hasActiveTimer }) => {
            const isDone = task.status === "done";
            const isCancelled = task.status === "cancelled";
            const isTimerEligible =
              !isClosed && (task.status === "todo" || task.status === "in_progress");
            const isRunningOnThis =
              activeTimer !== undefined
                ? activeTimer?.timeLog.taskExecutionId === task.id
                : hasActiveTimer;
            const resExpanded = expandedResources[task.id] ?? false;

            return (
              <li
                key={task.id}
                className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="flex min-w-0 flex-1 items-start gap-2">
                    {!isClosed ? (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => void handleToggleDone(task)}
                        aria-label={isDone ? `Reopen ${task.title}` : `Complete ${task.title}`}
                        className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border ${
                          isDone
                            ? "border-[var(--accent)] bg-[var(--accent)] text-white"
                            : "border-[var(--border-subtle)]"
                        }`}
                      >
                        {isDone && <Check className="h-3 w-3" />}
                      </button>
                    ) : null}

                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span
                          className={`font-medium ${
                            isDone || isCancelled
                              ? "line-through text-[var(--text-secondary)]"
                              : "text-[var(--text-primary)]"
                          }`}
                        >
                          {task.title}
                        </span>
                        <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                          {task.status.replace("_", " ")}
                        </span>
                        <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                          {task.priority}
                        </span>
                        {task.estimatedMinutes && (
                          <span className="text-[11px] text-[var(--text-secondary)]">
                            {task.estimatedMinutes}m est
                          </span>
                        )}
                        {(totalTimeSeconds > 0 || isRunningOnThis) && (
                          <span className="inline-flex items-center gap-1 text-[11px] text-[var(--text-secondary)]">
                            <Clock className="h-3 w-3" />
                            {formatDurationSeconds(totalTimeSeconds)}
                            {isRunningOnThis ? " · Running" : ""}
                          </span>
                        )}
                      </div>
                      {task.description && (
                        <p className="mt-0.5 text-[var(--text-secondary)]">{task.description}</p>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center gap-1">
                    {isTimerEligible && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => void handleTimerClick(task)}
                        aria-label={
                          isRunningOnThis
                            ? `Stop timer for ${task.title}`
                            : `Start timer for ${task.title}`
                        }
                        className={`inline-flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium ${
                          isRunningOnThis
                            ? "bg-red-500/15 text-red-700 dark:text-red-300"
                            : "border border-[var(--border-subtle)] text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                        }`}
                      >
                        {isRunningOnThis ? (
                          <>
                            <Square className="h-3 w-3" />
                            Stop
                          </>
                        ) : (
                          <>
                            <Play className="h-3 w-3" />
                            Start Timer
                          </>
                        )}
                      </button>
                    )}

                    <button
                      type="button"
                      onClick={() => openTaskTimeLogs(task.id)}
                      aria-label={`Time logs for ${task.title}`}
                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <History className="h-3.5 w-3.5" />
                    </button>

                    {!isClosed && !isDone && !isCancelled && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => void handleCancelTask(task)}
                        aria-label={`Cancel ${task.title}`}
                        className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </div>

                {resources.length > 0 && (
                  <div className="border-t border-[var(--border-subtle)] pt-1.5">
                    <button
                      type="button"
                      onClick={() =>
                        setExpandedResources((prev) => ({
                          ...prev,
                          [task.id]: !resExpanded,
                        }))
                      }
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    >
                      {resExpanded ? (
                        <ChevronDown className="h-3 w-3" />
                      ) : (
                        <ChevronRight className="h-3 w-3" />
                      )}
                      Resources ({resources.length})
                    </button>

                    {resExpanded && (
                      <ul className="mt-1.5 space-y-1">
                        {resources.map((res) => (
                          <li
                            key={res.id}
                            className="flex flex-wrap items-center justify-between gap-2 rounded bg-[var(--bg-surface)] px-2 py-1"
                          >
                            <div className="flex min-w-0 items-center gap-1.5">
                              <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                                {res.resourceType}
                              </span>
                              <a
                                href={res.url}
                                target="_blank"
                                rel="noreferrer"
                                className="inline-flex items-center gap-1 truncate font-medium text-[var(--accent)] hover:underline"
                              >
                                {res.title}
                                <ExternalLink className="h-3 w-3 shrink-0" />
                              </a>
                            </div>
                            {res.notes && (
                              <span className="text-[11px] text-[var(--text-secondary)]">
                                {res.notes}
                              </span>
                            )}
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </article>
  );
}

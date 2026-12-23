import { createPortal } from "react-dom";
import { useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  FastForward,
  History,
  Pause,
  Play,
  RotateCcw,
  Trash2,
  X,
} from "lucide-react";
import type { PlanEnrollmentSummary } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useAbandonEnrollmentMutation,
  useCompleteEnrollmentMutation,
  useEnrollInPlanMutation,
  useEnrollmentSessionsQuery,
  useJumpToPlanDayMutation,
  usePauseEnrollmentMutation,
  usePlanCurriculumQuery,
  usePlanEnrollmentsQuery,
  useRepeatCurrentDayMutation,
  useResumeEnrollmentMutation,
  useRevisitPlanDayMutation,
  useStartPlanDaySessionMutation,
  useUpdatePlanMutation,
} from "./plan-queries";

function enrollmentBadgeClass(status: string): string {
  switch (status) {
    case "active":
      return "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300";
    case "paused":
      return "bg-amber-500/15 text-amber-700 dark:text-amber-300";
    case "completed":
      return "bg-sky-500/15 text-sky-700 dark:text-sky-300";
    default:
      return "bg-[var(--bg-muted)] text-[var(--text-secondary)]";
  }
}

function sessionKindLabel(kind: string): string {
  switch (kind) {
    case "revisit":
      return "Revisit";
    case "repeat":
      return "Repeat";
    default:
      return "Progression";
  }
}

export function PlanDetailDrawer() {
  const planId = useUiStore((s) => s.planDetailId);
  const planSessionId = useUiStore((s) => s.planSessionId);
  const closeDrawer = useUiStore((s) => s.closePlanDetail);
  const openPlanSession = useUiStore((s) => s.openPlanSession);

  const containerRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const [selectedEnrollmentId, setSelectedEnrollmentId] = useState<string | null>(null);
  const [confirmAction, setConfirmAction] = useState<"complete" | "abandon" | "jump" | null>(
    null,
  );
  const [jumpTargetDay, setJumpTargetDay] = useState<number>(2);
  const [revisitTargetDay, setRevisitTargetDay] = useState<number>(1);
  const [showRevisitPicker, setShowRevisitPicker] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const {
    data: curriculum,
    isLoading: isCurriculumLoading,
    error: curriculumError,
    refetch: refetchCurriculum,
  } = usePlanCurriculumQuery(planId ?? undefined, false);

  const {
    data: enrollments = [],
    isLoading: isEnrollmentsLoading,
    error: enrollmentsError,
    refetch: refetchEnrollments,
  } = usePlanEnrollmentsQuery(planId ?? null, planId !== null);

  const liveEnrollment: PlanEnrollmentSummary | undefined = enrollments.find(
    (e) => e.enrollment.status === "active" || e.enrollment.status === "paused",
  );
  const activeHistoryEnrollment =
    enrollments.find((e) => e.enrollment.id === selectedEnrollmentId) ??
    liveEnrollment ??
    enrollments[0];

  const {
    data: sessions = [],
    isLoading: isSessionsLoading,
    error: sessionsError,
  } = useEnrollmentSessionsQuery(activeHistoryEnrollment?.enrollment.id);

  const enrollMutation = useEnrollInPlanMutation();
  const pauseMutation = usePauseEnrollmentMutation();
  const resumeMutation = useResumeEnrollmentMutation();
  const completeMutation = useCompleteEnrollmentMutation();
  const abandonMutation = useAbandonEnrollmentMutation();
  const startSessionMutation = useStartPlanDaySessionMutation();
  const jumpMutation = useJumpToPlanDayMutation();
  const revisitMutation = useRevisitPlanDayMutation();
  const repeatMutation = useRepeatCurrentDayMutation();
  const updatePlanMutation = useUpdatePlanMutation();

  const isMutating =
    updatePlanMutation.isPending ||
    enrollMutation.isPending ||
    pauseMutation.isPending ||
    resumeMutation.isPending ||
    completeMutation.isPending ||
    abandonMutation.isPending ||
    startSessionMutation.isPending ||
    jumpMutation.isPending ||
    revisitMutation.isPending ||
    repeatMutation.isPending;

  useEffect(() => {
    setSelectedEnrollmentId(null);
    setConfirmAction(null);
    setShowRevisitPicker(false);
    setActionError(null);
  }, [planId]);

  useModalFocusTrap({
    isOpen: planId !== null && planSessionId === null,
    isBusy: isMutating,
    onClose: closeDrawer,
    containerRef,
    initialFocusRef: closeBtnRef,
  });

  if (planId === null) return null;

  const runAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
      setConfirmAction(null);
      setShowRevisitPicker(false);
    } catch (err) {
      setActionError(getErrorMessage(err, "Action failed."));
    }
  };

  const totalDays = curriculum?.days.length ?? liveEnrollment?.totalDays ?? 0;
  const live = liveEnrollment?.enrollment;
  const activeSessionId = liveEnrollment?.activeSession?.id ?? null;
  const hasActiveSession = Boolean(activeSessionId);
  const canStartNextDay =
    live?.status === "active" && !hasActiveSession && totalDays > 0 && live.currentDayNumber <= totalDays;
  const canRepeatCurrentDay =
    live?.status === "active" &&
    !hasActiveSession &&
    totalDays > 0 &&
    live.currentDayNumber <= totalDays &&
    sessions.some(
      (s) =>
        s.enrollmentId === live.id &&
        s.dayNumber === live.currentDayNumber &&
        s.status === "closed",
    );
  const jumpCandidates = (curriculum?.days ?? []).filter(
    (d) => live && d.day.dayNumber > live.currentDayNumber,
  );
  const revisitCandidates = (curriculum?.days ?? []).filter(
    (d) => live && d.day.dayNumber < live.currentDayNumber,
  );

  return createPortal(
    <div
      className="fixed inset-0 z-40 flex justify-end bg-black/40"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !isMutating) {
          closeDrawer();
        }
      }}
    >
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-label="Plan details"
        tabIndex={-1}
        className="morrow-drawer-enter flex h-full w-full max-w-2xl flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-elevated)] shadow-[var(--shadow-lg)] outline-none"
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="min-w-0">
            <h2 className="truncate text-base font-semibold text-[var(--text-primary)]">
              {curriculum?.plan.title ?? "Learning Plan"}
            </h2>
            {curriculum && (
              <p className="text-xs text-[var(--text-secondary)]">
                Status: <span className="capitalize">{curriculum.plan.status}</span> · {totalDays}{" "}
                {totalDays === 1 ? "day" : "days"}
              </p>
            )}
          </div>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={closeDrawer}
            disabled={isMutating}
            aria-label="Close plan details"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          {actionError && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {actionError}
            </div>
          )}

          {isCurriculumLoading || isEnrollmentsLoading ? (
            <p className="text-sm text-[var(--text-secondary)]">Loading plan details…</p>
          ) : curriculumError || enrollmentsError ? (
            <div
              role="alert"
              className="space-y-2 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              <p>
                {getErrorMessage(
                  curriculumError ?? enrollmentsError,
                  "Failed to load plan details.",
                )}
              </p>
              <button
                type="button"
                onClick={() => {
                  void refetchCurriculum();
                  void refetchEnrollments();
                }}
                className="rounded border border-red-400/50 px-2 py-0.5 font-medium"
              >
                Retry
              </button>
            </div>
          ) : curriculum ? (
            <>
              {curriculum.plan.description && (
                <p className="text-sm text-[var(--text-secondary)]">
                  {curriculum.plan.description}
                </p>
              )}

              {/* Enrollment Control Section */}
              <section
                aria-label="Enrollment controls"
                className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                    Current Enrollment
                  </h3>
                  {liveEnrollment && live && (
                    <span
                      className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${enrollmentBadgeClass(
                        live.status,
                      )}`}
                    >
                      {live.status}
                    </span>
                  )}
                </div>

                {!liveEnrollment || !live ? (
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <p className="text-xs text-[var(--text-secondary)]">
                      {curriculum.plan.status === "draft"
                        ? "Mark this plan as Ready before enrolling."
                        : curriculum.plan.status === "archived"
                          ? "Archived plans cannot start new enrollments."
                          : totalDays === 0
                            ? "Add at least one curriculum day before enrolling."
                            : "No active enrollment for this plan."}
                    </p>
                    {curriculum.plan.status === "draft" &&
                      !curriculum.plan.deletedAt &&
                      totalDays > 0 && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            void runAction(() =>
                              updatePlanMutation.mutateAsync({
                                id: curriculum.plan.id,
                                status: "ready",
                                expectedVersion: curriculum.plan.version,
                              }),
                            )
                          }
                          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
                        >
                          <CheckCircle2 className="h-3.5 w-3.5" />
                          Mark Ready
                        </button>
                      )}
                    {curriculum.plan.status === "ready" &&
                      !curriculum.plan.deletedAt &&
                      totalDays > 0 && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() => void runAction(() => enrollMutation.mutateAsync(planId))}
                          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                        >
                          <Play className="h-3.5 w-3.5" />
                          Enroll in Plan
                        </button>
                      )}
                  </div>
                ) : (
                  <div className="space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
                      <span>
                        Progression: Day {Math.min(live.currentDayNumber, Math.max(totalDays, 1))}{" "}
                        of {totalDays}
                      </span>
                      <span>Started {live.startedAt.slice(0, 10)}</span>
                    </div>

                    {hasActiveSession && (
                      <p className="text-xs text-[var(--text-secondary)]">
                        An active session is currently open. Close it before pausing, completing,
                        jumping, or revisiting.
                      </p>
                    )}

                    <div className="flex flex-wrap items-center gap-2">
                      {activeSessionId && (
                        <button
                          type="button"
                          onClick={() => openPlanSession(activeSessionId)}
                          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white"
                        >
                          <Play className="h-3.5 w-3.5" />
                          Continue Session
                        </button>
                      )}

                      {canStartNextDay && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            void runAction(async () => {
                              const detail = await startSessionMutation.mutateAsync({
                                enrollmentId: live.id,
                                expectedVersion: live.version,
                              });
                              openPlanSession(detail.session.id);
                            })
                          }
                          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                        >
                          <Play className="h-3.5 w-3.5" />
                          Start Day {live.currentDayNumber}
                        </button>
                      )}

                      {canRepeatCurrentDay && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            void runAction(async () => {
                              const detail = await repeatMutation.mutateAsync({
                                enrollmentId: live.id,
                                expectedVersion: live.version,
                              });
                              openPlanSession(detail.session.id);
                            })
                          }
                          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] disabled:opacity-50"
                        >
                          <RotateCcw className="h-3.5 w-3.5" />
                          Repeat Day {live.currentDayNumber}
                        </button>
                      )}

                      {live.status === "active" && !hasActiveSession && jumpCandidates.length > 0 && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() => {
                            setJumpTargetDay(jumpCandidates[0].day.dayNumber);
                            setConfirmAction("jump");
                            setShowRevisitPicker(false);
                          }}
                          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] disabled:opacity-50"
                        >
                          <FastForward className="h-3.5 w-3.5" />
                          Jump Forward
                        </button>
                      )}

                      {live.status === "active" &&
                        !hasActiveSession &&
                        revisitCandidates.length > 0 && (
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() => {
                              setRevisitTargetDay(revisitCandidates[0].day.dayNumber);
                              setShowRevisitPicker((v) => !v);
                              setConfirmAction(null);
                            }}
                            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] disabled:opacity-50"
                          >
                            <History className="h-3.5 w-3.5" />
                            Revisit Earlier Day
                          </button>
                        )}

                      {live.status === "active" && !hasActiveSession && (
                        <>
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() =>
                              void runAction(() =>
                                pauseMutation.mutateAsync({
                                  enrollmentId: live.id,
                                  expectedVersion: live.version,
                                }),
                              )
                            }
                            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] disabled:opacity-50"
                          >
                            <Pause className="h-3.5 w-3.5" />
                            Pause
                          </button>
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() => {
                              setConfirmAction("complete");
                              setShowRevisitPicker(false);
                            }}
                            className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-1.5 text-xs font-medium text-emerald-700 dark:text-emerald-300 disabled:opacity-50"
                          >
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            Complete Plan
                          </button>
                        </>
                      )}

                      {live.status === "paused" && (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            void runAction(() =>
                              resumeMutation.mutateAsync({
                                enrollmentId: live.id,
                                expectedVersion: live.version,
                              }),
                            )
                          }
                          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                        >
                          <Play className="h-3.5 w-3.5" />
                          Resume
                        </button>
                      )}

                      <button
                        type="button"
                        disabled={isMutating}
                        onClick={() => {
                          setConfirmAction("abandon");
                          setShowRevisitPicker(false);
                        }}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-red-400/50 px-3 py-1.5 text-xs font-medium text-red-700 dark:text-red-300 disabled:opacity-50"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Abandon
                      </button>
                    </div>

                    {/* Revisit Picker */}
                    {showRevisitPicker && revisitCandidates.length > 0 && (
                      <div className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs">
                        <p className="font-medium text-[var(--text-primary)]">
                          Revisit an earlier day
                        </p>
                        <p className="text-[var(--text-secondary)]">
                          Opens a separate revisit session without changing your normal progression
                          cursor.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            aria-label="Select day to revisit"
                            value={revisitTargetDay}
                            onChange={(e) => setRevisitTargetDay(Number(e.target.value))}
                            className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs text-[var(--text-primary)]"
                          >
                            {revisitCandidates.map((d) => (
                              <option key={d.day.id} value={d.day.dayNumber}>
                                Day {d.day.dayNumber}: {d.day.title}
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() =>
                              void runAction(async () => {
                                const detail = await revisitMutation.mutateAsync({
                                  enrollmentId: live.id,
                                  expectedVersion: live.version,
                                  targetDayNumber: revisitTargetDay,
                                });
                                openPlanSession(detail.session.id);
                              })
                            }
                            className="rounded bg-[var(--accent)] px-2.5 py-1 font-medium text-white disabled:opacity-50"
                          >
                            Start Revisit
                          </button>
                          <button
                            type="button"
                            onClick={() => setShowRevisitPicker(false)}
                            className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-[var(--text-secondary)]"
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    )}

                    {/* Jump Forward Confirmation */}
                    {confirmAction === "jump" && jumpCandidates.length > 0 && (
                      <div className="space-y-2 rounded-lg border border-amber-400/50 bg-amber-500/10 p-3 text-xs">
                        <p className="font-medium text-[var(--text-primary)]">
                          Jump forward to a later day?
                        </p>
                        <p className="text-[var(--text-secondary)]">
                          Intermediate days will be skipped and your progression will advance to the
                          selected day.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                          <select
                            aria-label="Select target day to jump to"
                            value={jumpTargetDay}
                            onChange={(e) => setJumpTargetDay(Number(e.target.value))}
                            className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs text-[var(--text-primary)]"
                          >
                            {jumpCandidates.map((d) => (
                              <option key={d.day.id} value={d.day.dayNumber}>
                                Day {d.day.dayNumber}: {d.day.title}
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() =>
                              void runAction(async () => {
                                const detail = await jumpMutation.mutateAsync({
                                  enrollmentId: live.id,
                                  expectedVersion: live.version,
                                  targetDayNumber: jumpTargetDay,
                                });
                                openPlanSession(detail.session.id);
                              })
                            }
                            className="rounded bg-[var(--accent)] px-2.5 py-1 font-medium text-white disabled:opacity-50"
                          >
                            Confirm Jump
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmAction(null)}
                            className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-[var(--text-secondary)]"
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    )}

                    {/* Complete Confirmation */}
                    {confirmAction === "complete" && (
                      <div className="space-y-2 rounded-lg border border-emerald-400/50 bg-emerald-500/10 p-3 text-xs">
                        <p className="font-medium text-[var(--text-primary)]">
                          Complete this enrollment?
                        </p>
                        <p className="text-[var(--text-secondary)]">
                          Marks your enrollment as completed while preserving all session history.
                        </p>
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() =>
                              void runAction(() =>
                                completeMutation.mutateAsync({
                                  enrollmentId: live.id,
                                  expectedVersion: live.version,
                                }),
                              )
                            }
                            className="rounded bg-emerald-600 px-2.5 py-1 font-medium text-white disabled:opacity-50"
                          >
                            Confirm Complete
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmAction(null)}
                            className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-[var(--text-secondary)]"
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    )}

                    {/* Abandon Confirmation */}
                    {confirmAction === "abandon" && (
                      <div className="space-y-2 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs">
                        <p className="font-medium text-red-700 dark:text-red-300">
                          Abandon this enrollment?
                        </p>
                        <p className="text-[var(--text-secondary)]">
                          Any open session and active task timer will be closed. Historical sessions
                          and time logs are preserved.
                        </p>
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            disabled={isMutating}
                            onClick={() =>
                              void runAction(() =>
                                abandonMutation.mutateAsync({
                                  enrollmentId: live.id,
                                  expectedVersion: live.version,
                                }),
                              )
                            }
                            className="rounded bg-red-600 px-2.5 py-1 font-medium text-white disabled:opacity-50"
                          >
                            Confirm Abandon
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmAction(null)}
                            className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-[var(--text-secondary)]"
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </section>

              {/* Enrollment & Session History */}
              <section aria-label="Session history" className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                    Session History
                  </h3>
                  {enrollments.length > 1 && (
                    <select
                      aria-label="Select enrollment history"
                      value={activeHistoryEnrollment?.enrollment.id ?? ""}
                      onChange={(e) => setSelectedEnrollmentId(e.target.value)}
                      className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    >
                      {enrollments.map((item, idx) => (
                        <option key={item.enrollment.id} value={item.enrollment.id}>
                          Enrollment #{enrollments.length - idx} ({item.enrollment.status})
                        </option>
                      ))}
                    </select>
                  )}
                </div>

                {!activeHistoryEnrollment ? (
                  <p className="text-xs text-[var(--text-secondary)]">
                    Enroll in this plan to track learning sessions.
                  </p>
                ) : isSessionsLoading ? (
                  <p className="text-xs text-[var(--text-secondary)]">Loading sessions…</p>
                ) : sessionsError ? (
                  <p className="text-xs text-red-600 dark:text-red-400">
                    {getErrorMessage(sessionsError, "Failed to load sessions.")}
                  </p>
                ) : sessions.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">
                    No sessions started for this enrollment yet.
                  </p>
                ) : (
                  <div className="space-y-2">
                    {sessions.map((session) => (
                      <div
                        key={session.id}
                        className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2.5"
                      >
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-xs font-semibold text-[var(--text-primary)]">
                              Day {session.dayNumber}
                              {session.snapshotDayTitle ? `: ${session.snapshotDayTitle}` : ""}
                            </span>
                            <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]">
                              {sessionKindLabel(session.sessionKind)}
                            </span>
                            <span
                              className={`rounded px-1.5 py-0.5 text-[10px] font-medium capitalize ${
                                session.status === "active"
                                  ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                  : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                              }`}
                            >
                              {session.status}
                            </span>
                          </div>
                          <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                            Opened {session.openedDate}
                            {session.snapshotPhaseTitle
                              ? ` · Phase: ${session.snapshotPhaseTitle}`
                              : ""}
                          </p>
                        </div>

                        <button
                          type="button"
                          onClick={() => openPlanSession(session.id)}
                          className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                        >
                          {session.status === "active" ? "Open Session" : "Inspect Session"}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </>
          ) : null}
        </div>
      </div>
    </div>,
    document.body,
  );
}

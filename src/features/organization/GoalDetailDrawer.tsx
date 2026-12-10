import { useRef, useState, type FormEvent } from "react";
import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Circle,
  Link2,
  Pencil,
  Plus,
  RotateCcw,
  Trash2,
  Unlink,
  X,
  XCircle,
} from "lucide-react";
import type { GoalStatus, Milestone, MilestoneStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { ContextualNotesSection } from "./ContextualNotesSection";
import { OrganizationActivityList } from "./OrganizationActivityList";
import {
  useCreateMilestoneMutation,
  useDeleteGoalMutation,
  useDeleteMilestoneMutation,
  useGoalQuery,
  useLinkGoalProjectMutation,
  useMilestonesForGoalQuery,
  useProjectsQuery,
  useRestoreGoalMutation,
  useRestoreMilestoneMutation,
  useUnlinkGoalProjectMutation,
  useUpdateGoalMutation,
  useUpdateMilestoneMutation,
} from "./organization-queries";

const GOAL_STATUSES: { value: GoalStatus; label: string }[] = [
  { value: "not_started", label: "Not Started" },
  { value: "active", label: "Active" },
  { value: "paused", label: "Paused" },
  { value: "completed", label: "Completed" },
  { value: "abandoned", label: "Abandoned" },
];

export function GoalDetailDrawer() {
  const goalId = useUiStore((s) => s.goalDetailId);
  const closeDrawer = useUiStore((s) => s.closeGoalDetail);
  const openGoalModal = useUiStore((s) => s.openGoalModal);

  const containerRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const [showDeletedMilestones, setShowDeletedMilestones] = useState(false);
  const [newMilestoneTitle, setNewMilestoneTitle] = useState("");
  const [newMilestoneDate, setNewMilestoneDate] = useState("");
  const [editingMilestone, setEditingMilestone] = useState<Milestone | null>(null);
  const [editMilestoneTitle, setEditMilestoneTitle] = useState("");
  const [editMilestoneDate, setEditMilestoneDate] = useState("");
  const [selectedProjectId, setSelectedProjectId] = useState("");
  const [quickNumericValue, setQuickNumericValue] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [confirmDeleteMilestoneId, setConfirmDeleteMilestoneId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const { data: detail, isLoading, error } = useGoalQuery(goalId ?? undefined);
  const { data: milestones = [] } = useMilestonesForGoalQuery(
    goalId ?? undefined,
    showDeletedMilestones,
  );
  const { data: allProjects = [] } = useProjectsQuery({ includeDeleted: false });

  const updateGoalMutation = useUpdateGoalMutation();
  const deleteGoalMutation = useDeleteGoalMutation();
  const restoreGoalMutation = useRestoreGoalMutation();
  const createMilestoneMutation = useCreateMilestoneMutation();
  const updateMilestoneMutation = useUpdateMilestoneMutation();
  const deleteMilestoneMutation = useDeleteMilestoneMutation();
  const restoreMilestoneMutation = useRestoreMilestoneMutation();
  const linkProjectMutation = useLinkGoalProjectMutation();
  const unlinkProjectMutation = useUnlinkGoalProjectMutation();

  const isBusy =
    updateGoalMutation.isPending ||
    deleteGoalMutation.isPending ||
    restoreGoalMutation.isPending ||
    createMilestoneMutation.isPending ||
    updateMilestoneMutation.isPending ||
    deleteMilestoneMutation.isPending;

  const handleClose = () => {
    setConfirmDelete(false);
    setConfirmDeleteMilestoneId(null);
    setActionError(null);
    setEditingMilestone(null);
    closeDrawer();
  };

  useModalFocusTrap({
    isOpen: goalId !== null,
    isBusy,
    onClose: handleClose,
    containerRef,
    initialFocusRef: closeBtnRef,
  });

  if (goalId === null) return null;

  const goal = detail?.goal;
  const progress = detail?.progress;
  const linkedProjects = detail?.linkedProjects ?? [];
  const linkedProjectIds = new Set(linkedProjects.map((p) => p.id));
  const availableProjects = allProjects
    .map((p) => p.project)
    .filter((p) => p.status !== "archived" && !linkedProjectIds.has(p.id));

  const sortedMilestones = [...milestones].sort(
    (a, b) => a.sortOrder - b.sortOrder || a.createdAt.localeCompare(b.createdAt),
  );

  const runAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Goal action failed."));
    }
  };

  const handleAddMilestone = async (e: FormEvent) => {
    e.preventDefault();
    if (!goal) return;
    const trimmed = newMilestoneTitle.trim();
    if (!trimmed) {
      setActionError("Milestone title is required.");
      return;
    }
    await runAction(async () => {
      await createMilestoneMutation.mutateAsync({
        goalId: goal.id,
        title: trimmed,
        targetDate: newMilestoneDate || null,
        sortOrder: sortedMilestones.length,
      });
      setNewMilestoneTitle("");
      setNewMilestoneDate("");
    });
  };

  const handleSaveMilestoneEdit = async (e: FormEvent) => {
    e.preventDefault();
    if (!editingMilestone) return;
    const trimmed = editMilestoneTitle.trim();
    if (!trimmed) {
      setActionError("Milestone title is required.");
      return;
    }
    await runAction(async () => {
      await updateMilestoneMutation.mutateAsync({
        id: editingMilestone.id,
        expectedVersion: editingMilestone.version,
        title: trimmed,
        targetDate: editMilestoneDate || null,
      });
      setEditingMilestone(null);
    });
  };

  const handleQuickProgressSave = async (e: FormEvent) => {
    e.preventDefault();
    if (!goal) return;
    const parsed = Number.parseFloat(quickNumericValue);
    if (Number.isNaN(parsed)) {
      setActionError("Enter a valid number.");
      return;
    }
    await runAction(async () => {
      await updateGoalMutation.mutateAsync({
        id: goal.id,
        expectedVersion: goal.version,
        currentValue: parsed,
      });
      setQuickNumericValue("");
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          handleClose();
        }
      }}
    >
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-label="Goal details"
        tabIndex={-1}
        className="flex h-full w-full max-w-xl flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl outline-none"
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <h2 className="truncate text-base font-semibold text-[var(--text-primary)]">
            {goal?.title ?? "Goal Details"}
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={handleClose}
            disabled={isBusy}
            aria-label="Close goal details"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-5">
          {isLoading && <p className="text-sm text-[var(--text-secondary)]">Loading goal…</p>}
          {error && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              {getErrorMessage(error, "Failed to load goal details.")}
            </div>
          )}
          {actionError && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              {actionError}
            </div>
          )}

          {goal && progress && (
            <>
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <label htmlFor="goal-drawer-status" className="text-xs text-[var(--text-secondary)]">
                      Status:
                    </label>
                    <select
                      id="goal-drawer-status"
                      disabled={Boolean(goal.deletedAt) || isBusy}
                      value={goal.status}
                      onChange={(e) =>
                        runAction(() =>
                          updateGoalMutation.mutateAsync({
                            id: goal.id,
                            expectedVersion: goal.version,
                            status: e.target.value as GoalStatus,
                          }),
                        )
                      }
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)]"
                    >
                      {GOAL_STATUSES.map((s) => (
                        <option key={s.value} value={s.value}>
                          {s.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex items-center gap-2">
                    {!goal.deletedAt ? (
                      <>
                        <button
                          type="button"
                          onClick={() => {
                            closeDrawer();
                            openGoalModal({ mode: "edit", goal });
                          }}
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                          Edit
                        </button>
                        {!confirmDelete ? (
                          <button
                            type="button"
                            onClick={() => setConfirmDelete(true)}
                            className="inline-flex items-center gap-1 rounded-lg border border-red-400/40 px-2.5 py-1 text-xs font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                            Delete
                          </button>
                        ) : (
                          <div className="flex items-center gap-1.5">
                            <button
                              type="button"
                              disabled={deleteGoalMutation.isPending}
                              onClick={() =>
                                runAction(async () => {
                                  await deleteGoalMutation.mutateAsync({
                                    id: goal.id,
                                    expectedVersion: goal.version,
                                  });
                                  handleClose();
                                })
                              }
                              className="rounded bg-red-600 px-2 py-1 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                            >
                              Confirm Delete
                            </button>
                            <button
                              type="button"
                              disabled={deleteGoalMutation.isPending}
                              onClick={() => setConfirmDelete(false)}
                              className="text-xs text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                            >
                              Cancel
                            </button>
                          </div>
                        )}
                      </>
                    ) : (
                      <button
                        type="button"
                        onClick={() =>
                          runAction(() =>
                            restoreGoalMutation.mutateAsync({
                              id: goal.id,
                              expectedVersion: goal.version,
                            }),
                          )
                        }
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)]"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        Restore Goal
                      </button>
                    )}
                  </div>
                </div>

                {goal.description && (
                  <p className="text-sm text-[var(--text-secondary)]">{goal.description}</p>
                )}

                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)]/40 p-3.5 space-y-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium capitalize text-[var(--text-primary)]">
                      Progress ({progress.progressType.replace("_", " ")})
                    </span>
                    <span className="font-semibold text-[var(--text-primary)]">
                      {progress.percentage !== null ? `${Math.round(progress.percentage)}%` : "0%"}
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
                    <div
                      className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-[var(--duration-normal)] ease-[var(--ease-standard)]"
                      style={{ width: `${Math.min(100, Math.max(0, progress.percentage ?? 0))}%` }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                    <span>
                      {progress.progressType === "numeric"
                        ? `${progress.currentValue ?? 0} / ${progress.targetValue ?? 0} ${progress.unit ?? ""}`.trim()
                        : progress.progressType === "manual"
                          ? `Manual: ${progress.currentValue ?? 0}%`
                          : `${progress.completedUnits} / ${progress.totalUnits} completed`}
                    </span>
                    {(goal.startDate || goal.targetDate) && (
                      <span>
                        {goal.startDate ?? "—"} → {goal.targetDate ?? "—"}
                      </span>
                    )}
                  </div>

                  {(progress.progressType === "numeric" || progress.progressType === "manual") &&
                    !goal.deletedAt && (
                      <form onSubmit={handleQuickProgressSave} className="flex items-center gap-2 pt-1">
                        <input
                          type="number"
                          step="any"
                          value={quickNumericValue}
                          onChange={(e) => setQuickNumericValue(e.target.value)}
                          placeholder={
                            progress.progressType === "manual" ? "Set % (0-100)" : "Update value"
                          }
                          aria-label="Update progress value"
                          className="w-36 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                        />
                        <button
                          type="submit"
                          className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-white hover:opacity-90"
                        >
                          Update Progress
                        </button>
                      </form>
                    )}
                </div>
              </div>

              <section aria-label="Milestones" className="space-y-3">
                <div className="flex items-center justify-between">
                  <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                    Milestones ({sortedMilestones.length})
                  </h3>
                  <label className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
                    <input
                      type="checkbox"
                      checked={showDeletedMilestones}
                      onChange={(e) => setShowDeletedMilestones(e.target.checked)}
                    />
                    Show deleted
                  </label>
                </div>

                {!goal.deletedAt && (
                  <form onSubmit={handleAddMilestone} className="flex flex-wrap gap-2">
                    <input
                      type="text"
                      value={newMilestoneTitle}
                      onChange={(e) => setNewMilestoneTitle(e.target.value)}
                      placeholder="Add a milestone…"
                      aria-label="New milestone title"
                      className="min-w-[180px] flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                    <input
                      type="date"
                      value={newMilestoneDate}
                      onChange={(e) => setNewMilestoneDate(e.target.value)}
                      aria-label="New milestone target date"
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                    <button
                      type="submit"
                      className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white hover:opacity-90"
                    >
                      <Plus className="h-3.5 w-3.5" />
                      Add
                    </button>
                  </form>
                )}

                {sortedMilestones.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No milestones yet.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {sortedMilestones.map((m) => {
                      const isDeleted = Boolean(m.deletedAt);
                      const isEditing = editingMilestone?.id === m.id;
                      const nextToggleStatus: MilestoneStatus =
                        m.status === "done" ? "todo" : "done";

                      return (
                        <li
                          key={m.id}
                          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-xs"
                        >
                          {isEditing ? (
                            <form onSubmit={handleSaveMilestoneEdit} className="flex flex-wrap gap-2">
                              <input
                                type="text"
                                value={editMilestoneTitle}
                                onChange={(e) => setEditMilestoneTitle(e.target.value)}
                                aria-label="Edit milestone title"
                                className="flex-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                              />
                              <input
                                type="date"
                                value={editMilestoneDate}
                                onChange={(e) => setEditMilestoneDate(e.target.value)}
                                aria-label="Edit milestone target date"
                                className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                              />
                              <button
                                type="submit"
                                className="rounded bg-[var(--accent)] px-2 py-1 text-xs font-medium text-white"
                              >
                                Save
                              </button>
                              <button
                                type="button"
                                onClick={() => setEditingMilestone(null)}
                                className="text-xs text-[var(--text-secondary)]"
                              >
                                Cancel
                              </button>
                            </form>
                          ) : (
                            <div className="flex items-center justify-between gap-2">
                              <div className="flex min-w-0 flex-1 items-center gap-2">
                                {!isDeleted && (
                                  <button
                                    type="button"
                                    onClick={() =>
                                      runAction(() =>
                                        updateMilestoneMutation.mutateAsync({
                                          id: m.id,
                                          expectedVersion: m.version,
                                          status: nextToggleStatus,
                                        }),
                                      )
                                    }
                                    aria-label={
                                      m.status === "done"
                                        ? `Reopen milestone ${m.title}`
                                        : `Complete milestone ${m.title}`
                                    }
                                    className="text-[var(--text-secondary)] hover:text-[var(--accent)]"
                                  >
                                    {m.status === "done" ? (
                                      <CheckCircle2 className="h-4 w-4 text-emerald-600" />
                                    ) : m.status === "cancelled" ? (
                                      <XCircle className="h-4 w-4 text-amber-600" />
                                    ) : (
                                      <Circle className="h-4 w-4" />
                                    )}
                                  </button>
                                )}
                                <span
                                  className={`truncate font-medium ${
                                    m.status === "done" || m.status === "cancelled"
                                      ? "line-through text-[var(--text-secondary)]"
                                      : "text-[var(--text-primary)]"
                                  }`}
                                >
                                  {m.title}
                                </span>
                                {m.targetDate && (
                                  <span className="shrink-0 text-[11px] text-[var(--text-secondary)]">
                                    {m.targetDate}
                                  </span>
                                )}
                                {isDeleted && (
                                  <span className="rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] text-red-700 dark:text-red-300">
                                    Deleted
                                  </span>
                                )}
                              </div>

                              <div className="flex items-center gap-1">
                                {!isDeleted ? (
                                  <>
                                    <button
                                      type="button"
                                      onClick={() =>
                                        runAction(() =>
                                          updateMilestoneMutation.mutateAsync({
                                            id: m.id,
                                            expectedVersion: m.version,
                                            sortOrder: m.sortOrder - 1,
                                          }),
                                        )
                                      }
                                      aria-label={`Move milestone ${m.title} up`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                    >
                                      <ArrowUp className="h-3.5 w-3.5" />
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() =>
                                        runAction(() =>
                                          updateMilestoneMutation.mutateAsync({
                                            id: m.id,
                                            expectedVersion: m.version,
                                            sortOrder: m.sortOrder + 1,
                                          }),
                                        )
                                      }
                                      aria-label={`Move milestone ${m.title} down`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                    >
                                      <ArrowDown className="h-3.5 w-3.5" />
                                    </button>
                                    {m.status !== "cancelled" && (
                                      <button
                                        type="button"
                                        onClick={() =>
                                          runAction(() =>
                                            updateMilestoneMutation.mutateAsync({
                                              id: m.id,
                                              expectedVersion: m.version,
                                              status: "cancelled",
                                            }),
                                          )
                                        }
                                        aria-label={`Cancel milestone ${m.title}`}
                                        className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                      >
                                        <XCircle className="h-3.5 w-3.5" />
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      onClick={() => {
                                        setEditingMilestone(m);
                                        setEditMilestoneTitle(m.title);
                                        setEditMilestoneDate(m.targetDate ?? "");
                                      }}
                                      aria-label={`Edit milestone ${m.title}`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                    >
                                      <Pencil className="h-3.5 w-3.5" />
                                    </button>
                                    {confirmDeleteMilestoneId === m.id ? (
                                      <div className="flex items-center gap-1.5 rounded border border-red-400/50 bg-red-500/10 px-2 py-0.5">
                                        <span className="text-[11px] text-red-700 dark:text-red-300">
                                          Delete &ldquo;{m.title}&rdquo;?
                                        </span>
                                        <button
                                          type="button"
                                          disabled={deleteMilestoneMutation.isPending}
                                          onClick={() =>
                                            runAction(async () => {
                                              await deleteMilestoneMutation.mutateAsync({
                                                id: m.id,
                                                expectedVersion: m.version,
                                              });
                                              setConfirmDeleteMilestoneId(null);
                                            })
                                          }
                                          aria-label={`Confirm delete milestone ${m.title}`}
                                          className="rounded bg-red-600 px-1.5 py-0.5 text-[11px] font-medium text-white hover:bg-red-700 disabled:opacity-50"
                                        >
                                          Confirm
                                        </button>
                                        <button
                                          type="button"
                                          disabled={deleteMilestoneMutation.isPending}
                                          onClick={() => setConfirmDeleteMilestoneId(null)}
                                          aria-label={`Cancel delete milestone ${m.title}`}
                                          className="text-[11px] text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                                        >
                                          Cancel
                                        </button>
                                      </div>
                                    ) : (
                                      <button
                                        type="button"
                                        onClick={() => setConfirmDeleteMilestoneId(m.id)}
                                        aria-label={`Delete milestone ${m.title}`}
                                        className="rounded p-1 text-red-600 hover:bg-red-500/10"
                                      >
                                        <Trash2 className="h-3.5 w-3.5" />
                                      </button>
                                    )}
                                  </>
                                ) : (
                                  <button
                                    type="button"
                                    onClick={() =>
                                      runAction(() =>
                                        restoreMilestoneMutation.mutateAsync({
                                          id: m.id,
                                          expectedVersion: m.version,
                                        }),
                                      )
                                    }
                                    aria-label={`Restore milestone ${m.title}`}
                                    className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px]"
                                  >
                                    <RotateCcw className="h-3 w-3" />
                                    Restore
                                  </button>
                                )}
                              </div>
                            </div>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </section>

              <section aria-label="Linked projects" className="space-y-2.5">
                <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Linked Projects ({linkedProjects.length})
                </h3>
                {!goal.deletedAt && availableProjects.length > 0 && (
                  <div className="flex items-center gap-2">
                    <select
                      value={selectedProjectId}
                      onChange={(e) => setSelectedProjectId(e.target.value)}
                      aria-label="Select project to link"
                      className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    >
                      <option value="">Link a project…</option>
                      {availableProjects.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={!selectedProjectId}
                      onClick={() =>
                        runAction(async () => {
                          if (!selectedProjectId) return;
                          await linkProjectMutation.mutateAsync({
                            goalId: goal.id,
                            projectId: selectedProjectId,
                          });
                          setSelectedProjectId("");
                        })
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
                    >
                      <Link2 className="h-3.5 w-3.5" />
                      Link
                    </button>
                  </div>
                )}

                {linkedProjects.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No projects linked.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {linkedProjects.map((p) => (
                      <li
                        key={p.id}
                        className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] px-3 py-2 text-xs"
                      >
                        <div>
                          <span className="font-medium text-[var(--text-primary)]">{p.name}</span>
                          <span className="ml-2 capitalize text-[var(--text-secondary)]">
                            ({p.status.replace("_", " ")})
                          </span>
                        </div>
                        {!goal.deletedAt && (
                          <button
                            type="button"
                            onClick={() =>
                              runAction(() =>
                                unlinkProjectMutation.mutateAsync({
                                  goalId: goal.id,
                                  projectId: p.id,
                                }),
                              )
                            }
                            aria-label={`Unlink project ${p.name}`}
                            className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                          >
                            <Unlink className="h-3 w-3" />
                            Unlink
                          </button>
                        )}
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <ContextualNotesSection goalId={goal.id} onBeforeNavigate={handleClose} />

              <OrganizationActivityList entityType="goal" entityId={goal.id} />
            </>
          )}
        </div>
      </div>
    </div>
  );
}

import { useRef, useState } from "react";
import { CheckSquare, Link2, Pencil, RotateCcw, Trash2, Unlink, X } from "lucide-react";
import type { ProjectStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useTasksQuery } from "../tasks/task-queries";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { ContextualNotesSection } from "./ContextualNotesSection";
import { OrganizationActivityList } from "./OrganizationActivityList";
import {
  useDeleteProjectMutation,
  useGoalsQuery,
  useLinkGoalProjectMutation,
  useProjectQuery,
  useRestoreProjectMutation,
  useUnlinkGoalProjectMutation,
  useUpdateProjectMutation,
} from "./organization-queries";

const PROJECT_STATUSES: { value: ProjectStatus; label: string }[] = [
  { value: "planned", label: "Planned" },
  { value: "active", label: "Active" },
  { value: "on_hold", label: "On Hold" },
  { value: "completed", label: "Completed" },
  { value: "archived", label: "Archived" },
];

export function ProjectDetailDrawer() {
  const projectId = useUiStore((s) => s.projectDetailId);
  const closeDrawer = useUiStore((s) => s.closeProjectDetail);
  const openProjectModal = useUiStore((s) => s.openProjectModal);

  const containerRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const [selectedGoalId, setSelectedGoalId] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const { data: detail, isLoading, error } = useProjectQuery(projectId ?? undefined);
  const { data: allGoals = [] } = useGoalsQuery({ includeDeleted: false });
  const { data: allTasks = [] } = useTasksQuery({ includeDeleted: false }, Boolean(projectId));

  const updateMutation = useUpdateProjectMutation();
  const deleteMutation = useDeleteProjectMutation();
  const restoreMutation = useRestoreProjectMutation();
  const linkMutation = useLinkGoalProjectMutation();
  const unlinkMutation = useUnlinkGoalProjectMutation();

  const isBusy =
    updateMutation.isPending || deleteMutation.isPending || restoreMutation.isPending;

  const handleClose = () => {
    setConfirmDelete(false);
    setActionError(null);
    closeDrawer();
  };

  useModalFocusTrap({
    isOpen: projectId !== null,
    isBusy,
    onClose: handleClose,
    containerRef,
    initialFocusRef: closeBtnRef,
  });

  if (projectId === null) return null;

  const project = detail?.project;
  const linkedGoals = detail?.linkedGoals ?? [];
  const linkedGoalIds = new Set(linkedGoals.map((g) => g.id));
  const availableGoals = allGoals
    .map((g) => g.goal)
    .filter((g) => !linkedGoalIds.has(g.id));
  const linkedTasks = allTasks.filter((t) => t.projectId === projectId);

  const runAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Project action failed."));
    }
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
        aria-label="Project details"
        tabIndex={-1}
        className="flex h-full w-full max-w-xl flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl outline-none"
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <h2 className="truncate text-base font-semibold text-[var(--text-primary)]">
            {project?.name ?? "Project Details"}
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={handleClose}
            disabled={isBusy}
            aria-label="Close project details"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-5">
          {isLoading && <p className="text-sm text-[var(--text-secondary)]">Loading project…</p>}
          {error && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              {getErrorMessage(error, "Failed to load project details.")}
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

          {project && (
            <>
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <label
                      htmlFor="project-drawer-status"
                      className="text-xs text-[var(--text-secondary)]"
                    >
                      Status:
                    </label>
                    <select
                      id="project-drawer-status"
                      disabled={Boolean(project.deletedAt) || isBusy}
                      value={project.status}
                      onChange={(e) =>
                        runAction(() =>
                          updateMutation.mutateAsync({
                            id: project.id,
                            expectedVersion: project.version,
                            status: e.target.value as ProjectStatus,
                          }),
                        )
                      }
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)]"
                    >
                      {PROJECT_STATUSES.map((s) => (
                        <option key={s.value} value={s.value}>
                          {s.label}
                        </option>
                      ))}
                    </select>
                    <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-xs capitalize text-[var(--text-secondary)]">
                      {project.priority} priority
                    </span>
                  </div>

                  <div className="flex items-center gap-2">
                    {!project.deletedAt ? (
                      <>
                        <button
                          type="button"
                          onClick={() => {
                            closeDrawer();
                            openProjectModal({ mode: "edit", project });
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
                              disabled={deleteMutation.isPending}
                              onClick={() =>
                                runAction(async () => {
                                  await deleteMutation.mutateAsync({
                                    id: project.id,
                                    expectedVersion: project.version,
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
                              disabled={deleteMutation.isPending}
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
                            restoreMutation.mutateAsync({
                              id: project.id,
                              expectedVersion: project.version,
                            }),
                          )
                        }
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)]"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        Restore Project
                      </button>
                    )}
                  </div>
                </div>

                {project.description && (
                  <p className="text-sm text-[var(--text-secondary)]">{project.description}</p>
                )}

                {(project.startDate || project.targetDate) && (
                  <p className="text-xs text-[var(--text-secondary)]">
                    Timeline: {project.startDate ?? "—"} → {project.targetDate ?? "—"}
                  </p>
                )}
              </div>

              <section aria-label="Linked goals" className="space-y-2.5">
                <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Linked Goals ({linkedGoals.length})
                </h3>
                {!project.deletedAt && availableGoals.length > 0 && (
                  <div className="flex items-center gap-2">
                    <select
                      value={selectedGoalId}
                      onChange={(e) => setSelectedGoalId(e.target.value)}
                      aria-label="Select goal to link"
                      className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    >
                      <option value="">Link a goal…</option>
                      {availableGoals.map((g) => (
                        <option key={g.id} value={g.id}>
                          {g.title}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={!selectedGoalId}
                      onClick={() =>
                        runAction(async () => {
                          if (!selectedGoalId) return;
                          await linkMutation.mutateAsync({
                            goalId: selectedGoalId,
                            projectId: project.id,
                          });
                          setSelectedGoalId("");
                        })
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
                    >
                      <Link2 className="h-3.5 w-3.5" />
                      Link
                    </button>
                  </div>
                )}

                {linkedGoals.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No goals linked.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {linkedGoals.map((g) => (
                      <li
                        key={g.id}
                        className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] px-3 py-2 text-xs"
                      >
                        <span className="font-medium text-[var(--text-primary)]">{g.title}</span>
                        {!project.deletedAt && (
                          <button
                            type="button"
                            onClick={() =>
                              runAction(() =>
                                unlinkMutation.mutateAsync({
                                  goalId: g.id,
                                  projectId: project.id,
                                }),
                              )
                            }
                            aria-label={`Unlink goal ${g.title}`}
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

              <section aria-label="Linked tasks" className="space-y-2">
                <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Linked Tasks ({linkedTasks.length})
                </h3>
                {linkedTasks.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No tasks linked yet.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {linkedTasks.map((task) => (
                      <li
                        key={task.id}
                        className="flex items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] px-3 py-2 text-xs"
                      >
                        <div className="flex min-w-0 items-center gap-2">
                          <CheckSquare className="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
                          <span className="truncate font-medium text-[var(--text-primary)]">
                            {task.title}
                          </span>
                        </div>
                        <span className="capitalize text-[var(--text-secondary)]">
                          {task.status}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <ContextualNotesSection projectId={project.id} onBeforeNavigate={handleClose} />

              <OrganizationActivityList entityType="project" entityId={project.id} />
            </>
          )}
        </div>
      </div>
    </div>
  );
}

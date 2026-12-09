import { useRef, useState } from "react";
import { Archive, ArchiveRestore, Pencil, RotateCcw, Trash2, X } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { ContextualNotesSection } from "./ContextualNotesSection";
import { OrganizationActivityList } from "./OrganizationActivityList";
import {
  useAreaQuery,
  useDeleteAreaMutation,
  useGoalsQuery,
  useProjectsQuery,
  useRestoreAreaMutation,
  useUpdateAreaMutation,
} from "./organization-queries";

export function AreaDetailDrawer() {
  const areaId = useUiStore((s) => s.areaDetailId);
  const closeDrawer = useUiStore((s) => s.closeAreaDetail);
  const openAreaModal = useUiStore((s) => s.openAreaModal);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);

  const containerRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const { data: area, isLoading, error } = useAreaQuery(areaId ?? undefined);
  const { data: linkedGoals = [] } = useGoalsQuery(
    areaId ? { areaId, includeDeleted: false } : {},
  );
  const { data: linkedProjects = [] } = useProjectsQuery(
    areaId ? { areaId, includeDeleted: false } : {},
  );

  const updateMutation = useUpdateAreaMutation();
  const deleteMutation = useDeleteAreaMutation();
  const restoreMutation = useRestoreAreaMutation();

  const [confirmDelete, setConfirmDelete] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const isBusy =
    updateMutation.isPending || deleteMutation.isPending || restoreMutation.isPending;

  useModalFocusTrap({
    isOpen: areaId !== null,
    isBusy,
    onClose: () => {
      setConfirmDelete(false);
      closeDrawer();
    },
    containerRef,
    initialFocusRef: closeBtnRef,
  });

  if (areaId === null) return null;

  const handleClose = () => {
    setConfirmDelete(false);
    setActionError(null);
    closeDrawer();
  };

  const handleToggleArchive = async () => {
    if (!area) return;
    setActionError(null);
    try {
      await updateMutation.mutateAsync({
        id: area.id,
        expectedVersion: area.version,
        status: area.status === "active" ? "archived" : "active",
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update area status."));
    }
  };

  const handleDelete = async () => {
    if (!area) return;
    setActionError(null);
    try {
      await deleteMutation.mutateAsync({ id: area.id, expectedVersion: area.version });
      handleClose();
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to delete area."));
    }
  };

  const handleRestore = async () => {
    if (!area) return;
    setActionError(null);
    try {
      await restoreMutation.mutateAsync({ id: area.id, expectedVersion: area.version });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to restore area."));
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
        aria-label="Area details"
        tabIndex={-1}
        className="flex h-full w-full max-w-lg flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl outline-none"
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="flex items-center gap-2.5 min-w-0">
            {area?.color && (
              <span
                className="h-3.5 w-3.5 shrink-0 rounded-full"
                style={{ backgroundColor: area.color }}
              />
            )}
            <h2 className="truncate text-base font-semibold text-[var(--text-primary)]">
              {area?.name ?? "Area Details"}
            </h2>
          </div>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={handleClose}
            disabled={isBusy}
            aria-label="Close area details"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-5">
          {isLoading && <p className="text-sm text-[var(--text-secondary)]">Loading area…</p>}
          {error && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
            >
              {getErrorMessage(error, "Failed to load area details.")}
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

          {area && (
            <>
              <div className="space-y-3">
                <div className="flex flex-wrap items-center gap-2">
                  <span
                    className={`rounded-full px-2.5 py-0.5 text-xs font-medium capitalize ${
                      area.deletedAt
                        ? "bg-red-500/15 text-red-700 dark:text-red-300"
                        : area.status === "archived"
                          ? "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                          : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                    }`}
                  >
                    {area.deletedAt ? "Deleted" : area.status}
                  </span>
                  {area.icon && (
                    <span className="rounded-full bg-[var(--bg-muted)] px-2.5 py-0.5 text-xs text-[var(--text-secondary)]">
                      Icon: {area.icon}
                    </span>
                  )}
                  <span className="text-xs text-[var(--text-secondary)]">
                    Order: {area.sortOrder}
                  </span>
                </div>

                {area.description && (
                  <p className="text-sm text-[var(--text-secondary)]">{area.description}</p>
                )}

                <div className="flex flex-wrap gap-2 pt-1">
                  {!area.deletedAt ? (
                    <>
                      <button
                        type="button"
                        onClick={() => {
                          closeDrawer();
                          openAreaModal({ mode: "edit", area });
                        }}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                        Edit
                      </button>
                      <button
                        type="button"
                        onClick={handleToggleArchive}
                        disabled={isBusy}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                      >
                        {area.status === "active" ? (
                          <>
                            <Archive className="h-3.5 w-3.5" />
                            Archive
                          </>
                        ) : (
                          <>
                            <ArchiveRestore className="h-3.5 w-3.5" />
                            Unarchive
                          </>
                        )}
                      </button>
                      {!confirmDelete ? (
                        <button
                          type="button"
                          onClick={() => setConfirmDelete(true)}
                          className="inline-flex items-center gap-1.5 rounded-lg border border-red-400/40 px-3 py-1.5 text-xs font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          Delete
                        </button>
                      ) : (
                        <div className="flex items-center gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-2.5 py-1">
                          <span className="text-xs text-red-700 dark:text-red-300">
                            Delete area?
                          </span>
                          <button
                            type="button"
                            onClick={handleDelete}
                            disabled={isBusy}
                            className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-700"
                          >
                            Confirm
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmDelete(false)}
                            className="text-xs text-[var(--text-secondary)] hover:underline"
                          >
                            Cancel
                          </button>
                        </div>
                      )}
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={handleRestore}
                      disabled={isBusy}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Restore Area
                    </button>
                  )}
                </div>
              </div>

              <section aria-label="Linked goals" className="space-y-2">
                <div className="flex items-center justify-between">
                  <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                    Linked Goals ({linkedGoals.length})
                  </h3>
                  <button
                    type="button"
                    onClick={() => {
                      handleClose();
                      setActiveRoute("goals");
                    }}
                    className="text-xs text-[var(--accent)] hover:underline"
                  >
                    View in Goals
                  </button>
                </div>
                {linkedGoals.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No goals in this area.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {linkedGoals.map((g) => (
                      <li
                        key={g.goal.id}
                        className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] px-3 py-2 text-xs"
                      >
                        <span className="font-medium text-[var(--text-primary)]">{g.goal.title}</span>
                        <span className="text-[var(--text-secondary)]">
                          {g.progress.percentage !== null ? `${Math.round(g.progress.percentage)}%` : g.goal.status}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <section aria-label="Linked projects" className="space-y-2">
                <div className="flex items-center justify-between">
                  <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                    Linked Projects ({linkedProjects.length})
                  </h3>
                  <button
                    type="button"
                    onClick={() => {
                      handleClose();
                      setActiveRoute("projects");
                    }}
                    className="text-xs text-[var(--accent)] hover:underline"
                  >
                    View in Projects
                  </button>
                </div>
                {linkedProjects.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No projects in this area.</p>
                ) : (
                  <ul className="space-y-1.5">
                    {linkedProjects.map((p) => (
                      <li
                        key={p.project.id}
                        className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] px-3 py-2 text-xs"
                      >
                        <span className="font-medium text-[var(--text-primary)]">{p.project.name}</span>
                        <span className="capitalize text-[var(--text-secondary)]">
                          {p.project.status.replace("_", " ")}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <ContextualNotesSection areaId={area.id} onBeforeNavigate={handleClose} />

              <OrganizationActivityList entityType="area" entityId={area.id} />
            </>
          )}
        </div>
      </div>
    </div>
  );
}

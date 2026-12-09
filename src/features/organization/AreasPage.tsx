import { useState } from "react";
import {
  Archive,
  ArchiveRestore,
  ArrowDown,
  ArrowUp,
  Layers,
  Pencil,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type { Area, AreaStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { AreaDetailDrawer } from "./AreaDetailDrawer";
import { AreaFormModal } from "./AreaFormModal";
import {
  useAreasQuery,
  useDeleteAreaMutation,
  useRestoreAreaMutation,
  useUpdateAreaMutation,
} from "./organization-queries";

export function AreasPage() {
  const openAreaModal = useUiStore((s) => s.openAreaModal);
  const openAreaDetail = useUiStore((s) => s.openAreaDetail);

  const [statusFilter, setStatusFilter] = useState<AreaStatus | "all">("active");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const {
    data: areas = [],
    isLoading,
    error,
  } = useAreasQuery({
    status: statusFilter === "all" ? undefined : statusFilter,
    includeDeleted,
  });

  const updateMutation = useUpdateAreaMutation();
  const deleteMutation = useDeleteAreaMutation();
  const restoreMutation = useRestoreAreaMutation();

  const sortedAreas = [...areas].sort(
    (a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name),
  );

  const handleAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Area action failed."));
    }
  };

  const handleMove = async (area: Area, delta: number) => {
    await handleAction(() =>
      updateMutation.mutateAsync({
        id: area.id,
        expectedVersion: area.version,
        sortOrder: area.sortOrder + delta,
      }),
    );
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Areas…
      </div>
    );
  }

  if (error) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-4xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(error, "Failed to load areas.")}
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-[var(--text-primary)]">Areas</h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Organize life domains, goals, projects, tasks, habits, and notes.
          </p>
        </div>
        <button
          type="button"
          onClick={() => openAreaModal({ mode: "create" })}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-2 text-sm font-medium text-white hover:opacity-90"
        >
          <Plus className="h-4 w-4" />
          New Area
        </button>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3">
        <div className="flex items-center gap-1.5" role="group" aria-label="Area status filter">
          {(["active", "archived", "all"] as const).map((status) => (
            <button
              key={status}
              type="button"
              onClick={() => setStatusFilter(status)}
              className={`rounded-lg px-3 py-1 text-xs font-medium capitalize ${
                statusFilter === status
                  ? "bg-[var(--accent)] text-white"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              }`}
            >
              {status}
            </button>
          ))}
        </div>

        <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={includeDeleted}
            onChange={(e) => setIncludeDeleted(e.target.checked)}
          />
          Show deleted
        </label>
      </div>

      {actionError && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-sm text-red-700 dark:text-red-300"
        >
          {actionError}
        </div>
      )}

      {sortedAreas.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-10 text-center">
          <Layers className="mx-auto mb-2 h-8 w-8 text-[var(--text-secondary)]" />
          <p className="text-sm font-medium text-[var(--text-primary)]">No areas match this view</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Create an area of life to group your goals, projects, and daily work.
          </p>
        </div>
      ) : (
        <ul className="space-y-2.5">
          {sortedAreas.map((area) => {
            const isDeleted = Boolean(area.deletedAt);
            return (
              <li
                key={area.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                <button
                  type="button"
                  onClick={() => openAreaDetail(area.id)}
                  className="min-w-0 flex-1 text-left"
                >
                  <div className="flex items-center gap-2.5">
                    {area.color ? (
                      <span
                        className="h-3 w-3 shrink-0 rounded-full"
                        style={{ backgroundColor: area.color }}
                      />
                    ) : (
                      <span className="h-3 w-3 shrink-0 rounded-full bg-[var(--bg-muted)]" />
                    )}
                    <span className="truncate font-medium text-[var(--text-primary)]">
                      {area.name}
                    </span>
                    {area.icon && (
                      <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        {area.icon}
                      </span>
                    )}
                    <span
                      className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                        isDeleted
                          ? "bg-red-500/15 text-red-700 dark:text-red-300"
                          : area.status === "archived"
                            ? "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                            : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                      }`}
                    >
                      {isDeleted ? "deleted" : area.status}
                    </span>
                  </div>
                  {area.description && (
                    <p className="mt-1 line-clamp-1 text-xs text-[var(--text-secondary)]">
                      {area.description}
                    </p>
                  )}
                </button>

                <div className="flex items-center gap-1.5">
                  {!isDeleted ? (
                    <>
                      <button
                        type="button"
                        onClick={() => handleMove(area, -1)}
                        aria-label={`Move ${area.name} up`}
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <ArrowUp className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={() => handleMove(area, 1)}
                        aria-label={`Move ${area.name} down`}
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <ArrowDown className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={() => openAreaModal({ mode: "edit", area })}
                        aria-label={`Edit ${area.name}`}
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pencil className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleAction(() =>
                            updateMutation.mutateAsync({
                              id: area.id,
                              expectedVersion: area.version,
                              status: area.status === "active" ? "archived" : "active",
                            }),
                          )
                        }
                        aria-label={
                          area.status === "active"
                            ? `Archive ${area.name}`
                            : `Unarchive ${area.name}`
                        }
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        {area.status === "active" ? (
                          <Archive className="h-4 w-4" />
                        ) : (
                          <ArchiveRestore className="h-4 w-4" />
                        )}
                      </button>
                      {confirmDeleteId === area.id ? (
                        <div className="flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/10 px-2 py-1">
                          <span className="text-xs text-red-700 dark:text-red-300">
                            Delete &ldquo;{area.name}&rdquo;?
                          </span>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() =>
                              handleAction(async () => {
                                await deleteMutation.mutateAsync({
                                  id: area.id,
                                  expectedVersion: area.version,
                                });
                                setConfirmDeleteId(null);
                              })
                            }
                            aria-label={`Confirm delete ${area.name}`}
                            className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                          >
                            Confirm
                          </button>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() => setConfirmDeleteId(null)}
                            aria-label={`Cancel delete ${area.name}`}
                            className="text-xs text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                          >
                            Cancel
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setConfirmDeleteId(area.id)}
                          aria-label={`Delete ${area.name}`}
                          className="rounded-md p-1.5 text-red-600 hover:bg-red-500/10 dark:text-red-400"
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      )}
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        handleAction(() =>
                          restoreMutation.mutateAsync({
                            id: area.id,
                            expectedVersion: area.version,
                          }),
                        )
                      }
                      aria-label={`Restore ${area.name}`}
                      className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Restore
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <AreaFormModal />
      <AreaDetailDrawer />
    </div>
  );
}

import { useState } from "react";
import { Pencil, Plus, RotateCcw, Target, Trash2 } from "lucide-react";
import type { GoalStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { GoalDetailDrawer } from "./GoalDetailDrawer";
import { GoalFormModal } from "./GoalFormModal";
import {
  useAreasQuery,
  useDeleteGoalMutation,
  useGoalsQuery,
  useRestoreGoalMutation,
} from "./organization-queries";

const STATUS_OPTIONS: { value: GoalStatus | "all"; label: string }[] = [
  { value: "all", label: "All" },
  { value: "not_started", label: "Not Started" },
  { value: "active", label: "Active" },
  { value: "paused", label: "Paused" },
  { value: "completed", label: "Completed" },
  { value: "abandoned", label: "Abandoned" },
];

export function GoalsPage() {
  const openGoalModal = useUiStore((s) => s.openGoalModal);
  const openGoalDetail = useUiStore((s) => s.openGoalDetail);

  const [statusFilter, setStatusFilter] = useState<GoalStatus | "all">("all");
  const [areaFilter, setAreaFilter] = useState<string>("all");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const { data: areas = [] } = useAreasQuery({ includeDeleted: true });
  const areaById = new Map(areas.map((a) => [a.id, a]));

  const {
    data: goals = [],
    isLoading,
    error,
  } = useGoalsQuery({
    status: statusFilter === "all" ? undefined : statusFilter,
    areaId: areaFilter === "all" ? undefined : areaFilter,
    includeDeleted,
  });

  const deleteMutation = useDeleteGoalMutation();
  const restoreMutation = useRestoreGoalMutation();

  const handleAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Goal action failed."));
    }
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Goals…
      </div>
    );
  }

  if (error) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-4xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(error, "Failed to load goals.")}
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-[var(--text-primary)]">Goals</h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Track outcomes with milestones, linked projects, numeric targets, or manual progress.
          </p>
        </div>
        <button
          type="button"
          onClick={() => openGoalModal({ mode: "create" })}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-2 text-sm font-medium text-white hover:opacity-90"
        >
          <Plus className="h-4 w-4" />
          New Goal
        </button>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value as GoalStatus | "all")}
            aria-label="Filter goals by status"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          >
            {STATUS_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>

          <select
            value={areaFilter}
            onChange={(e) => setAreaFilter(e.target.value)}
            aria-label="Filter goals by area"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          >
            <option value="all">All Areas</option>
            {areas
              .filter((a) => !a.deletedAt)
              .map((area) => (
                <option key={area.id} value={area.id}>
                  {area.name}
                </option>
              ))}
          </select>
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

      {goals.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-10 text-center">
          <Target className="mx-auto mb-2 h-8 w-8 text-[var(--text-secondary)]" />
          <p className="text-sm font-medium text-[var(--text-primary)]">No goals match this view</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Create a goal to define milestones and link supporting projects.
          </p>
        </div>
      ) : (
        <ul className="space-y-3">
          {goals.map(({ goal, progress, milestones, linkedProjects }) => {
            const isDeleted = Boolean(goal.deletedAt);
            const area = goal.areaId ? areaById.get(goal.areaId) : undefined;
            const pct = Math.min(100, Math.max(0, Math.round(progress.percentage ?? 0)));

            return (
              <li
                key={goal.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2.5"
              >
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <button
                    type="button"
                    onClick={() => openGoalDetail(goal.id)}
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium text-[var(--text-primary)]">{goal.title}</span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                          isDeleted
                            ? "bg-red-500/15 text-red-700 dark:text-red-300"
                            : goal.status === "completed"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                        }`}
                      >
                        {isDeleted ? "deleted" : goal.status.replace("_", " ")}
                      </span>
                      {area && (
                        <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                          {area.name}
                        </span>
                      )}
                    </div>
                    {goal.description && (
                      <p className="mt-1 line-clamp-1 text-xs text-[var(--text-secondary)]">
                        {goal.description}
                      </p>
                    )}
                  </button>

                  <div className="flex items-center gap-1.5">
                    {!isDeleted ? (
                      <>
                        <button
                          type="button"
                          onClick={() => openGoalModal({ mode: "edit", goal })}
                          aria-label={`Edit ${goal.title}`}
                          className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Pencil className="h-4 w-4" />
                        </button>
                        {confirmDeleteId === goal.id ? (
                          <div className="flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/10 px-2 py-1">
                            <span className="text-xs text-red-700 dark:text-red-300">
                              Delete &ldquo;{goal.title}&rdquo;?
                            </span>
                            <button
                              type="button"
                              disabled={deleteMutation.isPending}
                              onClick={() =>
                                handleAction(async () => {
                                  await deleteMutation.mutateAsync({
                                    id: goal.id,
                                    expectedVersion: goal.version,
                                  });
                                  setConfirmDeleteId(null);
                                })
                              }
                              aria-label={`Confirm delete ${goal.title}`}
                              className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                            >
                              Confirm
                            </button>
                            <button
                              type="button"
                              disabled={deleteMutation.isPending}
                              onClick={() => setConfirmDeleteId(null)}
                              aria-label={`Cancel delete ${goal.title}`}
                              className="text-xs text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                            >
                              Cancel
                            </button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            onClick={() => setConfirmDeleteId(goal.id)}
                            aria-label={`Delete ${goal.title}`}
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
                              id: goal.id,
                              expectedVersion: goal.version,
                            }),
                          )
                        }
                        aria-label={`Restore ${goal.title}`}
                        className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        Restore
                      </button>
                    )}
                  </div>
                </div>

                <div className="space-y-1">
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
                    <div
                      className="h-full rounded-full bg-[var(--accent)]"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
                    <span>
                      {pct}% · {progress.progressType.replace("_", " ")}
                    </span>
                    <span>
                      {milestones.length} milestones · {linkedProjects.length} projects
                    </span>
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <GoalFormModal />
      <GoalDetailDrawer />
    </div>
  );
}

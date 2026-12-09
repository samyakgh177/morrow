import { useState } from "react";
import { Archive, CheckCircle2, FolderKanban, Pencil, Plus, RotateCcw, Trash2 } from "lucide-react";
import type { Priority, ProjectStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { ProjectDetailDrawer } from "./ProjectDetailDrawer";
import { ProjectFormModal } from "./ProjectFormModal";
import {
  useAreasQuery,
  useDeleteProjectMutation,
  useProjectsQuery,
  useRestoreProjectMutation,
  useUpdateProjectMutation,
} from "./organization-queries";

const STATUS_OPTIONS: { value: ProjectStatus | "all"; label: string }[] = [
  { value: "all", label: "All Statuses" },
  { value: "planned", label: "Planned" },
  { value: "active", label: "Active" },
  { value: "on_hold", label: "On Hold" },
  { value: "completed", label: "Completed" },
  { value: "archived", label: "Archived" },
];

const PRIORITY_OPTIONS: { value: Priority | "all"; label: string }[] = [
  { value: "all", label: "All Priorities" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "urgent", label: "Urgent" },
];

export function ProjectsPage() {
  const openProjectModal = useUiStore((s) => s.openProjectModal);
  const openProjectDetail = useUiStore((s) => s.openProjectDetail);

  const [statusFilter, setStatusFilter] = useState<ProjectStatus | "all">("all");
  const [priorityFilter, setPriorityFilter] = useState<Priority | "all">("all");
  const [areaFilter, setAreaFilter] = useState<string>("all");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const { data: areas = [] } = useAreasQuery({ includeDeleted: true });
  const areaById = new Map(areas.map((a) => [a.id, a]));

  const {
    data: projects = [],
    isLoading,
    error,
  } = useProjectsQuery({
    status: statusFilter === "all" ? undefined : statusFilter,
    areaId: areaFilter === "all" ? undefined : areaFilter,
    includeDeleted,
  });

  const updateMutation = useUpdateProjectMutation();
  const deleteMutation = useDeleteProjectMutation();
  const restoreMutation = useRestoreProjectMutation();

  const filteredProjects =
    priorityFilter === "all"
      ? projects
      : projects.filter((p) => p.project.priority === priorityFilter);

  const handleAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Project action failed."));
    }
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Projects…
      </div>
    );
  }

  if (error) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-4xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(error, "Failed to load projects.")}
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-[var(--text-primary)]">Projects</h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Manage multi-step initiatives, link them to goals, and organize tasks and notes.
          </p>
        </div>
        <button
          type="button"
          onClick={() => openProjectModal({ mode: "create" })}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-2 text-sm font-medium text-white hover:opacity-90"
        >
          <Plus className="h-4 w-4" />
          New Project
        </button>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value as ProjectStatus | "all")}
            aria-label="Filter projects by status"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          >
            {STATUS_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>

          <select
            value={priorityFilter}
            onChange={(e) => setPriorityFilter(e.target.value as Priority | "all")}
            aria-label="Filter projects by priority"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          >
            {PRIORITY_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>

          <select
            value={areaFilter}
            onChange={(e) => setAreaFilter(e.target.value)}
            aria-label="Filter projects by area"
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

      {filteredProjects.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-10 text-center">
          <FolderKanban className="mx-auto mb-2 h-8 w-8 text-[var(--text-secondary)]" />
          <p className="text-sm font-medium text-[var(--text-primary)]">No projects match this view</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Create a project to coordinate tasks, notes, and goal progress.
          </p>
        </div>
      ) : (
        <ul className="space-y-2.5">
          {filteredProjects.map(({ project, linkedGoals }) => {
            const isDeleted = Boolean(project.deletedAt);
            const area = project.areaId ? areaById.get(project.areaId) : undefined;

            return (
              <li
                key={project.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                <button
                  type="button"
                  onClick={() => openProjectDetail(project.id)}
                  className="min-w-0 flex-1 text-left"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium text-[var(--text-primary)]">{project.name}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                        isDeleted
                          ? "bg-red-500/15 text-red-700 dark:text-red-300"
                          : project.status === "completed"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {isDeleted ? "deleted" : project.status.replace("_", " ")}
                    </span>
                    <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] capitalize text-[var(--text-secondary)]">
                      {project.priority}
                    </span>
                    {area && (
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        {area.name}
                      </span>
                    )}
                  </div>
                  <div className="mt-1 flex flex-wrap items-center gap-3 text-xs text-[var(--text-secondary)]">
                    {project.description && (
                      <span className="line-clamp-1">{project.description}</span>
                    )}
                    <span>{linkedGoals.length} linked goals</span>
                    {project.targetDate && <span>Due {project.targetDate}</span>}
                  </div>
                </button>

                <div className="flex items-center gap-1.5">
                  {!isDeleted ? (
                    <>
                      <button
                        type="button"
                        onClick={() =>
                          handleAction(() =>
                            updateMutation.mutateAsync({
                              id: project.id,
                              expectedVersion: project.version,
                              status: project.status === "completed" ? "active" : "completed",
                            }),
                          )
                        }
                        aria-label={
                          project.status === "completed"
                            ? `Reopen ${project.name}`
                            : `Complete ${project.name}`
                        }
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <CheckCircle2 className="h-4 w-4" />
                      </button>
                      {project.status !== "archived" && (
                        <button
                          type="button"
                          onClick={() =>
                            handleAction(() =>
                              updateMutation.mutateAsync({
                                id: project.id,
                                expectedVersion: project.version,
                                status: "archived",
                              }),
                            )
                          }
                          aria-label={`Archive ${project.name}`}
                          className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Archive className="h-4 w-4" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => openProjectModal({ mode: "edit", project })}
                        aria-label={`Edit ${project.name}`}
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pencil className="h-4 w-4" />
                      </button>
                      {confirmDeleteId === project.id ? (
                        <div className="flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/10 px-2 py-1">
                          <span className="text-xs text-red-700 dark:text-red-300">
                            Delete &ldquo;{project.name}&rdquo;?
                          </span>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() =>
                              handleAction(async () => {
                                await deleteMutation.mutateAsync({
                                  id: project.id,
                                  expectedVersion: project.version,
                                });
                                setConfirmDeleteId(null);
                              })
                            }
                            aria-label={`Confirm delete ${project.name}`}
                            className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                          >
                            Confirm
                          </button>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() => setConfirmDeleteId(null)}
                            aria-label={`Cancel delete ${project.name}`}
                            className="text-xs text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                          >
                            Cancel
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setConfirmDeleteId(project.id)}
                          aria-label={`Delete ${project.name}`}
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
                            id: project.id,
                            expectedVersion: project.version,
                          }),
                        )
                      }
                      aria-label={`Restore ${project.name}`}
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

      <ProjectFormModal />
      <ProjectDetailDrawer />
    </div>
  );
}

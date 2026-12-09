import { useAreasQuery, useGoalsQuery, useProjectsQuery } from "./organization-queries";

export interface RelationshipPickersProps {
  areaId: string | null;
  projectId?: string | null;
  goalId?: string | null;
  onAreaChange: (areaId: string | null) => void;
  onProjectChange?: (projectId: string | null) => void;
  onGoalChange?: (goalId: string | null) => void;
  showArea?: boolean;
  showProject?: boolean;
  showGoal?: boolean;
  disabled?: boolean;
  compact?: boolean;
  idPrefix?: string;
}

export function RelationshipPickers({
  areaId,
  projectId = null,
  goalId = null,
  onAreaChange,
  onProjectChange,
  onGoalChange,
  showArea = true,
  showProject = true,
  showGoal = true,
  disabled = false,
  compact = false,
  idPrefix = "rel",
}: RelationshipPickersProps) {
  const { data: areas = [] } = useAreasQuery({ includeDeleted: true });
  const { data: projects = [] } = useProjectsQuery({ includeDeleted: true });
  const { data: goals = [] } = useGoalsQuery({ includeDeleted: true });

  const eligibleAreas = areas.filter((a) => !a.deletedAt && a.status === "active");
  const preservedArea =
    areaId && !eligibleAreas.some((a) => a.id === areaId)
      ? areas.find((a) => a.id === areaId)
      : undefined;

  const eligibleProjects = projects
    .map((p) => p.project)
    .filter((p) => !p.deletedAt && p.status !== "archived");
  const preservedProject =
    projectId && !eligibleProjects.some((p) => p.id === projectId)
      ? projects.map((p) => p.project).find((p) => p.id === projectId)
      : undefined;

  const eligibleGoals = goals.map((g) => g.goal).filter((g) => !g.deletedAt);
  const preservedGoal =
    goalId && !eligibleGoals.some((g) => g.id === goalId)
      ? goals.map((g) => g.goal).find((g) => g.id === goalId)
      : undefined;

  const selectClass = compact
    ? "w-full rounded-md border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs text-[var(--text-primary)]"
    : "w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm text-[var(--text-primary)]";

  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
      {showArea && (
        <div>
          <label
            htmlFor={`${idPrefix}-area-select`}
            className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
          >
            Area
          </label>
          <select
            id={`${idPrefix}-area-select`}
            aria-label="Area"
            disabled={disabled}
            value={areaId ?? ""}
            onChange={(e) => onAreaChange(e.target.value || null)}
            className={selectClass}
          >
            <option value="">No area</option>
            {preservedArea && (
              <option value={preservedArea.id}>
                {preservedArea.name} ({preservedArea.deletedAt ? "deleted" : "archived"})
              </option>
            )}
            {eligibleAreas.map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
          </select>
        </div>
      )}

      {showProject && onProjectChange && (
        <div>
          <label
            htmlFor={`${idPrefix}-project-select`}
            className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
          >
            Project
          </label>
          <select
            id={`${idPrefix}-project-select`}
            aria-label="Project"
            disabled={disabled}
            value={projectId ?? ""}
            onChange={(e) => onProjectChange(e.target.value || null)}
            className={selectClass}
          >
            <option value="">No project</option>
            {preservedProject && (
              <option value={preservedProject.id}>
                {preservedProject.name} ({preservedProject.deletedAt ? "deleted" : "archived"})
              </option>
            )}
            {eligibleProjects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </div>
      )}

      {showGoal && onGoalChange && (
        <div>
          <label
            htmlFor={`${idPrefix}-goal-select`}
            className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
          >
            Goal
          </label>
          <select
            id={`${idPrefix}-goal-select`}
            aria-label="Goal"
            disabled={disabled}
            value={goalId ?? ""}
            onChange={(e) => onGoalChange(e.target.value || null)}
            className={selectClass}
          >
            <option value="">No goal</option>
            {preservedGoal && (
              <option value={preservedGoal.id}>
                {preservedGoal.title} (deleted)
              </option>
            )}
            {eligibleGoals.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
              </option>
            ))}
          </select>
        </div>
      )}
    </div>
  );
}

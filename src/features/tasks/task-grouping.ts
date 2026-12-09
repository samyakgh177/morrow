import type { AppSettings, TaskExecution_Serialize } from "../../lib/bindings";

export interface PlanTaskGroup {
  key: string;
  planName: string;
  dayNumber: number | null;
  phaseTitle: string | null;
  tasks: TaskExecution_Serialize[];
}

export function filterVisibleTasks(
  tasks: TaskExecution_Serialize[],
  settings?: AppSettings,
): TaskExecution_Serialize[] {
  const showCompleted = settings?.showCompletedTasks ?? true;
  const showCancelled = settings?.showCancelledTasks ?? false;

  return tasks.filter((task) => {
    if (task.deletedAt !== null) {
      return false;
    }
    if (task.status === "done" && !showCompleted) {
      return false;
    }
    if (task.status === "cancelled" && !showCancelled) {
      return false;
    }
    return true;
  });
}

export function sortBySortOrder(tasks: TaskExecution_Serialize[]): TaskExecution_Serialize[] {
  return [...tasks].sort((a, b) => {
    if (a.sortOrder !== b.sortOrder) {
      return a.sortOrder - b.sortOrder;
    }
    return a.createdAt.localeCompare(b.createdAt);
  });
}

export function sortTimedTasks(tasks: TaskExecution_Serialize[]): TaskExecution_Serialize[] {
  return [...tasks].sort((a, b) => {
    const startA = a.plannedStart ?? "";
    const startB = b.plannedStart ?? "";
    if (startA !== startB) {
      return startA.localeCompare(startB);
    }
    if (a.sortOrder !== b.sortOrder) {
      return a.sortOrder - b.sortOrder;
    }
    return a.createdAt.localeCompare(b.createdAt);
  });
}

export function groupPlanTasks(tasks: TaskExecution_Serialize[]): PlanTaskGroup[] {
  const groups = new Map<string, PlanTaskGroup>();
  for (const task of tasks) {
    if (task.source !== "plan") {
      continue;
    }
    const key = task.planDaySessionId ?? `${task.snapshotPlanName ?? "plan"}:${task.snapshotDayNumber ?? 0}`;
    const existing = groups.get(key);
    if (existing) {
      existing.tasks.push(task);
    } else {
      groups.set(key, {
        key,
        planName: task.snapshotPlanName ?? "Learning Plan",
        dayNumber: task.snapshotDayNumber,
        phaseTitle: task.snapshotPhaseTitle,
        tasks: [task],
      });
    }
  }
  return Array.from(groups.values());
}

/**
 * Computes a complete active-manual reorder list for `scheduledDate` (or `null` for unscheduled),
 * swapping `taskId` with its neighbor in the rendered `visibleOrder` while preserving any
 * hidden completed/cancelled manual tasks in that schedule group.
 */
export function buildCompleteReorderedIds(
  allTasks: TaskExecution_Serialize[],
  scheduledDate: string | null,
  visibleManualIds: string[],
  taskId: string,
  direction: "up" | "down",
): string[] | null {
  const visibleIdx = visibleManualIds.indexOf(taskId);
  const targetVisibleIdx = direction === "up" ? visibleIdx - 1 : visibleIdx + 1;
  if (visibleIdx < 0 || targetVisibleIdx < 0 || targetVisibleIdx >= visibleManualIds.length) {
    return null;
  }

  const neighborId = visibleManualIds[targetVisibleIdx];
  const fullGroup = sortBySortOrder(
    allTasks.filter(
      (t) => t.source === "manual" && t.deletedAt === null && t.scheduledDate === scheduledDate,
    ),
  );
  const fullIds = fullGroup.map((t) => t.id);
  const idxA = fullIds.indexOf(taskId);
  const idxB = fullIds.indexOf(neighborId);
  if (idxA < 0 || idxB < 0) {
    return null;
  }

  const next = [...fullIds];
  [next[idxA], next[idxB]] = [next[idxB], next[idxA]];
  return next;
}

import { useState, type FormEvent } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  ExternalLink,
  Pencil,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type {
  PlanDay,
  PlanResourceType,
  PlanStatus,
  PlanTask,
  PlanTaskResource,
  Priority,
} from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import {
  useCreatePlanDayMutation,
  useCreatePlanTaskMutation,
  useCreatePlanTaskResourceMutation,
  useDeletePlanDayMutation,
  useDeletePlanMutation,
  useDeletePlanTaskMutation,
  useDeletePlanTaskResourceMutation,
  usePlanActivityQuery,
  usePlanCurriculumQuery,
  useReorderPlanDaysMutation,
  useReorderPlanTaskResourcesMutation,
  useReorderPlanTasksMutation,
  useRestorePlanDayMutation,
  useRestorePlanMutation,
  useRestorePlanTaskMutation,
  useRestorePlanTaskResourceMutation,
  useUpdatePlanDayMutation,
  useUpdatePlanMutation,
  useUpdatePlanTaskMutation,
  useUpdatePlanTaskResourceMutation,
} from "./plan-queries";

const PLAN_STATUSES: { value: PlanStatus; label: string }[] = [
  { value: "draft", label: "Draft" },
  { value: "ready", label: "Ready" },
  { value: "archived", label: "Archived" },
];

const PRIORITIES: { value: Priority; label: string }[] = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "urgent", label: "Urgent" },
];

const RESOURCE_TYPES: { value: PlanResourceType; label: string }[] = [
  { value: "link", label: "Link" },
  { value: "video", label: "Video" },
  { value: "article", label: "Article" },
  { value: "doc", label: "Doc" },
  { value: "book", label: "Book" },
  { value: "exercise", label: "Exercise" },
  { value: "other", label: "Other" },
];

function swapIds(ids: string[], index: number, delta: -1 | 1): string[] | null {
  const target = index + delta;
  if (target < 0 || target >= ids.length) return null;
  const copy = [...ids];
  const tmp = copy[index];
  copy[index] = copy[target];
  copy[target] = tmp;
  return copy;
}

export function PlanEditorView({ planId }: { planId: string }) {
  const closePlanEditor = useUiStore((s) => s.closePlanEditor);
  const openPlanModal = useUiStore((s) => s.openPlanModal);

  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [confirmDeletePlan, setConfirmDeletePlan] = useState(false);

  // Add Day form
  const [showAddDay, setShowAddDay] = useState(false);
  const [newDayTitle, setNewDayTitle] = useState("");
  const [newDayPhaseTitle, setNewDayPhaseTitle] = useState("");
  const [newDayPhaseOrder, setNewDayPhaseOrder] = useState("0");
  const [newDayDesc, setNewDayDesc] = useState("");

  // Edit Day state
  const [editingDay, setEditingDay] = useState<PlanDay | null>(null);
  const [editDayTitle, setEditDayTitle] = useState("");
  const [editDayPhaseTitle, setEditDayPhaseTitle] = useState("");
  const [editDayPhaseOrder, setEditDayPhaseOrder] = useState("0");
  const [editDayDesc, setEditDayDesc] = useState("");
  const [confirmDeleteDayId, setConfirmDeleteDayId] = useState<string | null>(null);

  // Add Task state (keyed by dayId)
  const [addingTaskDayId, setAddingTaskDayId] = useState<string | null>(null);
  const [newTaskTitle, setNewTaskTitle] = useState("");
  const [newTaskDesc, setNewTaskDesc] = useState("");
  const [newTaskPriority, setNewTaskPriority] = useState<Priority>("medium");
  const [newTaskMinutes, setNewTaskMinutes] = useState("");
  const [newTaskStart, setNewTaskStart] = useState("");
  const [newTaskEnd, setNewTaskEnd] = useState("");
  const [newTaskNotes, setNewTaskNotes] = useState("");

  // Edit Task state
  const [editingTask, setEditingTask] = useState<PlanTask | null>(null);
  const [editTaskTitle, setEditTaskTitle] = useState("");
  const [editTaskDesc, setEditTaskDesc] = useState("");
  const [editTaskPriority, setEditTaskPriority] = useState<Priority>("medium");
  const [editTaskMinutes, setEditTaskMinutes] = useState("");
  const [editTaskStart, setEditTaskStart] = useState("");
  const [editTaskEnd, setEditTaskEnd] = useState("");
  const [editTaskNotes, setEditTaskNotes] = useState("");
  const [confirmDeleteTaskId, setConfirmDeleteTaskId] = useState<string | null>(null);

  // Add Resource state (keyed by taskId)
  const [addingResourceTaskId, setAddingResourceTaskId] = useState<string | null>(null);
  const [newResTitle, setNewResTitle] = useState("");
  const [newResUrl, setNewResUrl] = useState("");
  const [newResType, setNewResType] = useState<PlanResourceType>("link");
  const [newResNotes, setNewResNotes] = useState("");

  // Edit Resource state
  const [editingResource, setEditingResource] = useState<PlanTaskResource | null>(null);
  const [editResTitle, setEditResTitle] = useState("");
  const [editResUrl, setEditResUrl] = useState("");
  const [editResType, setEditResType] = useState<PlanResourceType>("link");
  const [editResNotes, setEditResNotes] = useState("");
  const [confirmDeleteResId, setConfirmDeleteResId] = useState<string | null>(null);

  const {
    data: curriculum,
    isLoading,
    error,
    refetch,
  } = usePlanCurriculumQuery(planId, includeDeleted);

  const {
    data: activity = [],
    isLoading: isActivityLoading,
    error: activityError,
    refetch: refetchActivity,
  } = usePlanActivityQuery(planId);

  const updatePlanMutation = useUpdatePlanMutation();
  const deletePlanMutation = useDeletePlanMutation();
  const restorePlanMutation = useRestorePlanMutation();

  const createDayMutation = useCreatePlanDayMutation();
  const updateDayMutation = useUpdatePlanDayMutation();
  const deleteDayMutation = useDeletePlanDayMutation();
  const restoreDayMutation = useRestorePlanDayMutation();
  const reorderDaysMutation = useReorderPlanDaysMutation();

  const createTaskMutation = useCreatePlanTaskMutation();
  const updateTaskMutation = useUpdatePlanTaskMutation();
  const deleteTaskMutation = useDeletePlanTaskMutation();
  const restoreTaskMutation = useRestorePlanTaskMutation();
  const reorderTasksMutation = useReorderPlanTasksMutation();

  const createResMutation = useCreatePlanTaskResourceMutation();
  const updateResMutation = useUpdatePlanTaskResourceMutation();
  const deleteResMutation = useDeletePlanTaskResourceMutation();
  const restoreResMutation = useRestorePlanTaskResourceMutation();
  const reorderResMutation = useReorderPlanTaskResourcesMutation();

  const isBusy =
    updatePlanMutation.isPending ||
    deletePlanMutation.isPending ||
    restorePlanMutation.isPending ||
    createDayMutation.isPending ||
    updateDayMutation.isPending ||
    deleteDayMutation.isPending ||
    reorderDaysMutation.isPending ||
    createTaskMutation.isPending ||
    updateTaskMutation.isPending ||
    deleteTaskMutation.isPending ||
    reorderTasksMutation.isPending ||
    createResMutation.isPending ||
    updateResMutation.isPending ||
    deleteResMutation.isPending ||
    reorderResMutation.isPending;

  const runAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Curriculum operation failed."));
    }
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Plan Curriculum…
      </div>
    );
  }

  if (error || !curriculum) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-4xl space-y-3 rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        <p>{getErrorMessage(error, "Failed to load plan curriculum.")}</p>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void refetch()}
            className="rounded-lg border border-red-400/50 px-3 py-1.5 text-xs font-medium hover:bg-red-500/10"
          >
            Retry
          </button>
          <button
            type="button"
            onClick={closePlanEditor}
            className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          >
            Back to Plans
          </button>
        </div>
      </div>
    );
  }

  const { plan, days } = curriculum;
  const activeDayIds = days.filter((d) => !d.day.deletedAt).map((d) => d.day.id);
  const totalTasks = days.reduce((acc, d) => acc + d.tasks.length, 0);

  const handleAddDay = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = newDayTitle.trim();
    if (!trimmed) {
      setActionError("Day title is required.");
      return;
    }
    const parsedOrder = Number.parseInt(newDayPhaseOrder, 10);
    if (Number.isNaN(parsedOrder) || parsedOrder < 0) {
      setActionError("Phase order must be 0 or greater.");
      return;
    }
    await runAction(async () => {
      await createDayMutation.mutateAsync({
        planId: plan.id,
        title: trimmed,
        phaseTitle: newDayPhaseTitle.trim() || null,
        phaseOrder: parsedOrder,
        description: newDayDesc.trim() || null,
      });
      setNewDayTitle("");
      setNewDayPhaseTitle("");
      setNewDayPhaseOrder("0");
      setNewDayDesc("");
      setShowAddDay(false);
    });
  };

  const handleSaveDay = async (e: FormEvent) => {
    e.preventDefault();
    if (!editingDay) return;
    const trimmed = editDayTitle.trim();
    if (!trimmed) {
      setActionError("Day title is required.");
      return;
    }
    const parsedOrder = Number.parseInt(editDayPhaseOrder, 10);
    if (Number.isNaN(parsedOrder) || parsedOrder < 0) {
      setActionError("Phase order must be 0 or greater.");
      return;
    }
    await runAction(async () => {
      await updateDayMutation.mutateAsync({
        id: editingDay.id,
        expectedVersion: editingDay.version,
        title: trimmed,
        phaseTitle: editDayPhaseTitle.trim() || null,
        phaseOrder: parsedOrder,
        description: editDayDesc.trim() || null,
      });
      setEditingDay(null);
    });
  };

  const handleAddTask = async (e: FormEvent, dayId: string) => {
    e.preventDefault();
    const trimmed = newTaskTitle.trim();
    if (!trimmed) {
      setActionError("Task title is required.");
      return;
    }
    const parsedMinutes = newTaskMinutes.trim() ? Number.parseInt(newTaskMinutes, 10) : null;
    if (parsedMinutes !== null && (Number.isNaN(parsedMinutes) || parsedMinutes <= 0)) {
      setActionError("Estimated minutes must be a positive integer.");
      return;
    }
    await runAction(async () => {
      await createTaskMutation.mutateAsync({
        planDayId: dayId,
        title: trimmed,
        description: newTaskDesc.trim() || null,
        priority: newTaskPriority,
        estimatedMinutes: parsedMinutes,
        plannedStart: newTaskStart.trim() || null,
        plannedEnd: newTaskEnd.trim() || null,
        notes: newTaskNotes.trim() || null,
      });
      setNewTaskTitle("");
      setNewTaskDesc("");
      setNewTaskPriority("medium");
      setNewTaskMinutes("");
      setNewTaskStart("");
      setNewTaskEnd("");
      setNewTaskNotes("");
      setAddingTaskDayId(null);
    });
  };

  const handleSaveTask = async (e: FormEvent) => {
    e.preventDefault();
    if (!editingTask) return;
    const trimmed = editTaskTitle.trim();
    if (!trimmed) {
      setActionError("Task title is required.");
      return;
    }
    const parsedMinutes = editTaskMinutes.trim() ? Number.parseInt(editTaskMinutes, 10) : null;
    if (parsedMinutes !== null && (Number.isNaN(parsedMinutes) || parsedMinutes <= 0)) {
      setActionError("Estimated minutes must be a positive integer.");
      return;
    }
    await runAction(async () => {
      await updateTaskMutation.mutateAsync({
        id: editingTask.id,
        expectedVersion: editingTask.version,
        title: trimmed,
        description: editTaskDesc.trim() || null,
        priority: editTaskPriority,
        estimatedMinutes: parsedMinutes,
        plannedStart: editTaskStart.trim() || null,
        plannedEnd: editTaskEnd.trim() || null,
        notes: editTaskNotes.trim() || null,
      });
      setEditingTask(null);
    });
  };

  const handleAddResource = async (e: FormEvent, taskId: string) => {
    e.preventDefault();
    const trimmedTitle = newResTitle.trim();
    const trimmedUrl = newResUrl.trim();
    if (!trimmedTitle || !trimmedUrl) {
      setActionError("Resource title and URL are required.");
      return;
    }
    await runAction(async () => {
      await createResMutation.mutateAsync({
        planTaskId: taskId,
        title: trimmedTitle,
        url: trimmedUrl,
        resourceType: newResType,
        notes: newResNotes.trim() || null,
      });
      setNewResTitle("");
      setNewResUrl("");
      setNewResType("link");
      setNewResNotes("");
      setAddingResourceTaskId(null);
    });
  };

  const handleSaveResource = async (e: FormEvent) => {
    e.preventDefault();
    if (!editingResource) return;
    const trimmedTitle = editResTitle.trim();
    const trimmedUrl = editResUrl.trim();
    if (!trimmedTitle || !trimmedUrl) {
      setActionError("Resource title and URL are required.");
      return;
    }
    await runAction(async () => {
      await updateResMutation.mutateAsync({
        id: editingResource.id,
        expectedVersion: editingResource.version,
        title: trimmedTitle,
        url: trimmedUrl,
        resourceType: editResType,
        notes: editResNotes.trim() || null,
      });
      setEditingResource(null);
    });
  };

  return (
    <div className="mx-auto max-w-4xl space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <button
            type="button"
            onClick={closePlanEditor}
            aria-label="Back to Plans"
            className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Plans
          </button>
          <div className="min-w-0">
            <h1 className="truncate text-xl font-semibold text-[var(--text-primary)]">
              {plan.title}
            </h1>
            <p className="text-xs text-[var(--text-secondary)]">
              {days.length} days · {totalTasks} tasks
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {!plan.deletedAt ? (
            <>
              <select
                value={plan.status}
                disabled={isBusy}
                aria-label="Plan status"
                onChange={(e) =>
                  runAction(() =>
                    updatePlanMutation.mutateAsync({
                      id: plan.id,
                      expectedVersion: plan.version,
                      status: e.target.value as PlanStatus,
                    }),
                  )
                }
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)]"
              >
                {PLAN_STATUSES.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </select>

              <button
                type="button"
                onClick={() => openPlanModal({ mode: "edit", plan })}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
              >
                <Pencil className="h-3.5 w-3.5" />
                Edit Plan
              </button>

              {confirmDeletePlan ? (
                <div className="flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/10 px-2.5 py-1">
                  <span className="text-xs text-red-700 dark:text-red-300">
                    Delete &ldquo;{plan.title}&rdquo;?
                  </span>
                  <button
                    type="button"
                    disabled={deletePlanMutation.isPending}
                    onClick={() =>
                      runAction(async () => {
                        await deletePlanMutation.mutateAsync({
                          id: plan.id,
                          expectedVersion: plan.version,
                        });
                        closePlanEditor();
                      })
                    }
                    className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white disabled:opacity-50"
                  >
                    Confirm
                  </button>
                  <button
                    type="button"
                    disabled={deletePlanMutation.isPending}
                    onClick={() => setConfirmDeletePlan(false)}
                    className="text-xs text-[var(--text-secondary)]"
                  >
                    Cancel
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => setConfirmDeletePlan(true)}
                  className="inline-flex items-center gap-1 rounded-lg border border-red-400/40 px-2.5 py-1.5 text-xs font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Delete
                </button>
              )}
            </>
          ) : (
            <button
              type="button"
              disabled={restorePlanMutation.isPending}
              onClick={() =>
                runAction(() =>
                  restorePlanMutation.mutateAsync({
                    id: plan.id,
                    expectedVersion: plan.version,
                  }),
                )
              }
              className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)]"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Restore Plan
            </button>
          )}
        </div>
      </div>

      {plan.description && (
        <p className="text-sm text-[var(--text-secondary)]">{plan.description}</p>
      )}

      {actionError && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-xs text-red-700 dark:text-red-300"
        >
          <span>{actionError}</span>
          <button
            type="button"
            onClick={() => {
              setActionError(null);
              void refetch();
            }}
            className="rounded border border-red-400/50 px-2 py-0.5 font-medium hover:bg-red-500/10"
          >
            Reload Plan
          </button>
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-sm font-semibold text-[var(--text-primary)]">Curriculum Days</h2>
        <div className="flex items-center gap-3">
          <label className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={includeDeleted}
              onChange={(e) => setIncludeDeleted(e.target.checked)}
            />
            Show deleted
          </label>
          {!plan.deletedAt && (
            <button
              type="button"
              onClick={() => setShowAddDay((v) => !v)}
              className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white hover:opacity-90"
            >
              <Plus className="h-3.5 w-3.5" />
              Add Day
            </button>
          )}
        </div>
      </div>

      {showAddDay && !plan.deletedAt && (
        <form
          onSubmit={handleAddDay}
          className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
        >
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <input
              type="text"
              value={newDayTitle}
              onChange={(e) => setNewDayTitle(e.target.value)}
              placeholder="Day title *"
              aria-label="New day title"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
            />
            <input
              type="text"
              value={newDayPhaseTitle}
              onChange={(e) => setNewDayPhaseTitle(e.target.value)}
              placeholder="Phase title (optional)"
              aria-label="New day phase title"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
            />
            <input
              type="number"
              min={0}
              value={newDayPhaseOrder}
              onChange={(e) => setNewDayPhaseOrder(e.target.value)}
              placeholder="Phase order"
              aria-label="New day phase order"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </div>
          <input
            type="text"
            value={newDayDesc}
            onChange={(e) => setNewDayDesc(e.target.value)}
            placeholder="Day description (optional)"
            aria-label="New day description"
            className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowAddDay(false)}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1 text-xs text-[var(--text-secondary)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={createDayMutation.isPending}
              className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-white disabled:opacity-50"
            >
              Create Day
            </button>
          </div>
        </form>
      )}

      {days.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center text-xs text-[var(--text-secondary)]">
          No curriculum days yet. Add your first day to start organizing tasks and resources.
        </div>
      ) : (
        <div className="space-y-4">
          {days.map(({ day, tasks }) => {
            const isDayDeleted = Boolean(day.deletedAt);
            const activeDayIdx = activeDayIds.indexOf(day.id);
            const activeTaskIds = tasks.filter((t) => !t.task.deletedAt).map((t) => t.task.id);

            return (
              <section
                key={day.id}
                className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                {editingDay?.id === day.id ? (
                  <form onSubmit={handleSaveDay} className="space-y-2.5">
                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                      <input
                        type="text"
                        value={editDayTitle}
                        onChange={(e) => setEditDayTitle(e.target.value)}
                        aria-label="Edit day title"
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                      />
                      <input
                        type="text"
                        value={editDayPhaseTitle}
                        onChange={(e) => setEditDayPhaseTitle(e.target.value)}
                        placeholder="Phase title"
                        aria-label="Edit day phase title"
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                      />
                      <input
                        type="number"
                        min={0}
                        value={editDayPhaseOrder}
                        onChange={(e) => setEditDayPhaseOrder(e.target.value)}
                        aria-label="Edit day phase order"
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                      />
                    </div>
                    <input
                      type="text"
                      value={editDayDesc}
                      onChange={(e) => setEditDayDesc(e.target.value)}
                      placeholder="Description"
                      aria-label="Edit day description"
                      className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                    />
                    <div className="flex justify-end gap-2">
                      <button
                        type="button"
                        onClick={() => setEditingDay(null)}
                        className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-xs"
                      >
                        Cancel
                      </button>
                      <button
                        type="submit"
                        disabled={updateDayMutation.isPending}
                        className="rounded bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-white"
                      >
                        Save Day
                      </button>
                    </div>
                  </form>
                ) : (
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="rounded bg-[var(--bg-muted)] px-2 py-0.5 text-xs font-semibold text-[var(--text-primary)]">
                          Day {day.dayNumber}
                        </span>
                        <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                          {day.title}
                        </h3>
                        {day.phaseTitle && (
                          <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                            {day.phaseTitle}
                          </span>
                        )}
                        {isDayDeleted && (
                          <span className="rounded-full bg-red-500/15 px-2 py-0.5 text-[11px] text-red-700 dark:text-red-300">
                            Deleted
                          </span>
                        )}
                      </div>
                      {day.description && (
                        <p className="mt-1 text-xs text-[var(--text-secondary)]">
                          {day.description}
                        </p>
                      )}
                    </div>

                    <div className="flex items-center gap-1">
                      {!isDayDeleted ? (
                        <>
                          <button
                            type="button"
                            disabled={isBusy || activeDayIdx <= 0}
                            onClick={() => {
                              const next = swapIds(activeDayIds, activeDayIdx, -1);
                              if (next) {
                                void runAction(() =>
                                  reorderDaysMutation.mutateAsync({
                                    planId: plan.id,
                                    orderedDayIds: next,
                                  }),
                                );
                              }
                            }}
                            aria-label={`Move day ${day.title} up`}
                            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                          >
                            <ArrowUp className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            disabled={isBusy || activeDayIdx < 0 || activeDayIdx >= activeDayIds.length - 1}
                            onClick={() => {
                              const next = swapIds(activeDayIds, activeDayIdx, 1);
                              if (next) {
                                void runAction(() =>
                                  reorderDaysMutation.mutateAsync({
                                    planId: plan.id,
                                    orderedDayIds: next,
                                  }),
                                );
                              }
                            }}
                            aria-label={`Move day ${day.title} down`}
                            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                          >
                            <ArrowDown className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setEditingDay(day);
                              setEditDayTitle(day.title);
                              setEditDayPhaseTitle(day.phaseTitle ?? "");
                              setEditDayPhaseOrder(String(day.phaseOrder));
                              setEditDayDesc(day.description ?? "");
                            }}
                            aria-label={`Edit day ${day.title}`}
                            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                          >
                            <Pencil className="h-3.5 w-3.5" />
                          </button>
                          {confirmDeleteDayId === day.id ? (
                            <div className="flex items-center gap-1 rounded border border-red-400/50 bg-red-500/10 px-2 py-0.5 text-xs">
                              <span className="text-red-700 dark:text-red-300">
                                Delete &ldquo;{day.title}&rdquo;?
                              </span>
                              <button
                                type="button"
                                disabled={deleteDayMutation.isPending}
                                onClick={() =>
                                  runAction(async () => {
                                    await deleteDayMutation.mutateAsync({
                                      id: day.id,
                                      expectedVersion: day.version,
                                    });
                                    setConfirmDeleteDayId(null);
                                  })
                                }
                                aria-label={`Confirm delete day ${day.title}`}
                                className="rounded bg-red-600 px-1.5 py-0.5 text-[11px] font-medium text-white disabled:opacity-50"
                              >
                                Confirm
                              </button>
                              <button
                                type="button"
                                disabled={deleteDayMutation.isPending}
                                onClick={() => setConfirmDeleteDayId(null)}
                                aria-label={`Cancel delete day ${day.title}`}
                                className="text-[11px] text-[var(--text-secondary)]"
                              >
                                Cancel
                              </button>
                            </div>
                          ) : (
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteDayId(day.id)}
                              aria-label={`Delete day ${day.title}`}
                              className="rounded p-1 text-red-600 hover:bg-red-500/10"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => setAddingTaskDayId(addingTaskDayId === day.id ? null : day.id)}
                            className="ml-1 inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                          >
                            <Plus className="h-3 w-3" />
                            Task
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          onClick={() =>
                            runAction(() =>
                              restoreDayMutation.mutateAsync({
                                id: day.id,
                                expectedVersion: day.version,
                              }),
                            )
                          }
                          aria-label={`Restore day ${day.title}`}
                          className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                        >
                          <RotateCcw className="h-3 w-3" />
                          Restore
                        </button>
                      )}
                    </div>
                  </div>
                )}

                {addingTaskDayId === day.id && !isDayDeleted && (
                  <form
                    onSubmit={(e) => handleAddTask(e, day.id)}
                    className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
                  >
                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                      <input
                        type="text"
                        value={newTaskTitle}
                        onChange={(e) => setNewTaskTitle(e.target.value)}
                        placeholder="Task title *"
                        aria-label="New plan task title"
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                      />
                      <select
                        value={newTaskPriority}
                        onChange={(e) => setNewTaskPriority(e.target.value as Priority)}
                        aria-label="New plan task priority"
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                      >
                        {PRIORITIES.map((p) => (
                          <option key={p.value} value={p.value}>
                            {p.label}
                          </option>
                        ))}
                      </select>
                      <input
                        type="number"
                        min={1}
                        value={newTaskMinutes}
                        onChange={(e) => setNewTaskMinutes(e.target.value)}
                        placeholder="Minutes (optional)"
                        aria-label="New plan task minutes"
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                      />
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      <input
                        type="text"
                        value={newTaskStart}
                        onChange={(e) => setNewTaskStart(e.target.value)}
                        placeholder="Start HH:MM (optional)"
                        aria-label="New plan task start"
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                      />
                      <input
                        type="text"
                        value={newTaskEnd}
                        onChange={(e) => setNewTaskEnd(e.target.value)}
                        placeholder="End HH:MM (optional)"
                        aria-label="New plan task end"
                        className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                      />
                    </div>
                    <input
                      type="text"
                      value={newTaskDesc}
                      onChange={(e) => setNewTaskDesc(e.target.value)}
                      placeholder="Description (optional)"
                      aria-label="New plan task description"
                      className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                    />
                    <input
                      type="text"
                      value={newTaskNotes}
                      onChange={(e) => setNewTaskNotes(e.target.value)}
                      placeholder="Notes (optional)"
                      aria-label="New plan task notes"
                      className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                    />
                    <div className="flex justify-end gap-2">
                      <button
                        type="button"
                        onClick={() => setAddingTaskDayId(null)}
                        className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-xs"
                      >
                        Cancel
                      </button>
                      <button
                        type="submit"
                        disabled={createTaskMutation.isPending}
                        className="rounded bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-white"
                      >
                        Add Task
                      </button>
                    </div>
                  </form>
                )}

                {tasks.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">No tasks in this day yet.</p>
                ) : (
                  <ul className="space-y-2">
                    {tasks.map(({ task, resources }) => {
                      const isTaskDeleted = Boolean(task.deletedAt);
                      const activeTaskIdx = activeTaskIds.indexOf(task.id);
                      const activeResIds = resources
                        .filter((r) => !r.deletedAt)
                        .map((r) => r.id);

                      return (
                        <li
                          key={task.id}
                          className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
                        >
                          {editingTask?.id === task.id ? (
                            <form onSubmit={handleSaveTask} className="space-y-2">
                              <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                                <input
                                  type="text"
                                  value={editTaskTitle}
                                  onChange={(e) => setEditTaskTitle(e.target.value)}
                                  aria-label="Edit plan task title"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                                />
                                <select
                                  value={editTaskPriority}
                                  onChange={(e) => setEditTaskPriority(e.target.value as Priority)}
                                  aria-label="Edit plan task priority"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                                >
                                  {PRIORITIES.map((p) => (
                                    <option key={p.value} value={p.value}>
                                      {p.label}
                                    </option>
                                  ))}
                                </select>
                                <input
                                  type="number"
                                  min={1}
                                  value={editTaskMinutes}
                                  onChange={(e) => setEditTaskMinutes(e.target.value)}
                                  aria-label="Edit plan task minutes"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                                />
                              </div>
                              <div className="flex justify-end gap-2">
                                <button
                                  type="button"
                                  onClick={() => setEditingTask(null)}
                                  className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                                >
                                  Cancel
                                </button>
                                <button
                                  type="submit"
                                  disabled={updateTaskMutation.isPending}
                                  className="rounded bg-[var(--accent)] px-2 py-0.5 text-xs font-medium text-white"
                                >
                                  Save Task
                                </button>
                              </div>
                            </form>
                          ) : (
                            <div className="flex flex-wrap items-start justify-between gap-2">
                              <div>
                                <div className="flex flex-wrap items-center gap-2">
                                  <span className="font-medium text-[var(--text-primary)]">
                                    {task.title}
                                  </span>
                                  <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                                    {task.priority}
                                  </span>
                                  {task.estimatedMinutes && (
                                    <span className="text-[11px] text-[var(--text-secondary)]">
                                      {task.estimatedMinutes}m
                                    </span>
                                  )}
                                  {isTaskDeleted && (
                                    <span className="rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] text-red-700 dark:text-red-300">
                                      Deleted
                                    </span>
                                  )}
                                </div>
                                {task.description && (
                                  <p className="mt-0.5 text-[var(--text-secondary)]">
                                    {task.description}
                                  </p>
                                )}
                              </div>

                              <div className="flex items-center gap-1">
                                {!isTaskDeleted ? (
                                  <>
                                    <button
                                      type="button"
                                      disabled={isBusy || activeTaskIdx <= 0}
                                      onClick={() => {
                                        const next = swapIds(activeTaskIds, activeTaskIdx, -1);
                                        if (next) {
                                          void runAction(() =>
                                            reorderTasksMutation.mutateAsync({
                                              planDayId: day.id,
                                              orderedTaskIds: next,
                                            }),
                                          );
                                        }
                                      }}
                                      aria-label={`Move task ${task.title} up`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                                    >
                                      <ArrowUp className="h-3 w-3" />
                                    </button>
                                    <button
                                      type="button"
                                      disabled={
                                        isBusy ||
                                        activeTaskIdx < 0 ||
                                        activeTaskIdx >= activeTaskIds.length - 1
                                      }
                                      onClick={() => {
                                        const next = swapIds(activeTaskIds, activeTaskIdx, 1);
                                        if (next) {
                                          void runAction(() =>
                                            reorderTasksMutation.mutateAsync({
                                              planDayId: day.id,
                                              orderedTaskIds: next,
                                            }),
                                          );
                                        }
                                      }}
                                      aria-label={`Move task ${task.title} down`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                                    >
                                      <ArrowDown className="h-3 w-3" />
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() => {
                                        setEditingTask(task);
                                        setEditTaskTitle(task.title);
                                        setEditTaskDesc(task.description ?? "");
                                        setEditTaskPriority(task.priority);
                                        setEditTaskMinutes(
                                          task.estimatedMinutes !== null
                                            ? String(task.estimatedMinutes)
                                            : "",
                                        );
                                        setEditTaskStart(task.plannedStart ?? "");
                                        setEditTaskEnd(task.plannedEnd ?? "");
                                        setEditTaskNotes(task.notes ?? "");
                                      }}
                                      aria-label={`Edit task ${task.title}`}
                                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                    >
                                      <Pencil className="h-3 w-3" />
                                    </button>
                                    {confirmDeleteTaskId === task.id ? (
                                      <div className="flex items-center gap-1 rounded border border-red-400/50 bg-red-500/10 px-1.5 py-0.5">
                                        <button
                                          type="button"
                                          disabled={deleteTaskMutation.isPending}
                                          onClick={() =>
                                            runAction(async () => {
                                              await deleteTaskMutation.mutateAsync({
                                                id: task.id,
                                                expectedVersion: task.version,
                                              });
                                              setConfirmDeleteTaskId(null);
                                            })
                                          }
                                          aria-label={`Confirm delete task ${task.title}`}
                                          className="rounded bg-red-600 px-1.5 py-0.5 text-[10px] font-medium text-white disabled:opacity-50"
                                        >
                                          Confirm
                                        </button>
                                        <button
                                          type="button"
                                          disabled={deleteTaskMutation.isPending}
                                          onClick={() => setConfirmDeleteTaskId(null)}
                                          aria-label={`Cancel delete task ${task.title}`}
                                          className="text-[10px] text-[var(--text-secondary)]"
                                        >
                                          Cancel
                                        </button>
                                      </div>
                                    ) : (
                                      <button
                                        type="button"
                                        onClick={() => setConfirmDeleteTaskId(task.id)}
                                        aria-label={`Delete task ${task.title}`}
                                        className="rounded p-1 text-red-600 hover:bg-red-500/10"
                                      >
                                        <Trash2 className="h-3 w-3" />
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      onClick={() =>
                                        setAddingResourceTaskId(
                                          addingResourceTaskId === task.id ? null : task.id,
                                        )
                                      }
                                      className="ml-1 inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--bg-muted)]"
                                    >
                                      <Plus className="h-3 w-3" />
                                      Resource
                                    </button>
                                  </>
                                ) : (
                                  <button
                                    type="button"
                                    onClick={() =>
                                      runAction(() =>
                                        restoreTaskMutation.mutateAsync({
                                          id: task.id,
                                          expectedVersion: task.version,
                                        }),
                                      )
                                    }
                                    aria-label={`Restore task ${task.title}`}
                                    className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px]"
                                  >
                                    <RotateCcw className="h-3 w-3" />
                                    Restore
                                  </button>
                                )}
                              </div>
                            </div>
                          )}

                          {addingResourceTaskId === task.id && !isTaskDeleted && (
                            <form
                              onSubmit={(e) => handleAddResource(e, task.id)}
                              className="space-y-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5"
                            >
                              <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                                <input
                                  type="text"
                                  value={newResTitle}
                                  onChange={(e) => setNewResTitle(e.target.value)}
                                  placeholder="Resource title *"
                                  aria-label="New resource title"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                                />
                                <input
                                  type="text"
                                  value={newResUrl}
                                  onChange={(e) => setNewResUrl(e.target.value)}
                                  placeholder="https://…"
                                  aria-label="New resource URL"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                                />
                                <select
                                  value={newResType}
                                  onChange={(e) => setNewResType(e.target.value as PlanResourceType)}
                                  aria-label="New resource type"
                                  className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                                >
                                  {RESOURCE_TYPES.map((rt) => (
                                    <option key={rt.value} value={rt.value}>
                                      {rt.label}
                                    </option>
                                  ))}
                                </select>
                              </div>
                              <input
                                type="text"
                                value={newResNotes}
                                onChange={(e) => setNewResNotes(e.target.value)}
                                placeholder="Resource notes (optional)"
                                aria-label="New resource notes"
                                className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                              />
                              <div className="flex justify-end gap-2">
                                <button
                                  type="button"
                                  onClick={() => setAddingResourceTaskId(null)}
                                  className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                                >
                                  Cancel
                                </button>
                                <button
                                  type="submit"
                                  disabled={createResMutation.isPending}
                                  className="rounded bg-[var(--accent)] px-2 py-0.5 text-xs font-medium text-white"
                                >
                                  Add Resource
                                </button>
                              </div>
                            </form>
                          )}

                          {resources.length > 0 && (
                            <ul className="space-y-1 border-t border-[var(--border-subtle)] pt-2">
                              {resources.map((res) => {
                                const isResDeleted = Boolean(res.deletedAt);
                                const activeResIdx = activeResIds.indexOf(res.id);

                                return (
                                  <li
                                    key={res.id}
                                    className="flex flex-wrap items-center justify-between gap-2 rounded bg-[var(--bg-surface)] px-2.5 py-1.5"
                                  >
                                    {editingResource?.id === res.id ? (
                                      <form
                                        onSubmit={handleSaveResource}
                                        className="flex flex-1 flex-wrap items-center gap-2"
                                      >
                                        <input
                                          type="text"
                                          value={editResTitle}
                                          onChange={(e) => setEditResTitle(e.target.value)}
                                          aria-label="Edit resource title"
                                          className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                                        />
                                        <input
                                          type="text"
                                          value={editResUrl}
                                          onChange={(e) => setEditResUrl(e.target.value)}
                                          aria-label="Edit resource URL"
                                          className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                                        />
                                        <select
                                          value={editResType}
                                          onChange={(e) =>
                                            setEditResType(e.target.value as PlanResourceType)
                                          }
                                          aria-label="Edit resource type"
                                          className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-xs"
                                        >
                                          {RESOURCE_TYPES.map((rt) => (
                                            <option key={rt.value} value={rt.value}>
                                              {rt.label}
                                            </option>
                                          ))}
                                        </select>
                                        <button
                                          type="submit"
                                          disabled={updateResMutation.isPending}
                                          className="rounded bg-[var(--accent)] px-2 py-0.5 text-xs font-medium text-white"
                                        >
                                          Save
                                        </button>
                                        <button
                                          type="button"
                                          onClick={() => setEditingResource(null)}
                                          className="text-xs text-[var(--text-secondary)]"
                                        >
                                          Cancel
                                        </button>
                                      </form>
                                    ) : (
                                      <>
                                        <div className="flex min-w-0 items-center gap-2">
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
                                          {isResDeleted && (
                                            <span className="rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] text-red-700 dark:text-red-300">
                                              Deleted
                                            </span>
                                          )}
                                        </div>

                                        <div className="flex items-center gap-1">
                                          {!isResDeleted ? (
                                            <>
                                              <button
                                                type="button"
                                                disabled={isBusy || activeResIdx <= 0}
                                                onClick={() => {
                                                  const next = swapIds(
                                                    activeResIds,
                                                    activeResIdx,
                                                    -1,
                                                  );
                                                  if (next) {
                                                    void runAction(() =>
                                                      reorderResMutation.mutateAsync({
                                                        planTaskId: task.id,
                                                        orderedResourceIds: next,
                                                      }),
                                                    );
                                                  }
                                                }}
                                                aria-label={`Move resource ${res.title} up`}
                                                className="rounded p-0.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                                              >
                                                <ArrowUp className="h-3 w-3" />
                                              </button>
                                              <button
                                                type="button"
                                                disabled={
                                                  isBusy ||
                                                  activeResIdx < 0 ||
                                                  activeResIdx >= activeResIds.length - 1
                                                }
                                                onClick={() => {
                                                  const next = swapIds(
                                                    activeResIds,
                                                    activeResIdx,
                                                    1,
                                                  );
                                                  if (next) {
                                                    void runAction(() =>
                                                      reorderResMutation.mutateAsync({
                                                        planTaskId: task.id,
                                                        orderedResourceIds: next,
                                                      }),
                                                    );
                                                  }
                                                }}
                                                aria-label={`Move resource ${res.title} down`}
                                                className="rounded p-0.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-40"
                                              >
                                                <ArrowDown className="h-3 w-3" />
                                              </button>
                                              <button
                                                type="button"
                                                onClick={() => {
                                                  setEditingResource(res);
                                                  setEditResTitle(res.title);
                                                  setEditResUrl(res.url);
                                                  setEditResType(res.resourceType);
                                                  setEditResNotes(res.notes ?? "");
                                                }}
                                                aria-label={`Edit resource ${res.title}`}
                                                className="rounded p-0.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                                              >
                                                <Pencil className="h-3 w-3" />
                                              </button>
                                              {confirmDeleteResId === res.id ? (
                                                <div className="flex items-center gap-1">
                                                  <button
                                                    type="button"
                                                    disabled={deleteResMutation.isPending}
                                                    onClick={() =>
                                                      runAction(async () => {
                                                        await deleteResMutation.mutateAsync({
                                                          id: res.id,
                                                          expectedVersion: res.version,
                                                        });
                                                        setConfirmDeleteResId(null);
                                                      })
                                                    }
                                                    aria-label={`Confirm delete resource ${res.title}`}
                                                    className="rounded bg-red-600 px-1.5 py-0.5 text-[10px] font-medium text-white disabled:opacity-50"
                                                  >
                                                    Confirm
                                                  </button>
                                                  <button
                                                    type="button"
                                                    disabled={deleteResMutation.isPending}
                                                    onClick={() => setConfirmDeleteResId(null)}
                                                    aria-label={`Cancel delete resource ${res.title}`}
                                                    className="text-[10px] text-[var(--text-secondary)]"
                                                  >
                                                    Cancel
                                                  </button>
                                                </div>
                                              ) : (
                                                <button
                                                  type="button"
                                                  onClick={() => setConfirmDeleteResId(res.id)}
                                                  aria-label={`Delete resource ${res.title}`}
                                                  className="rounded p-0.5 text-red-600 hover:bg-red-500/10"
                                                >
                                                  <Trash2 className="h-3 w-3" />
                                                </button>
                                              )}
                                            </>
                                          ) : (
                                            <button
                                              type="button"
                                              onClick={() =>
                                                runAction(() =>
                                                  restoreResMutation.mutateAsync({
                                                    id: res.id,
                                                    expectedVersion: res.version,
                                                  }),
                                                )
                                              }
                                              aria-label={`Restore resource ${res.title}`}
                                              className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10px]"
                                            >
                                              <RotateCcw className="h-2.5 w-2.5" />
                                              Restore
                                            </button>
                                          )}
                                        </div>
                                      </>
                                    )}
                                  </li>
                                );
                              })}
                            </ul>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </section>
            );
          })}
        </div>
      )}

      <section
        aria-label="Plan activity history"
        className="space-y-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
      >
        <h2 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
          Activity History
        </h2>
        {isActivityLoading ? (
          <p className="text-xs text-[var(--text-secondary)]">Loading plan activity…</p>
        ) : activityError ? (
          <div role="alert" className="flex items-center gap-2 text-xs text-red-700 dark:text-red-300">
            <span>{getErrorMessage(activityError, "Failed to load plan activity.")}</span>
            <button
              type="button"
              onClick={() => void refetchActivity()}
              className="rounded border border-red-400/50 px-2 py-0.5 font-medium"
            >
              Retry
            </button>
          </div>
        ) : activity.length === 0 ? (
          <p className="text-xs text-[var(--text-secondary)]">No activity recorded yet.</p>
        ) : (
          <ul className="space-y-1.5">
            {activity.map((ev) => (
              <li
                key={ev.id}
                className="flex items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              >
                <span className="font-medium capitalize text-[var(--text-primary)]">
                  {ev.eventType.replace(/_/g, " ")}
                </span>
                <span className="text-[var(--text-secondary)]">
                  {ev.occurredAt.slice(0, 16).replace("T", " ")}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

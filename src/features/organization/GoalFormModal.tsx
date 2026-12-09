import { useEffect, useRef, useState, type FormEvent } from "react";
import { X } from "lucide-react";
import type { GoalProgressType, GoalStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useAreasQuery,
  useCreateGoalMutation,
  useUpdateGoalMutation,
} from "./organization-queries";

const GOAL_STATUSES: { value: GoalStatus; label: string }[] = [
  { value: "not_started", label: "Not Started" },
  { value: "active", label: "Active" },
  { value: "paused", label: "Paused" },
  { value: "completed", label: "Completed" },
  { value: "abandoned", label: "Abandoned" },
];

const PROGRESS_TYPES: { value: GoalProgressType; label: string }[] = [
  { value: "milestones", label: "Milestones" },
  { value: "project_based", label: "Linked Projects" },
  { value: "numeric", label: "Numeric Target" },
  { value: "manual", label: "Manual Percentage" },
];

export function GoalFormModal() {
  const modal = useUiStore((s) => s.goalModal);
  const closeModal = useUiStore((s) => s.closeGoalModal);

  const { data: activeAreas = [] } = useAreasQuery({ status: "active", includeDeleted: false });
  const { data: allAreas = [] } = useAreasQuery({ includeDeleted: true });

  const createMutation = useCreateGoalMutation();
  const updateMutation = useUpdateGoalMutation();
  const isBusy = createMutation.isPending || updateMutation.isPending;

  const containerRef = useRef<HTMLDivElement>(null);
  const titleInputRef = useRef<HTMLInputElement>(null);

  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [areaId, setAreaId] = useState<string>("");
  const [status, setStatus] = useState<GoalStatus>("not_started");
  const [progressType, setProgressType] = useState<GoalProgressType>("milestones");
  const [targetValue, setTargetValue] = useState("");
  const [currentValue, setCurrentValue] = useState("");
  const [unit, setUnit] = useState("");
  const [startDate, setStartDate] = useState("");
  const [targetDate, setTargetDate] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!modal) return;
    setErrorMsg(null);
    if (modal.mode === "create") {
      setTitle("");
      setDescription("");
      setAreaId(modal.defaultAreaId ?? "");
      setStatus("not_started");
      setProgressType("milestones");
      setTargetValue("");
      setCurrentValue("");
      setUnit("");
      setStartDate("");
      setTargetDate("");
    } else {
      setTitle(modal.goal.title);
      setDescription(modal.goal.description ?? "");
      setAreaId(modal.goal.areaId ?? "");
      setStatus(modal.goal.status);
      setProgressType(modal.goal.progressType);
      setTargetValue(modal.goal.targetValue !== null && modal.goal.targetValue !== undefined ? String(modal.goal.targetValue) : "");
      setCurrentValue(modal.goal.currentValue !== null && modal.goal.currentValue !== undefined ? String(modal.goal.currentValue) : "");
      setUnit(modal.goal.unit ?? "");
      setStartDate(modal.goal.startDate ?? "");
      setTargetDate(modal.goal.targetDate ?? "");
    }
  }, [modal]);

  useModalFocusTrap({
    isOpen: modal !== null,
    isBusy,
    onClose: closeModal,
    containerRef,
    initialFocusRef: titleInputRef,
  });

  if (!modal) return null;

  const existingArea =
    areaId && !activeAreas.some((a) => a.id === areaId)
      ? allAreas.find((a) => a.id === areaId)
      : undefined;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    const trimmedTitle = title.trim();
    if (!trimmedTitle) {
      setErrorMsg("Goal title is required.");
      return;
    }

    let parsedTarget: number | null = null;
    let parsedCurrent: number | null = null;

    if (progressType === "numeric") {
      const t = Number.parseFloat(targetValue);
      if (Number.isNaN(t) || t <= 0) {
        setErrorMsg("Numeric goals require a positive target value.");
        return;
      }
      parsedTarget = t;
      parsedCurrent = currentValue.trim() ? Number.parseFloat(currentValue) : 0;
      if (Number.isNaN(parsedCurrent) || parsedCurrent < 0) {
        setErrorMsg("Current value must be zero or greater.");
        return;
      }
    } else if (progressType === "manual") {
      parsedCurrent = currentValue.trim() ? Number.parseFloat(currentValue) : 0;
      if (Number.isNaN(parsedCurrent) || parsedCurrent < 0 || parsedCurrent > 100) {
        setErrorMsg("Manual progress percentage must be between 0 and 100.");
        return;
      }
    }

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          title: trimmedTitle,
          description: description.trim() || null,
          areaId: areaId || null,
          status,
          progressType,
          targetValue: parsedTarget,
          currentValue: parsedCurrent,
          unit: progressType === "numeric" ? unit.trim() || null : null,
          startDate: startDate || null,
          targetDate: targetDate || null,
        });
      } else {
        await updateMutation.mutateAsync({
          id: modal.goal.id,
          expectedVersion: modal.goal.version,
          title: trimmedTitle,
          description: description.trim() || null,
          areaId: areaId || null,
          status,
          progressType,
          targetValue: parsedTarget,
          currentValue: parsedCurrent,
          unit: progressType === "numeric" ? unit.trim() || null : null,
          startDate: startDate || null,
          targetDate: targetDate || null,
        });
      }
      closeModal();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to save goal."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          closeModal();
        }
      }}
    >
      <div
        ref={containerRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="goal-modal-title"
        tabIndex={-1}
        className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl outline-none"
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 id="goal-modal-title" className="text-base font-semibold text-[var(--text-primary)]">
            {modal.mode === "create" ? "New Goal" : "Edit Goal"}
          </h2>
          <button
            type="button"
            onClick={closeModal}
            disabled={isBusy}
            aria-label="Close goal modal"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3.5">
          {errorMsg && (
            <div
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {errorMsg}
            </div>
          )}

          <div>
            <label
              htmlFor="goal-title-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Title *
            </label>
            <input
              ref={titleInputRef}
              id="goal-title-input"
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g., Run a half marathon"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div>
            <label
              htmlFor="goal-description-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Description
            </label>
            <textarea
              id="goal-description-input"
              rows={2}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label
                htmlFor="goal-area-select"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Area
              </label>
              <select
                id="goal-area-select"
                value={areaId}
                onChange={(e) => setAreaId(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              >
                <option value="">No area</option>
                {existingArea && (
                  <option value={existingArea.id}>
                    {existingArea.name} ({existingArea.deletedAt ? "deleted" : "archived"})
                  </option>
                )}
                {activeAreas.map((area) => (
                  <option key={area.id} value={area.id}>
                    {area.name}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="goal-status-select"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Status
              </label>
              <select
                id="goal-status-select"
                value={status}
                onChange={(e) => setStatus(e.target.value as GoalStatus)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              >
                {GOAL_STATUSES.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div>
            <label
              htmlFor="goal-progress-type-select"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Progress Mode
            </label>
            <select
              id="goal-progress-type-select"
              value={progressType}
              onChange={(e) => setProgressType(e.target.value as GoalProgressType)}
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            >
              {PROGRESS_TYPES.map((p) => (
                <option key={p.value} value={p.value}>
                  {p.label}
                </option>
              ))}
            </select>
          </div>

          {progressType === "numeric" && (
            <div className="grid grid-cols-3 gap-3">
              <div>
                <label
                  htmlFor="goal-current-value-input"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Current
                </label>
                <input
                  id="goal-current-value-input"
                  type="number"
                  step="any"
                  value={currentValue}
                  onChange={(e) => setCurrentValue(e.target.value)}
                  placeholder="0"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              <div>
                <label
                  htmlFor="goal-target-value-input"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Target *
                </label>
                <input
                  id="goal-target-value-input"
                  type="number"
                  step="any"
                  value={targetValue}
                  onChange={(e) => setTargetValue(e.target.value)}
                  placeholder="100"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              <div>
                <label
                  htmlFor="goal-unit-input"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Unit
                </label>
                <input
                  id="goal-unit-input"
                  type="text"
                  value={unit}
                  onChange={(e) => setUnit(e.target.value)}
                  placeholder="km, books"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
            </div>
          )}

          {progressType === "manual" && (
            <div>
              <label
                htmlFor="goal-manual-pct-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Progress Percentage (0–100)
              </label>
              <input
                id="goal-manual-pct-input"
                type="number"
                min={0}
                max={100}
                step="1"
                value={currentValue}
                onChange={(e) => setCurrentValue(e.target.value)}
                placeholder="0"
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label
                htmlFor="goal-start-date-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Start Date
              </label>
              <input
                id="goal-start-date-input"
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
            <div>
              <label
                htmlFor="goal-target-date-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Target Date
              </label>
              <input
                id="goal-target-date-input"
                type="date"
                value={targetDate}
                onChange={(e) => setTargetDate(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={closeModal}
              disabled={isBusy}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-sm text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isBusy}
              className="rounded-lg bg-[var(--accent)] px-4 py-1.5 text-sm font-medium text-white hover:opacity-90 disabled:opacity-50"
            >
              {isBusy ? "Saving…" : modal.mode === "create" ? "Create Goal" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

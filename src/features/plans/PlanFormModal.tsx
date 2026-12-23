import { useEffect, useRef, useState, type FormEvent } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import type { PlanStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { useCreatePlanMutation, useUpdatePlanMutation } from "./plan-queries";

const PLAN_STATUSES: { value: PlanStatus; label: string }[] = [
  { value: "draft", label: "Draft" },
  { value: "ready", label: "Ready" },
  { value: "archived", label: "Archived" },
];

export function PlanFormModal() {
  const modal = useUiStore((s) => s.planModal);
  const closeModal = useUiStore((s) => s.closePlanModal);

  const createMutation = useCreatePlanMutation();
  const updateMutation = useUpdatePlanMutation();
  const isBusy = createMutation.isPending || updateMutation.isPending;

  const containerRef = useRef<HTMLDivElement>(null);
  const titleInputRef = useRef<HTMLInputElement>(null);

  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [status, setStatus] = useState<PlanStatus>("draft");
  const [areaId, setAreaId] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [goalId, setGoalId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!modal) return;
    setErrorMsg(null);
    if (modal.mode === "create") {
      setTitle("");
      setDescription("");
      setStatus("draft");
      setAreaId(null);
      setProjectId(null);
      setGoalId(null);
    } else {
      setTitle(modal.plan.title);
      setDescription(modal.plan.description ?? "");
      setStatus(modal.plan.status);
      setAreaId(modal.plan.areaId ?? null);
      setProjectId(modal.plan.projectId ?? null);
      setGoalId(modal.plan.goalId ?? null);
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

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    const trimmedTitle = title.trim();
    if (!trimmedTitle) {
      setErrorMsg("Plan title is required.");
      return;
    }

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          title: trimmedTitle,
          description: description.trim() || null,
          status,
          areaId,
          projectId,
          goalId,
        });
      } else {
        await updateMutation.mutateAsync({
          id: modal.plan.id,
          expectedVersion: modal.plan.version,
          title: trimmedTitle,
          description: description.trim() || null,
          status,
          areaId,
          projectId,
          goalId,
        });
      }
      closeModal();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to save learning plan."));
    }
  };

  return createPortal(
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
        aria-labelledby="plan-modal-title"
        tabIndex={-1}
        className="max-h-full w-full max-w-lg overflow-y-auto overscroll-contain rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl outline-none"
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 id="plan-modal-title" className="text-base font-semibold text-[var(--text-primary)]">
            {modal.mode === "create" ? "New Learning Plan" : "Edit Learning Plan"}
          </h2>
          <button
            type="button"
            onClick={closeModal}
            disabled={isBusy}
            aria-label="Close plan modal"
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
              htmlFor="plan-title-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Title *
            </label>
            <input
              ref={titleInputRef}
              id="plan-title-input"
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g., Rust Systems Mastery"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div>
            <label
              htmlFor="plan-description-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Description
            </label>
            <textarea
              id="plan-description-input"
              rows={2}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional overview of the curriculum"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div>
            <label
              htmlFor="plan-status-select"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Status
            </label>
            <select
              id="plan-status-select"
              value={status}
              onChange={(e) => setStatus(e.target.value as PlanStatus)}
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            >
              {PLAN_STATUSES.map((s) => (
                <option key={s.value} value={s.value}>
                  {s.label}
                </option>
              ))}
            </select>
          </div>

          <RelationshipPickers
            compact
            idPrefix="plan-form"
            areaId={areaId}
            projectId={projectId}
            goalId={goalId}
            onAreaChange={setAreaId}
            onProjectChange={setProjectId}
            onGoalChange={setGoalId}
          />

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
              {isBusy ? "Saving…" : modal.mode === "create" ? "Create Plan" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>,
    document.body,
  );
}

import { useEffect, useRef, useState, type FormEvent } from "react";
import { X } from "lucide-react";
import type { Priority, ProjectStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useAreasQuery,
  useCreateProjectMutation,
  useUpdateProjectMutation,
} from "./organization-queries";

const PROJECT_STATUSES: { value: ProjectStatus; label: string }[] = [
  { value: "planned", label: "Planned" },
  { value: "active", label: "Active" },
  { value: "on_hold", label: "On Hold" },
  { value: "completed", label: "Completed" },
  { value: "archived", label: "Archived" },
];

const PRIORITIES: { value: Priority; label: string }[] = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "urgent", label: "Urgent" },
];

export function ProjectFormModal() {
  const modal = useUiStore((s) => s.projectModal);
  const closeModal = useUiStore((s) => s.closeProjectModal);

  const { data: activeAreas = [] } = useAreasQuery({ status: "active", includeDeleted: false });
  const { data: allAreas = [] } = useAreasQuery({ includeDeleted: true });

  const createMutation = useCreateProjectMutation();
  const updateMutation = useUpdateProjectMutation();
  const isBusy = createMutation.isPending || updateMutation.isPending;

  const containerRef = useRef<HTMLDivElement>(null);
  const nameInputRef = useRef<HTMLInputElement>(null);

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [areaId, setAreaId] = useState("");
  const [status, setStatus] = useState<ProjectStatus>("planned");
  const [priority, setPriority] = useState<Priority>("medium");
  const [startDate, setStartDate] = useState("");
  const [targetDate, setTargetDate] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!modal) return;
    setErrorMsg(null);
    if (modal.mode === "create") {
      setName("");
      setDescription("");
      setAreaId(modal.defaultAreaId ?? "");
      setStatus("planned");
      setPriority("medium");
      setStartDate("");
      setTargetDate("");
    } else {
      setName(modal.project.name);
      setDescription(modal.project.description ?? "");
      setAreaId(modal.project.areaId ?? "");
      setStatus(modal.project.status);
      setPriority(modal.project.priority);
      setStartDate(modal.project.startDate ?? "");
      setTargetDate(modal.project.targetDate ?? "");
    }
  }, [modal]);

  useModalFocusTrap({
    isOpen: modal !== null,
    isBusy,
    onClose: closeModal,
    containerRef,
    initialFocusRef: nameInputRef,
  });

  if (!modal) return null;

  const existingArea =
    areaId && !activeAreas.some((a) => a.id === areaId)
      ? allAreas.find((a) => a.id === areaId)
      : undefined;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    const trimmedName = name.trim();
    if (!trimmedName) {
      setErrorMsg("Project name is required.");
      return;
    }

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          name: trimmedName,
          description: description.trim() || null,
          areaId: areaId || null,
          status,
          priority,
          startDate: startDate || null,
          targetDate: targetDate || null,
        });
      } else {
        await updateMutation.mutateAsync({
          id: modal.project.id,
          expectedVersion: modal.project.version,
          name: trimmedName,
          description: description.trim() || null,
          areaId: areaId || null,
          status,
          priority,
          startDate: startDate || null,
          targetDate: targetDate || null,
        });
      }
      closeModal();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to save project."));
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
        aria-labelledby="project-modal-title"
        tabIndex={-1}
        className="w-full max-w-lg rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl outline-none"
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 id="project-modal-title" className="text-base font-semibold text-[var(--text-primary)]">
            {modal.mode === "create" ? "New Project" : "Edit Project"}
          </h2>
          <button
            type="button"
            onClick={closeModal}
            disabled={isBusy}
            aria-label="Close project modal"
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
              htmlFor="project-name-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Name *
            </label>
            <input
              ref={nameInputRef}
              id="project-name-input"
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g., Launch personal website"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div>
            <label
              htmlFor="project-description-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Description
            </label>
            <textarea
              id="project-description-input"
              rows={2}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div>
              <label
                htmlFor="project-area-select"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Area
              </label>
              <select
                id="project-area-select"
                value={areaId}
                onChange={(e) => setAreaId(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-2 text-sm text-[var(--text-primary)]"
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
                htmlFor="project-status-select"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Status
              </label>
              <select
                id="project-status-select"
                value={status}
                onChange={(e) => setStatus(e.target.value as ProjectStatus)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-2 text-sm text-[var(--text-primary)]"
              >
                {PROJECT_STATUSES.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="project-priority-select"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Priority
              </label>
              <select
                id="project-priority-select"
                value={priority}
                onChange={(e) => setPriority(e.target.value as Priority)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-2 text-sm text-[var(--text-primary)]"
              >
                {PRIORITIES.map((p) => (
                  <option key={p.value} value={p.value}>
                    {p.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label
                htmlFor="project-start-date-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Start Date
              </label>
              <input
                id="project-start-date-input"
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
            <div>
              <label
                htmlFor="project-target-date-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Target Date
              </label>
              <input
                id="project-target-date-input"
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
              {isBusy ? "Saving…" : modal.mode === "create" ? "Create Project" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

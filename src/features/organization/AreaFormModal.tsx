import { useEffect, useRef, useState, type FormEvent } from "react";
import { X } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { useCreateAreaMutation, useUpdateAreaMutation } from "./organization-queries";

const AREA_COLOR_PRESETS = [
  "#0ea5e9",
  "#10b981",
  "#f59e0b",
  "#ef4444",
  "#8b5cf6",
  "#ec4899",
  "#64748b",
];

export function AreaFormModal() {
  const modal = useUiStore((s) => s.areaModal);
  const closeModal = useUiStore((s) => s.closeAreaModal);

  const createMutation = useCreateAreaMutation();
  const updateMutation = useUpdateAreaMutation();
  const isBusy = createMutation.isPending || updateMutation.isPending;

  const containerRef = useRef<HTMLDivElement>(null);
  const nameInputRef = useRef<HTMLInputElement>(null);

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [color, setColor] = useState("");
  const [icon, setIcon] = useState("");
  const [sortOrder, setSortOrder] = useState("0");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!modal) return;
    setErrorMsg(null);
    if (modal.mode === "create") {
      setName("");
      setDescription("");
      setColor("");
      setIcon("");
      setSortOrder("0");
    } else {
      setName(modal.area.name);
      setDescription(modal.area.description ?? "");
      setColor(modal.area.color ?? "");
      setIcon(modal.area.icon ?? "");
      setSortOrder(String(modal.area.sortOrder));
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

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    const trimmedName = name.trim();
    if (!trimmedName) {
      setErrorMsg("Area name is required.");
      return;
    }

    const parsedOrder = Number.parseInt(sortOrder, 10);
    if (Number.isNaN(parsedOrder)) {
      setErrorMsg("Sort order must be a valid integer.");
      return;
    }

    const trimmedDesc = description.trim();
    const trimmedColor = color.trim();
    const trimmedIcon = icon.trim();

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          name: trimmedName,
          description: trimmedDesc || null,
          color: trimmedColor || null,
          icon: trimmedIcon || null,
          sortOrder: parsedOrder,
        });
      } else {
        await updateMutation.mutateAsync({
          id: modal.area.id,
          expectedVersion: modal.area.version,
          name: trimmedName,
          description: trimmedDesc || null,
          color: trimmedColor || null,
          icon: trimmedIcon || null,
          sortOrder: parsedOrder,
        });
      }
      closeModal();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to save area."));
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
        aria-labelledby="area-modal-title"
        tabIndex={-1}
        className="w-full max-w-md rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl outline-none"
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 id="area-modal-title" className="text-base font-semibold text-[var(--text-primary)]">
            {modal.mode === "create" ? "New Area" : "Edit Area"}
          </h2>
          <button
            type="button"
            onClick={closeModal}
            disabled={isBusy}
            aria-label="Close area modal"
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
              htmlFor="area-name-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Name *
            </label>
            <input
              ref={nameInputRef}
              id="area-name-input"
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g., Health, Career, Learning"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div>
            <label
              htmlFor="area-description-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Description
            </label>
            <textarea
              id="area-description-input"
              rows={2}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional description"
              className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label
                htmlFor="area-icon-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Icon / Tag
              </label>
              <input
                id="area-icon-input"
                type="text"
                value={icon}
                onChange={(e) => setIcon(e.target.value)}
                placeholder="e.g., heart, briefcase"
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
            <div>
              <label
                htmlFor="area-sort-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Sort Order
              </label>
              <input
                id="area-sort-input"
                type="number"
                value={sortOrder}
                onChange={(e) => setSortOrder(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm text-[var(--text-primary)]"
              />
            </div>
          </div>

          <div>
            <label
              htmlFor="area-color-input"
              className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
            >
              Color
            </label>
            <div className="flex flex-wrap items-center gap-2">
              {AREA_COLOR_PRESETS.map((preset) => (
                <button
                  key={preset}
                  type="button"
                  onClick={() => setColor(preset)}
                  aria-label={`Select color ${preset}`}
                  className={`h-6 w-6 rounded-full border-2 ${
                    color === preset ? "border-[var(--text-primary)] scale-110" : "border-transparent"
                  }`}
                  style={{ backgroundColor: preset }}
                />
              ))}
              <input
                id="area-color-input"
                type="text"
                value={color}
                onChange={(e) => setColor(e.target.value)}
                placeholder="#0ea5e9"
                className="w-24 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
              />
              {color && (
                <button
                  type="button"
                  onClick={() => setColor("")}
                  className="text-xs text-[var(--text-secondary)] hover:underline"
                >
                  Clear
                </button>
              )}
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
              {isBusy ? "Saving…" : modal.mode === "create" ? "Create Area" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

import { useState, type ChangeEvent } from "react";
import { AlertTriangle, CheckCircle2, FileUp, Upload, X } from "lucide-react";
import type { PlanImportFormat, PlanImportPreview } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useImportPlanMutation, usePreviewPlanImportMutation } from "./plan-queries";

export function PlanImportModal({
  isOpen,
  onClose,
  onImported,
}: {
  isOpen: boolean;
  onClose: () => void;
  onImported?: (planTitle: string) => void;
}) {
  const [format, setFormat] = useState<PlanImportFormat>("json");
  const [fileName, setFileName] = useState<string | null>(null);
  const [content, setContent] = useState<string>("");
  const [overrideTitle, setOverrideTitle] = useState<string>("");
  const [allowDuplicateCopy, setAllowDuplicateCopy] = useState(false);
  const [preview, setPreview] = useState<PlanImportPreview | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const previewMutation = usePreviewPlanImportMutation();
  const importMutation = useImportPlanMutation();

  if (!isOpen) return null;

  const runPreview = async (
    nextFormat: PlanImportFormat,
    nextContent: string,
    nextTitle: string,
  ) => {
    setErrorMsg(null);
    if (!nextContent.trim()) {
      setPreview(null);
      return;
    }
    try {
      const res = await previewMutation.mutateAsync({
        format: nextFormat,
        content: nextContent,
        overrideTitle: nextTitle.trim() ? nextTitle : null,
      });
      setPreview(res);
      if (!nextTitle.trim() && res.suggestedTitle) {
        setOverrideTitle(res.suggestedTitle);
      }
    } catch (err) {
      setPreview(null);
      setErrorMsg(getErrorMessage(err, "Failed to validate plan file."));
    }
  };

  const handleFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const detectedFormat: PlanImportFormat = file.name.toLowerCase().endsWith(".csv")
      ? "csv"
      : "json";
    setFormat(detectedFormat);
    setFileName(file.name);
    setOverrideTitle("");
    setAllowDuplicateCopy(false);
    const text = await file.text();
    setContent(text);
    await runPreview(detectedFormat, text, "");
  };

  const handleConfirmImport = async () => {
    if (!content.trim() || !preview?.isValid) return;
    setErrorMsg(null);
    try {
      const imported = await importMutation.mutateAsync({
        format,
        content,
        overrideTitle: overrideTitle.trim() ? overrideTitle.trim() : null,
        allowDuplicateCopy,
      });
      onImported?.(imported.plan.title);
      onClose();
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to import plan."));
    }
  };

  const hasUnresolvedDuplicate =
    Boolean(preview?.duplicatePlanId) && !allowDuplicateCopy && !overrideTitle.trim();

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="plan-import-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
    >
      <div className="max-h-[90vh] w-full max-w-2xl space-y-4 overflow-y-auto rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl">
        <div className="flex items-center justify-between">
          <div>
            <h2 id="plan-import-title" className="text-base font-semibold">
              Import Learning Plan
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              Import a structured plan from JSON or CSV. Imported plans always start as{" "}
              <strong>draft</strong>.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close import modal"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] p-0.5 text-xs">
            <button
              type="button"
              onClick={() => {
                setFormat("json");
                void runPreview("json", content, overrideTitle);
              }}
              className={`rounded-md px-2.5 py-1 font-medium ${
                format === "json"
                  ? "bg-[var(--accent)] text-white"
                  : "text-[var(--text-secondary)]"
              }`}
            >
              JSON
            </button>
            <button
              type="button"
              onClick={() => {
                setFormat("csv");
                void runPreview("csv", content, overrideTitle);
              }}
              className={`rounded-md px-2.5 py-1 font-medium ${
                format === "csv"
                  ? "bg-[var(--accent)] text-white"
                  : "text-[var(--text-secondary)]"
              }`}
            >
              CSV
            </button>
          </div>

          <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-canvas)]">
            <FileUp className="h-3.5 w-3.5" />
            <span>{fileName ? `Selected: ${fileName}` : "Choose .json or .csv file"}</span>
            <input
              type="file"
              accept=".json,.csv,application/json,text/csv"
              onChange={(e) => void handleFileChange(e)}
              className="sr-only"
              aria-label="Select plan file"
            />
          </label>
        </div>

        {previewMutation.isPending && (
          <div className="text-xs text-[var(--text-secondary)]">Validating plan structure…</div>
        )}

        {errorMsg && (
          <div
            role="alert"
            className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
          >
            {errorMsg}
          </div>
        )}

        {preview && !preview.isValid && (
          <div
            role="alert"
            className="space-y-1.5 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
          >
            <p className="font-semibold">
              Validation failed ({preview.errors.length}{" "}
              {preview.errors.length === 1 ? "issue" : "issues"}):
            </p>
            <ul className="max-h-40 list-disc space-y-1 overflow-y-auto pl-4">
              {preview.errors.map((err, idx) => (
                <li key={`${err.location}-${idx}`}>
                  <strong>{err.location}</strong>
                  {err.field ? ` (${err.field})` : ""}: {err.message}
                </li>
              ))}
            </ul>
          </div>
        )}

        {preview && preview.isValid && preview.plan && (
          <div className="space-y-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div>
                <div className="flex items-center gap-2">
                  <CheckCircle2 className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
                  <span className="text-sm font-semibold">{preview.plan.title}</span>
                  <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                    Will import as draft
                  </span>
                </div>
                {preview.plan.description && (
                  <p className="mt-1 text-xs text-[var(--text-secondary)]">
                    {preview.plan.description}
                  </p>
                )}
              </div>
              <div className="flex flex-wrap gap-2 text-[11px] text-[var(--text-secondary)]">
                <span>{preview.totalPhases} phases</span>
                <span>·</span>
                <span>{preview.totalDays} days</span>
                <span>·</span>
                <span>{preview.totalTasks} tasks</span>
                <span>·</span>
                <span>{preview.totalResources} resources</span>
              </div>
            </div>

            {preview.duplicatePlanId && (
              <div
                role="alert"
                className="space-y-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-800 dark:text-amber-200"
              >
                <div className="flex items-start gap-2">
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                  <p>
                    A plan titled <strong>{preview.duplicatePlanTitle}</strong> already exists.
                    Existing plans are never overwritten. Edit the title below or confirm
                    creating a new copy.
                  </p>
                </div>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={allowDuplicateCopy}
                    onChange={(e) => setAllowDuplicateCopy(e.target.checked)}
                  />
                  <span>Create as a new copy even if title matches</span>
                </label>
              </div>
            )}

            <label className="flex flex-col gap-1 text-xs">
              <span className="font-medium text-[var(--text-secondary)]">
                Imported Plan Title (editable)
              </span>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={overrideTitle}
                  onChange={(e) => setOverrideTitle(e.target.value)}
                  placeholder={preview.plan.title}
                  className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs"
                />
                <button
                  type="button"
                  onClick={() => void runPreview(format, content, overrideTitle)}
                  className="rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface)]"
                >
                  Re-check
                </button>
              </div>
            </label>

            <ul className="max-h-48 divide-y divide-[var(--border-subtle)] overflow-y-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-xs">
              {preview.plan.days.map((day) => (
                <li key={day.dayNumber} className="px-3 py-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium">
                      Day {day.dayNumber}: {day.title}
                    </span>
                    <span className="text-[11px] text-[var(--text-secondary)]">
                      {day.phaseTitle ? `${day.phaseTitle} · ` : ""}
                      {day.tasks.length} {day.tasks.length === 1 ? "task" : "tasks"}
                    </span>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}

        <div className="flex justify-end gap-2 pt-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[var(--border-subtle)] px-3.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-canvas)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={
              !preview?.isValid ||
              hasUnresolvedDuplicate ||
              importMutation.isPending ||
              previewMutation.isPending
            }
            onClick={() => void handleConfirmImport()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-white hover:opacity-95 disabled:opacity-40"
          >
            <Upload className="h-3.5 w-3.5" />
            {importMutation.isPending ? "Importing…" : "Confirm Import"}
          </button>
        </div>
      </div>
    </div>
  );
}

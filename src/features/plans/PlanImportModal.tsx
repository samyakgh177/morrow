import { useState, type ChangeEvent, type ClipboardEvent, type DragEvent } from "react";
import { AlertTriangle, Check, CheckCircle2, Copy, FileUp, Upload } from "lucide-react";
import { Button, Dialog, SegmentedControl, Textarea } from "../../components/ui";
import type { PlanImportFormat, PlanImportPreview } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useImportPlanMutation, usePreviewPlanImportMutation } from "./plan-queries";

const JSON_CONVERSION_PROMPT = `Convert the plan I provide below into Morrow Import JSON (schemaVersion: 1).
If I have not pasted a plan yet, ask me to paste it.

Return a single \`json\` code block matching this structure:
{
  "schemaVersion": 1,
  "plan": {
    "title": "Plan Title",
    "description": "Short summary",
    "days": [
      {
        "dayNumber": 1,
        "title": "Day 1 Title",
        "description": "",
        "phaseTitle": "Phase Name",
        "phaseOrder": 0,
        "tasks": [
          {
            "title": "Task Title",
            "description": "",
            "priority": "medium",
            "estimatedMinutes": 30,
            "notes": "",
            "resources": [
              {
                "resourceType": "link",
                "title": "Resource Title",
                "url": "https://example.com",
                "notes": ""
              }
            ]
          }
        ]
      }
    ]
  }
}

Constraints:
- dayNumber: 1, 2, 3... in order. phaseOrder: 0, 1, 2...
- priority: low | medium | high | urgent
- estimatedMinutes: positive integer or null
- resources: [] if none; resourceType: link | video | article | doc | book | exercise | other; url must start with http:// or https://

Plan to convert:
`;

const CSV_CONVERSION_PROMPT = `Convert the plan I provide below into Morrow Import CSV.
If I have not pasted a plan yet, ask me to paste it.

Return a single \`csv\` code block with this exact 13-column header:
plan_title,plan_description,day_number,phase_title,phase_order,day_title,day_description,task_title,task_description,priority,estimated_minutes,task_notes,resources

Constraints:
- Every row MUST have exactly 13 columns. Never add extra columns; merge any extra remarks into task_notes.
- plan_title and plan_description MUST be character-for-character identical on every row (keep plan_description short, under 10 words, or leave it blank on all rows).
- Repeat day_number, phase_title, phase_order, day_title, and day_description on every task row for that day.
- day_number: 1, 2, 3... in order. phase_order: 0, 1, 2...
- priority: low | medium | high | urgent
- estimated_minutes: positive integer or blank
- resources: [] if none, or a valid JSON array with http:// or https:// URLs (resourceType: link | video | article | doc | book | exercise | other)
- Empty day: one row with blank task columns and [] for resources.
- Quote any CSV cell containing commas, quotes, or newlines.

Plan to convert:
`;

function detectFormatFromContent(raw: string, fallback: PlanImportFormat): PlanImportFormat {
  const trimmed = raw.trim();
  if (!trimmed) return fallback;
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) return "json";
  if (trimmed.includes(",") || trimmed.includes("plan_title")) return "csv";
  return fallback;
}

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
  const [isDragging, setIsDragging] = useState(false);
  const [copiedPrompt, setCopiedPrompt] = useState<PlanImportFormat | null>(null);
  const [showPromptFormat, setShowPromptFormat] = useState<PlanImportFormat | null>(null);

  const previewMutation = usePreviewPlanImportMutation();
  const importMutation = useImportPlanMutation();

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

  const processFile = async (file: File) => {
    const lowerName = file.name.toLowerCase();
    if (
      !lowerName.endsWith(".json") &&
      !lowerName.endsWith(".csv") &&
      file.type !== "application/json" &&
      file.type !== "text/csv"
    ) {
      setPreview(null);
      setErrorMsg("Unsupported file type. Please choose or drop a .json or .csv file.");
      return;
    }
    const detectedFormat: PlanImportFormat = lowerName.endsWith(".csv") ? "csv" : "json";
    setFormat(detectedFormat);
    setFileName(file.name);
    setOverrideTitle("");
    setAllowDuplicateCopy(false);
    const text = await file.text();
    setContent(text);
    await runPreview(detectedFormat, text, "");
  };

  const handleFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    await processFile(file);
  };

  const handleDragOver = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    if (!isDragging) setIsDragging(true);
  };

  const handleDragLeave = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    setIsDragging(false);
  };

  const handleDrop = async (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDragging(false);
    const file = e.dataTransfer?.files?.[0];
    if (!file) return;
    await processFile(file);
  };

  const handlePaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const pasted =
      e.clipboardData?.getData("text/plain") || e.clipboardData?.getData("text");
    if (!pasted || content.trim().length > 0) return;
    e.preventDefault();
    const detectedFormat = detectFormatFromContent(pasted, format);
    setFormat(detectedFormat);
    setFileName(null);
    setOverrideTitle("");
    setAllowDuplicateCopy(false);
    setContent(pasted);
    void runPreview(detectedFormat, pasted, "");
  };

  const handleCopyPrompt = async (targetFormat: PlanImportFormat) => {
    const promptText =
      targetFormat === "json" ? JSON_CONVERSION_PROMPT : CSV_CONVERSION_PROMPT;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(promptText);
      }
      setCopiedPrompt(targetFormat);
      window.setTimeout(() => {
        setCopiedPrompt((prev) => (prev === targetFormat ? null : prev));
      }, 2000);
    } catch {
      setShowPromptFormat(targetFormat);
    }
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
    <Dialog
      open={isOpen}
      onClose={() => {
        if (!importMutation.isPending) onClose();
      }}
      isBusy={importMutation.isPending}
      titleId="plan-import-title"
      title="Import Learning Plan"
      description="Import a structured plan from JSON or CSV. Imported plans always start as draft."
      maxWidthClass="max-w-2xl"
    >
      <div className="space-y-4">

        <div className="flex flex-wrap items-center justify-between gap-3">
          <SegmentedControl
            label="Import format"
            value={format}
            options={[
              { value: "json", label: "JSON" },
              { value: "csv", label: "CSV" },
            ]}
            onChange={(next) => {
              setFormat(next);
              void runPreview(next, content, overrideTitle);
            }}
          />
          {content.trim() && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                setFileName(null);
                setContent("");
                setOverrideTitle("");
                setAllowDuplicateCopy(false);
                setPreview(null);
                setErrorMsg(null);
              }}
            >
              Clear
            </Button>
          )}
        </div>

        <div
          data-testid="plan-dropzone"
          onDragEnter={handleDragOver}
          onDragOver={handleDragOver}
          onDragLeave={handleDragLeave}
          onDrop={(e) => void handleDrop(e)}
          className={`flex flex-col items-center justify-center gap-2 rounded-[var(--radius-lg)] border-2 border-dashed px-4 py-5 text-center transition-colors duration-[var(--duration-fast)] ${
            isDragging
              ? "border-[var(--accent)] bg-[var(--accent-subtle)]"
              : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-strong)]"
          }`}
        >
          <FileUp className="h-5 w-5 text-[var(--text-secondary)]" />
          <p className="text-xs text-[var(--text-secondary)]">
            {fileName ? (
              <>
                Selected: <strong className="text-[var(--text-primary)]">{fileName}</strong>
              </>
            ) : (
              "Drag & drop a .json or .csv file here, or choose from disk"
            )}
          </p>
          <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] shadow-[var(--shadow-xs)] hover:bg-[var(--bg-hover)]">
            <span>{fileName ? "Choose another file" : "Choose .json or .csv file"}</span>
            <input
              type="file"
              accept=".json,.csv,application/json,text/csv"
              onChange={(e) => void handleFileChange(e)}
              className="sr-only"
              aria-label="Select plan file"
            />
          </label>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor="plan-paste-input"
              className="text-xs font-medium text-[var(--text-secondary)]"
            >
              Or paste {format.toUpperCase()} content directly
            </label>
            <Button
              variant="secondary"
              size="sm"
              disabled={!content.trim() || previewMutation.isPending}
              onClick={() => void runPreview(format, content, overrideTitle)}
            >
              Preview Content
            </Button>
          </div>
          <Textarea
            id="plan-paste-input"
            rows={4}
            aria-label="Paste plan JSON or CSV"
            value={content}
            onPaste={handlePaste}
            onChange={(e) => {
              setFileName(null);
              setContent(e.target.value);
              setPreview(null);
              setErrorMsg(null);
            }}
            placeholder={
              format === "json"
                ? '{"schemaVersion": 1, "plan": { "title": "...", "days": [...] }}'
                : "plan_title,plan_description,day_number,phase_title,phase_order,day_title,..."
            }
            className="font-mono text-xs"
          />
        </div>

        <div className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-xs text-[var(--text-secondary)]">
              Have a plan in another format? Copy a prompt to convert it for Morrow:
            </span>
            <div className="flex flex-wrap items-center gap-1.5">
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handleCopyPrompt("json")}
              >
                {copiedPrompt === "json" ? (
                  <Check className="h-3.5 w-3.5 text-[var(--success-text)]" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                {copiedPrompt === "json" ? "Copied JSON Prompt" : "Copy JSON Prompt"}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handleCopyPrompt("csv")}
              >
                {copiedPrompt === "csv" ? (
                  <Check className="h-3.5 w-3.5 text-[var(--success-text)]" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                {copiedPrompt === "csv" ? "Copied CSV Prompt" : "Copy CSV Prompt"}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() =>
                  setShowPromptFormat((prev) => (prev === format ? null : format))
                }
              >
                {showPromptFormat ? "Hide Prompt" : "View Prompt"}
              </Button>
            </div>
          </div>

          {showPromptFormat && (
            <pre
              data-testid="conversion-prompt-preview"
              className="max-h-40 overflow-auto rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5 font-mono text-[11px] whitespace-pre-wrap text-[var(--text-secondary)]"
            >
              {showPromptFormat === "json" ? JSON_CONVERSION_PROMPT : CSV_CONVERSION_PROMPT}
            </pre>
          )}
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
    </Dialog>
  );
}

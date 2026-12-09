import { useEffect, useRef } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { Sparkles, X } from "lucide-react";
import { z } from "zod";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useCaptureInboxMutation } from "./inbox-queries";

const quickCaptureSchema = z.object({
  title: z.string().trim().min(1, "Capture title is required"),
  body: z.string().optional(),
  itemType: z.enum(["task", "idea", "note", "reminder"]),
  scheduledDate: z.string().optional(),
  priority: z.enum(["", "low", "medium", "high", "urgent"]),
});

type QuickCaptureFormValues = z.infer<typeof quickCaptureSchema>;

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  const selector = [
    "button:not([disabled])",
    "a[href]",
    "input:not([disabled])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    '[tabindex]:not([tabindex="-1"])',
  ].join(",");

  return Array.from(container.querySelectorAll<HTMLElement>(selector)).filter(
    (el) =>
      el.getAttribute("aria-hidden") !== "true" &&
      !el.closest("[hidden]") &&
      !el.hasAttribute("disabled"),
  );
}

export function QuickCaptureModal() {
  const isOpen = useUiStore((s) => s.quickCaptureOpen);
  const hasBlockingModalOpen = useUiStore(
    (s) =>
      s.pendingTimerSwitchTarget !== null ||
      s.timeLogsTaskId !== null ||
      s.recurringModal !== null ||
      s.editingRecurringOccurrence !== null,
  );
  const closeQuickCapture = useUiStore((s) => s.closeQuickCapture);
  const openQuickCapture = useUiStore((s) => s.openQuickCapture);
  const captureMutation = useCaptureInboxMutation();
  const titleInputRef = useRef<HTMLInputElement | null>(null);
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  const {
    register,
    handleSubmit,
    reset,
    formState: { errors },
  } = useForm<QuickCaptureFormValues>({
    resolver: zodResolver(quickCaptureSchema),
    defaultValues: {
      title: "",
      body: "",
      itemType: "task",
      scheduledDate: "",
      priority: "",
    },
  });

  const { ref: registerTitleRef, ...titleFieldProps } = register("title");

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;

      if (isOpen && e.key === "Escape") {
        e.preventDefault();
        closeQuickCapture();
        return;
      }

      if (isOpen && e.key === "Tab") {
        const container = dialogRef.current;
        if (!container) return;

        const focusables = getFocusableElements(container);
        if (focusables.length === 0) {
          e.preventDefault();
          container.focus();
          return;
        }

        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active = document.activeElement;

        if (!(active instanceof Node) || !container.contains(active)) {
          e.preventDefault();
          (e.shiftKey ? last : first).focus();
          return;
        }

        if (e.shiftKey) {
          if (active === first || active === container) {
            e.preventDefault();
            last.focus();
          }
        } else if (active === last) {
          e.preventDefault();
          first.focus();
        }
        return;
      }

      const target = e.target as HTMLElement | null;
      const isTextInput =
        target !== null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);

      if (!isTextInput && (e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "k") {
        if (!isOpen && hasBlockingModalOpen) {
          return;
        }
        e.preventDefault();
        if (isOpen) {
          closeQuickCapture();
        } else {
          openQuickCapture();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, hasBlockingModalOpen, openQuickCapture, closeQuickCapture]);

  useEffect(() => {
    if (!isOpen) return undefined;

    const onFocusIn = (e: FocusEvent) => {
      const container = dialogRef.current;
      if (!container) return;
      if (e.target instanceof Node && !container.contains(e.target)) {
        const focusables = getFocusableElements(container);
        (focusables[0] ?? container).focus();
      }
    };

    document.addEventListener("focusin", onFocusIn);
    return () => document.removeEventListener("focusin", onFocusIn);
  }, [isOpen]);

  useEffect(() => {
    if (isOpen && !wasOpenRef.current) {
      wasOpenRef.current = true;
      previousFocusRef.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;

      const id = window.setTimeout(() => {
        if (titleInputRef.current) {
          titleInputRef.current.focus();
        } else {
          dialogRef.current?.focus();
        }
      }, 0);
      return () => window.clearTimeout(id);
    }

    if (!isOpen && wasOpenRef.current) {
      wasOpenRef.current = false;
      const previous = previousFocusRef.current;
      previousFocusRef.current = null;
      if (previous && previous.isConnected && typeof previous.focus === "function") {
        previous.focus();
      }
    }

    return undefined;
  }, [isOpen]);

  if (!isOpen) {
    return null;
  }

  const onSubmit = async (values: QuickCaptureFormValues) => {
    const bodyText = values.body ?? "";
    const trimmedDate = values.scheduledDate?.trim() ?? "";

    try {
      await captureMutation.mutateAsync({
        itemType: values.itemType,
        title: values.title,
        body: bodyText.trim().length > 0 ? bodyText : null,
        scheduledDate: trimmedDate.length > 0 ? trimmedDate : null,
        priority: values.priority === "" ? null : values.priority,
      });

      reset();
      closeQuickCapture();
    } catch {
      // Recoverable error is displayed via captureMutation.error while preserving user input.
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="quick-capture-heading"
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 p-4 pt-20"
    >
      <div
        ref={dialogRef}
        tabIndex={-1}
        className="w-full max-w-lg rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl outline-none"
      >
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-[var(--accent)]" />
            <h2 id="quick-capture-heading" className="text-base font-semibold">
              Quick Capture
            </h2>
          </div>
          <button
            type="button"
            onClick={closeQuickCapture}
            aria-label="Close Quick Capture"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit(onSubmit)} className="space-y-3">
          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Title</span>
            <input
              type="text"
              placeholder="Capture a task, idea, note, or reminder…"
              {...titleFieldProps}
              ref={(el) => {
                registerTitleRef(el);
                titleInputRef.current = el;
              }}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Details / Markdown</span>
            <textarea
              rows={3}
              placeholder="Optional notes, context, or Markdown…"
              {...register("body")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            />
          </label>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Type</span>
              <select
                {...register("itemType")}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
              >
                <option value="task">Task</option>
                <option value="idea">Idea</option>
                <option value="note">Note</option>
                <option value="reminder">Reminder</option>
              </select>
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Scheduled Date</span>
              <input
                type="date"
                {...register("scheduledDate")}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Priority</span>
              <select
                {...register("priority")}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
              >
                <option value="">None</option>
                <option value="low">Low</option>
                <option value="medium">Medium</option>
                <option value="high">High</option>
                <option value="urgent">Urgent</option>
              </select>
            </label>
          </div>

          {(errors.title || captureMutation.error) && (
            <p role="alert" className="text-xs text-red-600 dark:text-red-400">
              {errors.title?.message ??
                getErrorMessage(captureMutation.error, "Failed to capture item.")}
            </p>
          )}

          <div className="flex items-center justify-between pt-2">
            <span className="text-[11px] text-[var(--text-secondary)]">
              Press ⌘K / Ctrl+K to toggle · Esc to close
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={closeQuickCapture}
                className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={captureMutation.isPending}
                className="rounded-lg bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
              >
                {captureMutation.isPending ? "Saving…" : "Save to Inbox"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}

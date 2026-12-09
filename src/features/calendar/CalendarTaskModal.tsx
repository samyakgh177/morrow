import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { CheckSquare, Repeat, Timer, X } from "lucide-react";
import { commands, type Priority, type RolloverPolicy } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { useUpdateRecurringOccurrenceMutation } from "../recurrence/recurrence-queries";
import { useCreateTaskMutation, useRescheduleTaskMutation } from "../tasks/task-queries";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";

export function CalendarTaskModal() {
  const modal = useUiStore((s) => s.calendarTaskModal);
  const closeModal = useUiStore((s) => s.closeCalendarTaskModal);
  const openTaskTimeLogs = useUiStore((s) => s.openTaskTimeLogs);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const createMutation = useCreateTaskMutation();
  const rescheduleManualMutation = useRescheduleTaskMutation();
  const updateOccurrenceMutation = useUpdateRecurringOccurrenceMutation();

  const [title, setTitle] = useState("");
  const [scheduledDate, setScheduledDate] = useState("");
  const [plannedStart, setPlannedStart] = useState("");
  const [plannedEnd, setPlannedEnd] = useState("");
  const [priority, setPriority] = useState<Priority>("medium");
  const [rolloverPolicy, setRolloverPolicy] = useState<RolloverPolicy>("carry_forward");
  const [formError, setFormError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const firstInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = modal !== null;
  const isBusy =
    createMutation.isPending ||
    rescheduleManualMutation.isPending ||
    updateOccurrenceMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: firstInputRef,
  });

  useEffect(() => {
    if (!modal) {
      setFormError(null);
      return;
    }

    if (modal.mode === "create") {
      setTitle("");
      setScheduledDate(modal.defaultDate);
      setPlannedStart("");
      setPlannedEnd("");
      setPriority(settings?.defaultPriority ?? "medium");
      setRolloverPolicy(settings?.defaultRolloverPolicy ?? "carry_forward");
      setFormError(null);
    } else {
      setTitle(modal.task.title);
      setScheduledDate(modal.task.scheduledDate ?? "");
      setPlannedStart(modal.task.plannedStart ?? "");
      setPlannedEnd(modal.task.plannedEnd ?? "");
      setPriority(modal.task.priority);
      setRolloverPolicy(modal.task.rolloverPolicy);
      setFormError(null);
    }
  }, [modal, settings]);

  if (!modal || (modal.mode === "reschedule" && modal.task.source === "plan")) {
    return null;
  }

  const timezone = settings?.timezone ?? "UTC";

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    const trimmedDate = scheduledDate.trim();
    const trimmedStart = plannedStart.trim();
    const trimmedEnd = plannedEnd.trim();

    if (trimmedStart && trimmedEnd && trimmedEnd < trimmedStart) {
      setFormError("Planned end time cannot be earlier than planned start time.");
      return;
    }

    try {
      if (modal.mode === "create") {
        if (!title.trim()) {
          setFormError("Task title is required.");
          return;
        }
        await createMutation.mutateAsync({
          title: title.trim(),
          scheduledDate: trimmedDate || null,
          plannedStart: trimmedStart || null,
          plannedEnd: trimmedEnd || null,
          priority,
          rolloverPolicy,
        });
      } else if (modal.task.source === "recurring") {
        if (!trimmedDate) {
          setFormError("Scheduled date is required for a recurring occurrence.");
          return;
        }
        await updateOccurrenceMutation.mutateAsync({
          occurrenceId: modal.task.id,
          scheduledDate: trimmedDate,
          plannedStart: trimmedStart || null,
          plannedEnd: trimmedEnd || null,
        });
      } else if (modal.task.source === "manual") {
        await rescheduleManualMutation.mutateAsync({
          id: modal.task.id,
          scheduledDate: trimmedDate || null,
          plannedStart: trimmedStart || null,
          plannedEnd: trimmedEnd || null,
        });
      }
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to save task schedule."));
    }
  };

  const isRecurring = modal.mode === "reschedule" && modal.task.source === "recurring";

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
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={modal.mode === "create" ? "New calendar task" : "Reschedule task"}
        className="w-full max-w-md rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl"
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              {modal.mode === "create" ? "New Task" : "Reschedule Task"}
            </h2>
            {modal.mode === "reschedule" && (
              <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                {isRecurring ? (
                  <>
                    <Repeat className="h-3 w-3" /> Recurring Occurrence
                  </>
                ) : (
                  <>
                    <CheckSquare className="h-3 w-3" /> Manual Task
                  </>
                )}
              </span>
            )}
          </div>
          <button
            type="button"
            disabled={isBusy}
            onClick={closeModal}
            aria-label="Close task dialog"
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          {modal.mode === "create" ? (
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Title</span>
              <input
                ref={firstInputRef}
                type="text"
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="e.g. Review sprint plan"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
              />
            </label>
          ) : (
            <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2">
              <p className="text-sm font-medium text-[var(--text-primary)]">
                {modal.task.title}
              </p>
              {modal.task.originalDate && (
                <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                  Original date: {modal.task.originalDate}
                </p>
              )}
            </div>
          )}

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Scheduled date</span>
            <input
              ref={modal.mode === "reschedule" ? firstInputRef : undefined}
              type="date"
              required={isRecurring}
              value={scheduledDate}
              onChange={(e) => setScheduledDate(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
            />
          </label>

          <div className="space-y-1">
            <p className="text-[11px] text-[var(--text-secondary)]">
              Planned times ({timezone})
            </p>
            <div className="grid grid-cols-2 gap-3">
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Start time</span>
                <input
                  type="time"
                  value={plannedStart}
                  onChange={(e) => setPlannedStart(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">End time</span>
                <input
                  type="time"
                  value={plannedEnd}
                  onChange={(e) => setPlannedEnd(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
            </div>
          </div>

          {modal.mode === "create" && (
            <div className="grid grid-cols-2 gap-3">
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Priority</span>
                <select
                  value={priority}
                  onChange={(e) => setPriority(e.target.value as Priority)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <option value="low">Low</option>
                  <option value="medium">Medium</option>
                  <option value="high">High</option>
                  <option value="urgent">Urgent</option>
                </select>
              </label>
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Rollover policy</span>
                <select
                  value={rolloverPolicy}
                  onChange={(e) => setRolloverPolicy(e.target.value as RolloverPolicy)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <option value="carry_forward">Carry forward</option>
                  <option value="ask">Ask</option>
                  <option value="never">Never</option>
                </select>
              </label>
            </div>
          )}

          {formError && (
            <p
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {formError}
            </p>
          )}

          <div className="flex items-center justify-between gap-2 pt-2">
            <div>
              {modal.mode === "reschedule" && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => {
                    const taskId = modal.task.id;
                    closeModal();
                    openTaskTimeLogs(taskId);
                  }}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
                >
                  <Timer className="h-3.5 w-3.5" />
                  Time Logs
                </button>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={isBusy}
                onClick={closeModal}
                className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={isBusy}
                className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-60"
              >
                {modal.mode === "create" ? "Create Task" : "Save Schedule"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}

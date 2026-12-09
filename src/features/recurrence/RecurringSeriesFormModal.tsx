import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Repeat, X } from "lucide-react";
import {
  commands,
  type MissedPolicy,
  type Priority,
  type RecurrenceFrequency,
  type RecurrenceWeekday,
} from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useCreateRecurringTaskMutation,
  useRecurringSeriesQuery,
  useUpdateRecurringSeriesMutation,
} from "./recurrence-queries";

const WEEKDAY_OPTIONS: readonly { value: RecurrenceWeekday; label: string }[] = [
  { value: "mon", label: "Mon" },
  { value: "tue", label: "Tue" },
  { value: "wed", label: "Wed" },
  { value: "thu", label: "Thu" },
  { value: "fri", label: "Fri" },
  { value: "sat", label: "Sat" },
  { value: "sun", label: "Sun" },
];

export function RecurringSeriesFormModal() {
  const modal = useUiStore((s) => s.recurringModal);
  const closeModal = useUiStore((s) => s.closeRecurringModal);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });
  const { data: logicalToday } = useQuery({
    queryKey: queryKeys.logicalToday,
    queryFn: () => commands.getLogicalToday(),
  });

  const editId = modal?.mode === "edit" ? modal.recurringTaskId : null;
  const { data: existingSeries } = useRecurringSeriesQuery(editId);

  const createMutation = useCreateRecurringTaskMutation();
  const updateMutation = useUpdateRecurringSeriesMutation();

  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<Priority>("medium");
  const [missedPolicy, setMissedPolicy] = useState<MissedPolicy>("keep_as_missed");
  const [frequency, setFrequency] = useState<RecurrenceFrequency>("daily");
  const [intervalValue, setIntervalValue] = useState("1");
  const [weekdays, setWeekdays] = useState<RecurrenceWeekday[]>([]);
  const [monthMode, setMonthMode] = useState<"day" | "last_day">("day");
  const [monthDay, setMonthDay] = useState("1");
  const [timezone, setTimezone] = useState("UTC");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [maxOccurrences, setMaxOccurrences] = useState("");
  const [plannedStart, setPlannedStart] = useState("");
  const [plannedEnd, setPlannedEnd] = useState("");
  const [estimatedMinutes, setEstimatedMinutes] = useState("");
  const [areaId, setAreaId] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [goalId, setGoalId] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const titleInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = modal !== null;
  const isBusy = createMutation.isPending || updateMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: titleInputRef,
  });

  useEffect(() => {
    if (!modal) {
      setFormError(null);
      return;
    }

    if (modal.mode === "create") {
      setTitle("");
      setDescription("");
      setPriority(settings?.defaultPriority ?? "medium");
      setMissedPolicy(settings?.defaultMissedPolicy ?? "keep_as_missed");
      setFrequency("daily");
      setIntervalValue("1");
      setWeekdays([]);
      setMonthMode("day");
      setMonthDay("");
      setTimezone(settings?.timezone ?? "UTC");
      setStartDate(logicalToday ?? "2026-12-09");
      setEndDate("");
      setMaxOccurrences("");
      setPlannedStart("");
      setPlannedEnd("");
      setEstimatedMinutes("");
      setAreaId(null);
      setProjectId(null);
      setGoalId(null);
      setFormError(null);
    } else if (existingSeries) {
      const { definition, rule } = existingSeries;
      setTitle(definition.title);
      setDescription(definition.description ?? "");
      setPriority(definition.priority);
      setMissedPolicy(definition.missedPolicy);
      setFrequency(rule.frequency);
      setIntervalValue(String(rule.intervalValue));
      setWeekdays(rule.weekdays);
      setMonthMode(rule.monthLastDay ? "last_day" : "day");
      setMonthDay(rule.monthDay !== null ? String(rule.monthDay) : "");
      setTimezone(rule.timezone);
      setStartDate(rule.startDate);
      setEndDate(rule.endDate ?? "");
      setMaxOccurrences(rule.maxOccurrences !== null ? String(rule.maxOccurrences) : "");
      setPlannedStart(definition.plannedStart ?? "");
      setPlannedEnd(definition.plannedEnd ?? "");
      setEstimatedMinutes(
        definition.estimatedMinutes !== null ? String(definition.estimatedMinutes) : "",
      );
      setAreaId(definition.areaId ?? null);
      setProjectId(definition.projectId ?? null);
      setGoalId(definition.goalId ?? null);
      setFormError(null);
    }
  }, [modal, existingSeries, settings, logicalToday]);

  if (!modal) {
    return null;
  }

  const toggleWeekday = (day: RecurrenceWeekday) => {
    setWeekdays((prev) =>
      prev.includes(day) ? prev.filter((d) => d !== day) : [...prev, day],
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (!title.trim()) {
      setFormError("Title is required.");
      return;
    }
    const parsedInterval = Number.parseInt(intervalValue, 10);
    if (!Number.isFinite(parsedInterval) || parsedInterval < 1) {
      setFormError("Interval must be at least 1.");
      return;
    }
    const trimmedMonthDay = monthDay.trim();
    const parsedMonthDay =
      frequency === "monthly" && monthMode === "day" && trimmedMonthDay !== ""
        ? Number.parseInt(trimmedMonthDay, 10)
        : null;
    if (
      parsedMonthDay !== null &&
      (!Number.isFinite(parsedMonthDay) || parsedMonthDay < 1 || parsedMonthDay > 31)
    ) {
      setFormError("Day of month must be between 1 and 31.");
      return;
    }
    const parsedMaxOcc = maxOccurrences.trim()
      ? Number.parseInt(maxOccurrences.trim(), 10)
      : null;
    const parsedEstimate = estimatedMinutes.trim()
      ? Number.parseInt(estimatedMinutes.trim(), 10)
      : null;

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          title: title.trim(),
          description: description.trim() || null,
          priority,
          plannedStart: plannedStart.trim() || null,
          plannedEnd: plannedEnd.trim() || null,
          estimatedMinutes: parsedEstimate,
          notes: null,
          areaId,
          projectId,
          goalId,
          missedPolicy,
          frequency,
          intervalValue: parsedInterval,
          weekdays: frequency === "daily" || frequency === "weekly" ? weekdays : [],
          monthDay: parsedMonthDay,
          monthLastDay: frequency === "monthly" && monthMode === "last_day",
          timezone: timezone.trim() || "UTC",
          startDate,
          endDate: endDate.trim() || null,
          maxOccurrences: parsedMaxOcc,
        });
      } else {
        await updateMutation.mutateAsync({
          recurringTaskId: modal.recurringTaskId,
          scope: modal.scope,
          anchorDate: modal.scope === "this_and_future" ? (modal.anchorDate ?? startDate) : null,
          title: title.trim(),
          description: description.trim() || null,
          priority,
          plannedStart: plannedStart.trim() || null,
          plannedEnd: plannedEnd.trim() || null,
          estimatedMinutes: parsedEstimate,
          areaId,
          projectId,
          goalId,
          missedPolicy,
          frequency,
          intervalValue: parsedInterval,
          weekdays: frequency === "daily" || frequency === "weekly" ? weekdays : [],
          monthDay: parsedMonthDay,
          monthLastDay: frequency === "monthly" && monthMode === "last_day",
          timezone: timezone.trim() || "UTC",
          startDate,
          endDate: endDate.trim() || null,
          maxOccurrences: parsedMaxOcc,
        });
      }
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to save recurring task."));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[1px]"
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
        aria-labelledby="recurring-modal-heading"
        tabIndex={-1}
        className="max-h-[90vh] w-full max-w-xl overflow-y-auto rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-2xl"
      >
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Repeat className="h-4 w-4 text-[var(--accent)]" />
            <h2 id="recurring-modal-heading" className="text-sm font-semibold">
              {modal.mode === "create"
                ? "New Recurring Task"
                : modal.scope === "this_and_future"
                  ? "Edit Recurring Series (This & Future)"
                  : "Edit Recurring Series (Future Only)"}
            </h2>
          </div>
          <button
            type="button"
            disabled={isBusy}
            onClick={closeModal}
            aria-label="Close recurring task dialog"
            className="rounded-md p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Title</span>
            <input
              ref={titleInputRef}
              type="text"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g. Daily review"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Description</span>
            <input
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            />
          </label>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Frequency</span>
              <select
                value={frequency}
                onChange={(e) => setFrequency(e.target.value as RecurrenceFrequency)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              >
                <option value="daily">Daily</option>
                <option value="weekly">Weekly</option>
                <option value="monthly">Monthly</option>
                <option value="yearly">Yearly</option>
                <option value="interval">Interval (days)</option>
              </select>
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Every</span>
              <input
                type="number"
                min={1}
                value={intervalValue}
                onChange={(e) => setIntervalValue(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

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
              <span className="text-[var(--text-secondary)]">Missed policy</span>
              <select
                value={missedPolicy}
                onChange={(e) => setMissedPolicy(e.target.value as MissedPolicy)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              >
                <option value="keep_as_missed">Keep as missed</option>
                <option value="skip">Auto-skip</option>
                <option value="ask">Ask</option>
              </select>
            </label>
          </div>

          {(frequency === "daily" || frequency === "weekly") && (
            <div className="space-y-1">
              <p className="text-xs text-[var(--text-secondary)]">
                Weekdays {frequency === "daily" ? "(optional filter)" : "(optional; defaults to start date)"}
              </p>
              <div className="flex flex-wrap gap-1.5">
                {WEEKDAY_OPTIONS.map((opt) => {
                  const selected = weekdays.includes(opt.value);
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      onClick={() => toggleWeekday(opt.value)}
                      aria-pressed={selected}
                      className={`rounded-md border px-2.5 py-1 text-xs font-medium ${
                        selected
                          ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {frequency === "monthly" && (
            <div className="grid grid-cols-2 gap-3">
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Monthly day mode</span>
                <select
                  value={monthMode}
                  onChange={(e) => setMonthMode(e.target.value as "day" | "last_day")}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <option value="day">Specific day of month</option>
                  <option value="last_day">Last day of month</option>
                </select>
              </label>

              {monthMode === "day" && (
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">Day (1–31)</span>
                  <input
                    type="number"
                    min={1}
                    max={31}
                    placeholder="Same as start date"
                    value={monthDay}
                    onChange={(e) => setMonthDay(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                  />
                </label>
              )}
            </div>
          )}

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Start date</span>
              <input
                type="date"
                required
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">End date (optional)</span>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Max occurrences</span>
              <input
                type="number"
                min={1}
                value={maxOccurrences}
                onChange={(e) => setMaxOccurrences(e.target.value)}
                placeholder="Unlimited"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Planned start</span>
              <input
                type="time"
                value={plannedStart}
                onChange={(e) => setPlannedStart(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Planned end</span>
              <input
                type="time"
                value={plannedEnd}
                onChange={(e) => setPlannedEnd(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Est. min</span>
              <input
                type="number"
                min={1}
                value={estimatedMinutes}
                onChange={(e) => setEstimatedMinutes(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Timezone</span>
              <input
                type="text"
                value={timezone}
                onChange={(e) => setTimezone(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          </div>

          <RelationshipPickers
            compact
            idPrefix="recurring-series"
            areaId={areaId}
            projectId={projectId}
            goalId={goalId}
            onAreaChange={setAreaId}
            onProjectChange={setProjectId}
            onGoalChange={setGoalId}
          />

          {formError && (
            <p
              role="alert"
              className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {formError}
            </p>
          )}

          <div className="flex justify-end gap-2 pt-2">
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
              {isBusy
                ? "Saving..."
                : modal.mode === "create"
                  ? "Create Series"
                  : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

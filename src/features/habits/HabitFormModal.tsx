import { useEffect, useRef, useState } from "react";
import { History, X } from "lucide-react";
import type {
  HabitFrequency,
  HabitTrackingType,
  RecurrenceWeekday,
} from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import { useLogicalTodayQuery } from "../tasks/task-queries";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import {
  useCreateHabitMutation,
  useHabitActivityQuery,
  useUpdateHabitMutation,
} from "./habit-queries";

const WEEKDAY_OPTIONS: { value: RecurrenceWeekday; label: string }[] = [
  { value: "mon", label: "Mon" },
  { value: "tue", label: "Tue" },
  { value: "wed", label: "Wed" },
  { value: "thu", label: "Thu" },
  { value: "fri", label: "Fri" },
  { value: "sat", label: "Sat" },
  { value: "sun", label: "Sun" },
];

const TRACKING_LABELS: Record<HabitTrackingType, string> = {
  boolean: "Boolean (Done / Not Done)",
  numeric: "Numeric (Count / Amount)",
  duration: "Duration (Seconds / Minutes)",
};

export function HabitFormModal() {
  const modal = useUiStore((s) => s.habitModal);
  const closeModal = useUiStore((s) => s.closeHabitModal);
  const { data: logicalToday } = useLogicalTodayQuery();

  const habitId = modal?.mode === "edit" ? modal.habit.id : undefined;
  const { data: activityEvents = [] } = useHabitActivityQuery(habitId);

  const createMutation = useCreateHabitMutation();
  const updateMutation = useUpdateHabitMutation();

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [trackingType, setTrackingType] = useState<HabitTrackingType>("boolean");
  const [frequency, setFrequency] = useState<HabitFrequency>("daily");
  const [targetCount, setTargetCount] = useState("");
  const [targetValue, setTargetValue] = useState("");
  const [minThreshold, setMinThreshold] = useState("");
  const [unit, setUnit] = useState("");
  const [weekdays, setWeekdays] = useState<RecurrenceWeekday[]>([]);
  const [restDays, setRestDays] = useState<RecurrenceWeekday[]>([]);
  const [intervalValue, setIntervalValue] = useState("1");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [reminderTime, setReminderTime] = useState("");
  const [areaId, setAreaId] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [goalId, setGoalId] = useState<string | null>(null);
  const [showHistory, setShowHistory] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const nameInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = modal !== null;
  const isBusy = createMutation.isPending || updateMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: nameInputRef,
  });

  useEffect(() => {
    if (!modal) {
      setFormError(null);
      setShowHistory(false);
      return;
    }

    if (modal.mode === "create") {
      setName("");
      setDescription("");
      setTrackingType("boolean");
      setFrequency("daily");
      setTargetCount("");
      setTargetValue("");
      setMinThreshold("");
      setUnit("");
      setWeekdays([]);
      setRestDays([]);
      setIntervalValue("1");
      setStartDate(logicalToday ?? "2026-12-10");
      setEndDate("");
      setReminderTime("");
      setAreaId(null);
      setProjectId(null);
      setGoalId(null);
      setShowHistory(false);
      setFormError(null);
    } else {
      const h = modal.habit;
      setName(h.name);
      setDescription(h.description ?? "");
      setTrackingType(h.trackingType);
      setFrequency(h.frequency);
      setTargetCount(h.targetCount !== null ? String(h.targetCount) : "");
      setTargetValue(h.targetValue !== null ? String(h.targetValue) : "");
      setMinThreshold(h.minThreshold !== null ? String(h.minThreshold) : "");
      setUnit(h.unit ?? "");
      setWeekdays(h.weekdays);
      setRestDays(h.restDays);
      setIntervalValue(String(h.intervalValue));
      setStartDate(h.startDate);
      setEndDate(h.endDate ?? "");
      setReminderTime(h.reminderTime ?? "");
      setAreaId(h.areaId ?? null);
      setProjectId(h.projectId ?? null);
      setGoalId(h.goalId ?? null);
      setShowHistory(false);
      setFormError(null);
    }
  }, [modal, logicalToday]);

  if (!modal) {
    return null;
  }

  const toggleDay = (
    list: RecurrenceWeekday[],
    setter: (next: RecurrenceWeekday[]) => void,
    day: RecurrenceWeekday,
  ) => {
    setter(list.includes(day) ? list.filter((d) => d !== day) : [...list, day]);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (!name.trim()) {
      setFormError("Habit name is required.");
      return;
    }

    const parsedInterval = Number.parseInt(intervalValue, 10);
    if (!Number.isFinite(parsedInterval) || parsedInterval < 1) {
      setFormError("Interval must be at least 1.");
      return;
    }

    const parsedTargetCount = targetCount.trim()
      ? Number.parseInt(targetCount.trim(), 10)
      : null;
    const parsedTargetValue = targetValue.trim()
      ? Number.parseFloat(targetValue.trim())
      : null;
    const parsedMinThreshold = minThreshold.trim()
      ? Number.parseFloat(minThreshold.trim())
      : null;

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          name: name.trim(),
          description: description.trim() || null,
          trackingType,
          frequency,
          targetCount: parsedTargetCount,
          targetValue: trackingType === "boolean" ? null : parsedTargetValue,
          minThreshold: trackingType === "boolean" ? null : parsedMinThreshold,
          unit: trackingType === "boolean" ? null : unit.trim() || null,
          weekdays,
          restDays,
          intervalValue: parsedInterval,
          startDate,
          endDate: endDate.trim() || null,
          reminderTime: reminderTime.trim() || null,
          areaId,
          goalId,
          projectId,
        });
      } else {
        await updateMutation.mutateAsync({
          id: modal.habit.id,
          expectedVersion: modal.habit.version,
          name: name.trim(),
          description: description.trim() || null,
          frequency,
          targetCount: parsedTargetCount,
          targetValue: trackingType === "boolean" ? null : parsedTargetValue,
          minThreshold: trackingType === "boolean" ? null : parsedMinThreshold,
          unit: trackingType === "boolean" ? null : unit.trim() || null,
          weekdays,
          restDays,
          intervalValue: parsedInterval,
          startDate,
          endDate: endDate.trim() || null,
          reminderTime: reminderTime.trim() || null,
          areaId,
          goalId,
          projectId,
        });
      }
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to save habit."));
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
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={modal.mode === "create" ? "New habit" : "Edit habit"}
        className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl"
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              {modal.mode === "create" ? "New Habit" : "Edit Habit"}
            </h2>
            {modal.mode === "edit" && (
              <span className="rounded-full bg-[var(--bg-muted)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                {TRACKING_LABELS[trackingType]}
              </span>
            )}
          </div>
          <button
            type="button"
            disabled={isBusy}
            onClick={closeModal}
            aria-label="Close habit dialog"
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Name</span>
            <input
              ref={nameInputRef}
              type="text"
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Drink water"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Description</span>
            <input
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional description"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            />
          </label>

          <div className="grid grid-cols-2 gap-3">
            {modal.mode === "create" ? (
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Tracking type</span>
                <select
                  value={trackingType}
                  onChange={(e) => setTrackingType(e.target.value as HabitTrackingType)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <option value="boolean">Boolean</option>
                  <option value="numeric">Numeric</option>
                  <option value="duration">Duration (seconds)</option>
                </select>
              </label>
            ) : (
              <div className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Tracking type (fixed)</span>
                <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-muted)]/50 px-2.5 py-1.5 text-xs text-[var(--text-primary)]">
                  {trackingType}
                </div>
              </div>
            )}

            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Frequency</span>
              <select
                value={frequency}
                onChange={(e) => setFrequency(e.target.value as HabitFrequency)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              >
                <option value="daily">Daily</option>
                <option value="weekly">Weekly</option>
                <option value="monthly">Monthly</option>
                <option value="custom">Custom interval</option>
              </select>
            </label>
          </div>

          {(frequency === "weekly" || frequency === "monthly") && (
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">
                Target count per {frequency === "weekly" ? "week" : "month"}
              </span>
              <input
                type="number"
                min={1}
                value={targetCount}
                onChange={(e) => setTargetCount(e.target.value)}
                placeholder="e.g. 3"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          )}

          {frequency === "custom" && (
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Interval (days)</span>
              <input
                type="number"
                min={1}
                value={intervalValue}
                onChange={(e) => setIntervalValue(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          )}

          {trackingType !== "boolean" && (
            <div className="grid grid-cols-3 gap-3">
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">
                  Target {trackingType === "duration" ? "(sec)" : "value"}
                </span>
                <input
                  type="number"
                  step="any"
                  min={0.01}
                  value={targetValue}
                  onChange={(e) => setTargetValue(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Min threshold</span>
                <input
                  type="number"
                  step="any"
                  min={0.01}
                  value={minThreshold}
                  onChange={(e) => setMinThreshold(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
              <label className="flex flex-col gap-1 text-xs">
                <span className="text-[var(--text-secondary)]">Unit</span>
                <input
                  type="text"
                  value={unit}
                  onChange={(e) => setUnit(e.target.value)}
                  placeholder={trackingType === "duration" ? "sec" : "e.g. L"}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
            </div>
          )}

          {(frequency === "daily" || frequency === "weekly") && (
            <div className="space-y-1">
              <p className="text-xs text-[var(--text-secondary)]">
                Required weekdays (optional)
              </p>
              <div className="flex flex-wrap gap-1.5">
                {WEEKDAY_OPTIONS.map((opt) => {
                  const selected = weekdays.includes(opt.value);
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      onClick={() => toggleDay(weekdays, setWeekdays, opt.value)}
                      aria-pressed={selected}
                      className={`rounded-md border px-2 py-1 text-xs font-medium ${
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

          <div className="space-y-1">
            <p className="text-xs text-[var(--text-secondary)]">Rest days (optional)</p>
            <div className="flex flex-wrap gap-1.5">
              {WEEKDAY_OPTIONS.map((opt) => {
                const selected = restDays.includes(opt.value);
                return (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => toggleDay(restDays, setRestDays, opt.value)}
                    aria-pressed={selected}
                    className={`rounded-md border px-2 py-1 text-xs font-medium ${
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

          <div className="grid grid-cols-3 gap-3">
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
              <span className="text-[var(--text-secondary)]">End date</span>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Reminder time</span>
              <input
                type="time"
                value={reminderTime}
                onChange={(e) => setReminderTime(e.target.value)}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          </div>

          {modal.mode === "edit" && (
            <div className="border-t border-[var(--border-subtle)] pt-2">
              <button
                type="button"
                onClick={() => setShowHistory((prev) => !prev)}
                className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <History className="h-3.5 w-3.5" />
                {showHistory
                  ? "Hide activity history"
                  : `Activity history (${activityEvents.length})`}
              </button>

              {showHistory && (
                <ul className="mt-2 max-h-32 space-y-1 overflow-y-auto rounded-lg bg-[var(--bg-canvas)] p-2 text-[11px] text-[var(--text-secondary)]">
                  {activityEvents.length === 0 ? (
                    <li>No activity entries recorded.</li>
                  ) : (
                    activityEvents.map((act) => (
                      <li key={act.id} className="flex items-center justify-between gap-2">
                        <span className="font-medium capitalize text-[var(--text-primary)]">
                          {act.eventType}
                        </span>
                        <span>{act.occurredAt}</span>
                      </li>
                    ))
                  )}
                </ul>
              )}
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

          <RelationshipPickers
            compact
            idPrefix="habit-form"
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
              {modal.mode === "create" ? "Create Habit" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

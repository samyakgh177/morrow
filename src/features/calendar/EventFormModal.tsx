import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { CalendarDays, Clock, History, Trash2, X } from "lucide-react";
import { commands } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import {
  configuredLocalInputToUtcIso,
  splitConfiguredLocalInput,
  utcIsoToConfiguredLocalInput,
} from "../timer/time-format";
import { useModalFocusTrap } from "../timer/useModalFocusTrap";
import { stepCalendarDate } from "./calendar-dates";
import {
  useCalendarEventActivityQuery,
  useCalendarEventQuery,
  useCreateCalendarEventMutation,
  useDeleteCalendarEventMutation,
  useUpdateCalendarEventMutation,
} from "./calendar-queries";

const COLOR_PRESETS = [
  { label: "Default", value: "" },
  { label: "Sky", value: "#0ea5e9" },
  { label: "Emerald", value: "#10b981" },
  { label: "Amber", value: "#f59e0b" },
  { label: "Rose", value: "#f43f5e" },
  { label: "Violet", value: "#8b5cf6" },
];

function computeDefaultEndTime(startTime: string, durationMinutes: number): {
  endTime: string;
  crossesMidnight: boolean;
} {
  const match = /^(\d{2}):(\d{2})/.exec(startTime.trim());
  if (!match) return { endTime: "10:00", crossesMidnight: false };
  const startTotal = Number.parseInt(match[1], 10) * 60 + Number.parseInt(match[2], 10);
  const endTotal = startTotal + Math.max(15, durationMinutes);
  const crossesMidnight = endTotal >= 24 * 60;
  const wrapped = ((endTotal % (24 * 60)) + 24 * 60) % (24 * 60);
  const hh = String(Math.floor(wrapped / 60)).padStart(2, "0");
  const mm = String(wrapped % 60).padStart(2, "0");
  return { endTime: `${hh}:${mm}`, crossesMidnight };
}

function normalizeClockForComparison(raw: string): string {
  const trimmed = raw.trim();
  if (/^\d{2}:\d{2}$/.test(trimmed)) return `${trimmed}:00.000`;
  if (/^\d{2}:\d{2}:\d{2}$/.test(trimmed)) return `${trimmed}.000`;
  return trimmed;
}

export function EventFormModal() {
  const modal = useUiStore((s) => s.calendarEventModal);
  const closeModal = useUiStore((s) => s.closeCalendarEventModal);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const eventId = modal?.mode === "edit" ? modal.eventId : undefined;
  const {
    data: existingEvent,
    isLoading: isEventLoading,
    isError: isEventError,
    error: eventError,
    refetch: refetchEvent,
  } = useCalendarEventQuery(eventId);
  const { data: activityEvents = [] } = useCalendarEventActivityQuery(eventId);

  const createMutation = useCreateCalendarEventMutation();
  const updateMutation = useUpdateCalendarEventMutation();
  const deleteMutation = useDeleteCalendarEventMutation();

  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [allDay, setAllDay] = useState(false);
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [startTime, setStartTime] = useState("09:00");
  const [endTime, setEndTime] = useState("10:00");
  const [location, setLocation] = useState("");
  const [color, setColor] = useState("");
  const [reminderMinutes, setReminderMinutes] = useState("");
  const [areaId, setAreaId] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [goalId, setGoalId] = useState<string | null>(null);
  const [showHistory, setShowHistory] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const [initialTimedBaseline, setInitialTimedBaseline] = useState<{
    startDate: string;
    startTime: string;
    startAtIso: string;
    endDate: string;
    endTime: string;
    endAtIso: string;
  } | null>(null);

  const dialogRef = useRef<HTMLDivElement | null>(null);
  const titleInputRef = useRef<HTMLInputElement | null>(null);

  const isOpen = modal !== null;
  const isBusy =
    createMutation.isPending || updateMutation.isPending || deleteMutation.isPending;

  useModalFocusTrap({
    isOpen,
    isBusy,
    onClose: closeModal,
    containerRef: dialogRef,
    initialFocusRef: titleInputRef,
  });

  const timezone = settings?.timezone ?? "UTC";
  const defaultDuration = settings?.defaultEventDurationMinutes ?? 60;

  useEffect(() => {
    if (!modal) {
      setFormError(null);
      setShowHistory(false);
      setInitialTimedBaseline(null);
      return;
    }

    if (modal.mode === "create") {
      const { endTime: nextEnd, crossesMidnight } = computeDefaultEndTime(
        "09:00",
        defaultDuration,
      );
      setTitle("");
      setDescription("");
      setAllDay(false);
      setStartDate(modal.defaultDate);
      setEndDate(
        crossesMidnight ? stepCalendarDate(modal.defaultDate, 1) : modal.defaultDate,
      );
      setStartTime("09:00");
      setEndTime(nextEnd);
      setLocation("");
      setColor("");
      setReminderMinutes("");
      setAreaId(null);
      setProjectId(null);
      setGoalId(null);
      setShowHistory(false);
      setInitialTimedBaseline(null);
      setFormError(null);
    } else if (existingEvent) {
      setTitle(existingEvent.title);
      setDescription(existingEvent.description ?? "");
      setAllDay(existingEvent.allDay);
      setLocation(existingEvent.location ?? "");
      setColor(existingEvent.color ?? "");
      setReminderMinutes(
        existingEvent.reminderMinutes !== null
          ? String(existingEvent.reminderMinutes)
          : "",
      );
      setAreaId(existingEvent.areaId ?? null);
      setProjectId(existingEvent.projectId ?? null);
      setGoalId(existingEvent.goalId ?? null);
      setShowHistory(false);
      setFormError(null);

      if (existingEvent.allDay) {
        setStartDate(existingEvent.startDate ?? "");
        setEndDate(existingEvent.endDate ?? existingEvent.startDate ?? "");
        setInitialTimedBaseline(null);
      } else if (existingEvent.startAt && existingEvent.endAt) {
        const sLocal = splitConfiguredLocalInput(
          utcIsoToConfiguredLocalInput(existingEvent.startAt, timezone),
        );
        const eLocal = splitConfiguredLocalInput(
          utcIsoToConfiguredLocalInput(existingEvent.endAt, timezone),
        );
        setStartDate(sLocal.date);
        setStartTime(sLocal.time);
        setEndDate(eLocal.date);
        setEndTime(eLocal.time);
        setInitialTimedBaseline({
          startDate: sLocal.date,
          startTime: sLocal.time,
          startAtIso: existingEvent.startAt,
          endDate: eLocal.date,
          endTime: eLocal.time,
          endAtIso: existingEvent.endAt,
        });
      }
    }
  }, [modal, existingEvent, timezone, defaultDuration]);

  if (!modal) {
    return null;
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);

    if (modal.mode === "edit" && !existingEvent) {
      setFormError("Calendar event is unavailable.");
      return;
    }

    if (!title.trim()) {
      setFormError("Event title is required.");
      return;
    }

    const parsedReminder = reminderMinutes.trim()
      ? Number.parseInt(reminderMinutes.trim(), 10)
      : null;
    if (
      parsedReminder !== null &&
      (!Number.isFinite(parsedReminder) || parsedReminder < 0)
    ) {
      setFormError("Reminder minutes must be 0 or greater.");
      return;
    }

    let resolvedStartAt: string | null = null;
    let resolvedEndAt: string | null = null;

    if (allDay) {
      if (!startDate || !endDate) {
        setFormError("Start date and end date are required for all-day events.");
        return;
      }
      if (endDate < startDate) {
        setFormError("All-day end date cannot be earlier than start date.");
        return;
      }
    } else {
      if (!startDate || !endDate || !startTime.trim() || !endTime.trim()) {
        setFormError("Start and end date/time are required for timed events.");
        return;
      }

      if (
        initialTimedBaseline &&
        startDate === initialTimedBaseline.startDate &&
        startTime === initialTimedBaseline.startTime
      ) {
        resolvedStartAt = initialTimedBaseline.startAtIso;
      } else {
        const sConv = configuredLocalInputToUtcIso(
          `${startDate}T${normalizeClockForComparison(startTime)}`,
          timezone,
        );
        if (!sConv.ok) {
          setFormError(sConv.error);
          return;
        }
        resolvedStartAt = sConv.utcIso;
      }

      if (
        initialTimedBaseline &&
        endDate === initialTimedBaseline.endDate &&
        endTime === initialTimedBaseline.endTime
      ) {
        resolvedEndAt = initialTimedBaseline.endAtIso;
      } else {
        const eConv = configuredLocalInputToUtcIso(
          `${endDate}T${normalizeClockForComparison(endTime)}`,
          timezone,
        );
        if (!eConv.ok) {
          setFormError(eConv.error);
          return;
        }
        resolvedEndAt = eConv.utcIso;
      }

      if (Date.parse(resolvedEndAt) < Date.parse(resolvedStartAt)) {
        setFormError("End time cannot be earlier than start time.");
        return;
      }
    }

    try {
      if (modal.mode === "create") {
        await createMutation.mutateAsync({
          title: title.trim(),
          description: description.trim() || null,
          allDay,
          startAt: allDay ? null : resolvedStartAt,
          endAt: allDay ? null : resolvedEndAt,
          startDate: allDay ? startDate : null,
          endDate: allDay ? endDate : null,
          location: location.trim() || null,
          color: color.trim() || null,
          reminderMinutes: parsedReminder,
          areaId,
          projectId,
          goalId,
        });
      } else if (existingEvent) {
        await updateMutation.mutateAsync({
          id: existingEvent.id,
          expectedVersion: existingEvent.version,
          title: title.trim(),
          description: description.trim() || null,
          startAt: allDay ? null : resolvedStartAt,
          endAt: allDay ? null : resolvedEndAt,
          startDate: allDay ? startDate : null,
          endDate: allDay ? endDate : null,
          location: location.trim() || null,
          color: color.trim() || null,
          reminderMinutes: parsedReminder,
          areaId,
          projectId,
          goalId,
        });
      }
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to save calendar event."));
    }
  };

  const handleDelete = async () => {
    if (!existingEvent) return;
    setFormError(null);
    try {
      await deleteMutation.mutateAsync({
        id: existingEvent.id,
        expectedVersion: existingEvent.version,
      });
      closeModal();
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to delete calendar event."));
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
        aria-label={modal.mode === "create" ? "New calendar event" : "Edit calendar event"}
        className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl"
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              {modal.mode === "create" ? "New Calendar Event" : "Edit Calendar Event"}
            </h2>
            {modal.mode === "edit" && existingEvent && (
              <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-muted)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                {existingEvent.allDay ? (
                  <>
                    <CalendarDays className="h-3 w-3" /> All-Day Event
                  </>
                ) : (
                  <>
                    <Clock className="h-3 w-3" /> Timed Event
                  </>
                )}
              </span>
            )}
          </div>
          <button
            type="button"
            disabled={isBusy}
            onClick={closeModal}
            aria-label="Close event dialog"
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {modal.mode === "edit" && isEventLoading ? (
          <div className="mt-4 space-y-3">
            <p className="text-sm text-[var(--text-secondary)]">Loading event…</p>
            <div className="flex justify-end">
              <button
                type="button"
                onClick={closeModal}
                className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
              >
                Cancel
              </button>
            </div>
          </div>
        ) : modal.mode === "edit" && (isEventError || !existingEvent) ? (
          <div className="mt-4 space-y-3">
            <p
              role="alert"
              className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
            >
              {getErrorMessage(eventError, "Failed to load calendar event.")}
            </p>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={closeModal}
                className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
              >
                Close
              </button>
              <button
                type="button"
                onClick={() => void refetchEvent()}
                className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-foreground)]"
              >
                Retry
              </button>
            </div>
          </div>
        ) : (
        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Title</span>
            <input
              ref={titleInputRef}
              type="text"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g. Dentist appointment"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
          </label>

          {modal.mode === "create" && (
            <label className="flex items-center gap-2 text-xs text-[var(--text-primary)]">
              <input
                type="checkbox"
                checked={allDay}
                onChange={(e) => setAllDay(e.target.checked)}
              />
              <span>All-day event (inclusive local dates)</span>
            </label>
          )}

          {allDay ? (
            <div className="grid grid-cols-2 gap-3">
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
                <span className="text-[var(--text-secondary)]">End date (inclusive)</span>
                <input
                  type="date"
                  required
                  value={endDate}
                  onChange={(e) => setEndDate(e.target.value)}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
              </label>
            </div>
          ) : (
            <div className="space-y-2">
              <p className="text-[11px] text-[var(--text-secondary)]">
                Timezone: <span className="font-medium">{timezone}</span>
              </p>
              <div className="grid grid-cols-2 gap-3">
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
                  <span className="text-[var(--text-secondary)]">Start time</span>
                  <input
                    type="time"
                    step={1}
                    required
                    value={startTime.slice(0, 8)}
                    onChange={(e) => setStartTime(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                  />
                </label>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">End date</span>
                  <input
                    type="date"
                    required
                    value={endDate}
                    onChange={(e) => setEndDate(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                  />
                </label>
                <label className="flex flex-col gap-1 text-xs">
                  <span className="text-[var(--text-secondary)]">End time</span>
                  <input
                    type="time"
                    step={1}
                    required
                    value={endTime.slice(0, 8)}
                    onChange={(e) => setEndTime(e.target.value)}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                  />
                </label>
              </div>
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Location</span>
              <input
                type="text"
                value={location}
                onChange={(e) => setLocation(e.target.value)}
                placeholder="Optional location"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs">
              <span className="text-[var(--text-secondary)]">Reminder (minutes before)</span>
              <input
                type="number"
                min={0}
                value={reminderMinutes}
                onChange={(e) => setReminderMinutes(e.target.value)}
                placeholder="None"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
              />
            </label>
          </div>

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Color</span>
            <select
              value={color}
              onChange={(e) => setColor(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
            >
              {COLOR_PRESETS.map((opt) => (
                <option key={opt.label} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="text-[var(--text-secondary)]">Description</span>
            <textarea
              rows={2}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Optional notes"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            />
          </label>

          {modal.mode === "edit" && (
            <div className="border-t border-[var(--border-subtle)] pt-2">
              <button
                type="button"
                onClick={() => setShowHistory((prev) => !prev)}
                className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <History className="h-3.5 w-3.5" />
                {showHistory ? "Hide activity history" : `Activity history (${activityEvents.length})`}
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
            idPrefix="event-form"
            areaId={areaId}
            projectId={projectId}
            goalId={goalId}
            onAreaChange={setAreaId}
            onProjectChange={setProjectId}
            onGoalChange={setGoalId}
          />

          <div className="flex items-center justify-between gap-2 pt-2">
            <div>
              {modal.mode === "edit" && existingEvent && (
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => void handleDelete()}
                  className="inline-flex items-center gap-1 rounded-lg border border-red-400/50 px-3 py-1.5 text-xs font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Delete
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
                {modal.mode === "create" ? "Create Event" : "Save Changes"}
              </button>
            </div>
          </div>
        </form>
        )}
      </div>
    </div>
  );
}

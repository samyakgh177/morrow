import { CalendarDays, Clock, MapPin, Pencil, RotateCcw, Trash2 } from "lucide-react";
import type { CalendarEvent, TaskExecution, TimeFormat } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { TaskRow } from "../tasks/TaskRow";
import { formatTimedEventRange } from "./calendar-dates";
import {
  useDeleteCalendarEventMutation,
  useRestoreCalendarEventMutation,
} from "./calendar-queries";

interface CalendarDayViewProps {
  selectedDate: string;
  logicalToday: string;
  events: CalendarEvent[];
  tasks: TaskExecution[];
  timezone: string;
  timeFormat: TimeFormat;
  onActionError: (msg: string | null) => void;
}

export function CalendarDayView({
  selectedDate,
  logicalToday,
  events,
  tasks,
  timezone,
  timeFormat,
  onActionError,
}: CalendarDayViewProps) {
  const openEventModal = useUiStore((s) => s.openCalendarEventModal);
  const deleteMutation = useDeleteCalendarEventMutation();
  const restoreMutation = useRestoreCalendarEventMutation();

  const allDayEvents = events.filter((ev) => ev.allDay);
  const timedEvents = events.filter((ev) => !ev.allDay);

  const renderEventCard = (ev: CalendarEvent) => {
    const isDeleted = ev.deletedAt !== null;
    const timingLabel = ev.allDay
      ? ev.startDate === ev.endDate
        ? `All day (${ev.startDate})`
        : `All day (${ev.startDate} – ${ev.endDate})`
      : ev.startAt && ev.endAt
        ? formatTimedEventRange(ev.startAt, ev.endAt, timezone, timeFormat)
        : "Timed";

    return (
      <li
        key={ev.id}
        className={`flex flex-wrap items-start justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 ${
          isDeleted ? "opacity-60" : ""
        }`}
        style={
          ev.color
            ? { borderLeftWidth: "4px", borderLeftColor: ev.color }
            : { borderLeftWidth: "4px", borderLeftColor: "var(--accent)" }
        }
      >
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <span className="inline-flex items-center gap-1 rounded-full bg-[var(--accent)]/15 px-2 py-0.5 text-[11px] font-medium text-[var(--accent)]">
              {ev.allDay ? (
                <>
                  <CalendarDays className="h-3 w-3" /> Event · All-day
                </>
              ) : (
                <>
                  <Clock className="h-3 w-3" /> Event
                </>
              )}
            </span>
            <span className="text-sm font-medium text-[var(--text-primary)]">{ev.title}</span>
            {isDeleted && (
              <span className="rounded-full bg-red-500/15 px-2 py-0.5 text-[10px] font-medium text-red-700 dark:text-red-300">
                Deleted
              </span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-3 text-xs text-[var(--text-secondary)]">
            <span>{timingLabel}</span>
            {ev.location && (
              <span className="inline-flex items-center gap-1">
                <MapPin className="h-3 w-3" />
                {ev.location}
              </span>
            )}
            {ev.reminderMinutes !== null && (
              <span>Reminder: {ev.reminderMinutes}m before</span>
            )}
          </div>

          {ev.description && (
            <p className="text-xs text-[var(--text-secondary)]">{ev.description}</p>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          {isDeleted ? (
            <button
              type="button"
              disabled={restoreMutation.isPending}
              onClick={async () => {
                onActionError(null);
                try {
                  await restoreMutation.mutateAsync({
                    id: ev.id,
                    expectedVersion: ev.version,
                  });
                } catch (err) {
                  onActionError(
                    err instanceof Error ? err.message : "Failed to restore event.",
                  );
                }
              }}
              className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
            >
              <RotateCcw className="h-3 w-3" />
              Restore
            </button>
          ) : (
            <>
              <button
                type="button"
                aria-label={`Edit ${ev.title}`}
                onClick={() => openEventModal({ mode: "edit", eventId: ev.id })}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
              >
                <Pencil className="h-3 w-3" />
                Edit
              </button>
              <button
                type="button"
                aria-label={`Delete ${ev.title}`}
                disabled={deleteMutation.isPending}
                onClick={async () => {
                  onActionError(null);
                  try {
                    await deleteMutation.mutateAsync({
                      id: ev.id,
                      expectedVersion: ev.version,
                    });
                  } catch (err) {
                    onActionError(
                      err instanceof Error ? err.message : "Failed to delete event.",
                    );
                  }
                }}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
              >
                <Trash2 className="h-3 w-3" />
                Delete
              </button>
            </>
          )}
        </div>
      </li>
    );
  };

  return (
    <div className="space-y-6">
      <section aria-label="Standalone calendar events" className="space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
          Calendar Events ({events.length})
        </h2>

        {events.length === 0 ? (
          <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 text-center text-sm text-[var(--text-secondary)]">
            No standalone events scheduled for {selectedDate}.
          </div>
        ) : (
          <div className="space-y-3">
            {allDayEvents.length > 0 && (
              <ul aria-label="All-day events" className="space-y-2">
                {allDayEvents.map(renderEventCard)}
              </ul>
            )}
            {timedEvents.length > 0 && (
              <ul aria-label="Timed events" className="space-y-2">
                {timedEvents.map(renderEventCard)}
              </ul>
            )}
          </div>
        )}
      </section>

      <section aria-label="Scheduled tasks" className="space-y-3">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
          Scheduled Tasks ({tasks.length})
        </h2>

        {tasks.length === 0 ? (
          <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 text-center text-sm text-[var(--text-secondary)]">
            No tasks scheduled for {selectedDate}.
          </div>
        ) : (
          <ul className="space-y-2">
            {tasks.map((task) => (
              <TaskRow key={task.id} task={task} logicalToday={logicalToday} />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

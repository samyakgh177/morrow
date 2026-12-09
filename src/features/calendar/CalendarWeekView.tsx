import { CalendarDays, CheckSquare, Clock, Repeat } from "lucide-react";
import type { CalendarEvent, TaskExecution, TimeFormat, WeekStart } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import {
  eventCoversLocalDate,
  formatTimedEventStart,
  getOrderedWeekdayLabels,
  getWeekRange,
} from "./calendar-dates";

interface CalendarWeekViewProps {
  selectedDate: string;
  logicalToday: string;
  weekStartsOn: WeekStart;
  events: CalendarEvent[];
  tasks: TaskExecution[];
  timezone: string;
  timeFormat: TimeFormat;
  onSelectDate: (date: string) => void;
}

export function CalendarWeekView({
  selectedDate,
  logicalToday,
  weekStartsOn,
  events,
  tasks,
  timezone,
  timeFormat,
  onSelectDate,
}: CalendarWeekViewProps) {
  const openEventModal = useUiStore((s) => s.openCalendarEventModal);
  const openTaskModal = useUiStore((s) => s.openCalendarTaskModal);
  const { dates } = getWeekRange(selectedDate, weekStartsOn);
  const weekdayLabels = getOrderedWeekdayLabels(weekStartsOn);

  return (
    <div
      role="region"
      aria-label="Week calendar view"
      className="grid grid-cols-1 gap-2 sm:grid-cols-7"
    >
      {dates.map((dateStr, idx) => {
        const dayEvents = events.filter((ev) =>
          eventCoversLocalDate(ev, dateStr, timezone),
        );
        const dayTasks = tasks.filter((t) => t.scheduledDate === dateStr);
        const allDayEvents = dayEvents.filter((ev) => ev.allDay);
        const timedEvents = dayEvents.filter((ev) => !ev.allDay);
        const isToday = dateStr === logicalToday;
        const isSelected = dateStr === selectedDate;
        const dayNumber = dateStr.slice(8, 10);

        return (
          <div
            key={dateStr}
            data-testid={`week-day-${dateStr}`}
            className={`flex min-h-44 flex-col rounded-xl border bg-[var(--bg-surface)] p-2.5 ${
              isSelected
                ? "border-[var(--accent)]"
                : "border-[var(--border-subtle)]"
            }`}
          >
            <button
              type="button"
              onClick={() => onSelectDate(dateStr)}
              aria-label={`Open ${dateStr} in Day view`}
              className={`mb-2 flex items-center justify-between rounded-lg px-2 py-1 text-left text-xs font-medium hover:bg-[var(--bg-muted)] ${
                isToday
                  ? "bg-[var(--accent)]/15 text-[var(--accent)]"
                  : "text-[var(--text-primary)]"
              }`}
            >
              <span>{weekdayLabels[idx]}</span>
              <span className="font-semibold">{dayNumber}</span>
            </button>

            <div className="flex-1 space-y-1.5">
              {allDayEvents.map((ev) => (
                <button
                  key={`${dateStr}-${ev.id}`}
                  type="button"
                  onClick={() => openEventModal({ mode: "edit", eventId: ev.id })}
                  className={`flex w-full items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-[var(--accent)]/10 px-1.5 py-1 text-left text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--accent)]/20 ${
                    ev.deletedAt ? "opacity-55" : ""
                  }`}
                  style={
                    ev.color
                      ? { borderLeftWidth: "3px", borderLeftColor: ev.color }
                      : undefined
                  }
                >
                  <CalendarDays className="h-3 w-3 shrink-0 text-[var(--accent)]" />
                  <span className="truncate">{ev.title}</span>
                </button>
              ))}

              {timedEvents.map((ev) => (
                <button
                  key={`${dateStr}-${ev.id}`}
                  type="button"
                  onClick={() => openEventModal({ mode: "edit", eventId: ev.id })}
                  className={`flex w-full flex-col rounded-md border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-1.5 py-1 text-left text-[11px] hover:bg-[var(--bg-muted)] ${
                    ev.deletedAt ? "opacity-55" : ""
                  }`}
                  style={
                    ev.color
                      ? { borderLeftWidth: "3px", borderLeftColor: ev.color }
                      : undefined
                  }
                >
                  <span className="flex items-center gap-1 font-medium text-[var(--text-primary)]">
                    <Clock className="h-2.5 w-2.5 shrink-0 text-[var(--text-secondary)]" />
                    <span className="truncate">{ev.title}</span>
                  </span>
                  {ev.startAt && (
                    <span className="text-[10px] text-[var(--text-secondary)]">
                      {formatTimedEventStart(ev.startAt, timezone, timeFormat)}
                    </span>
                  )}
                </button>
              ))}

              {dayTasks.map((task) => {
                const isInteractive =
                  task.source === "manual" || task.source === "recurring";
                const content = (
                  <>
                    <span className="flex items-center gap-1 font-medium text-[var(--text-primary)]">
                      {task.source === "recurring" ? (
                        <Repeat className="h-2.5 w-2.5 shrink-0 text-violet-500" />
                      ) : (
                        <CheckSquare className="h-2.5 w-2.5 shrink-0 text-[var(--text-secondary)]" />
                      )}
                      <span className="truncate">{task.title}</span>
                    </span>
                    {task.plannedStart && (
                      <span className="text-[10px] text-[var(--text-secondary)]">
                        {task.plannedStart}
                        {task.plannedEnd ? `–${task.plannedEnd}` : ""}
                      </span>
                    )}
                  </>
                );
                const baseClass = `flex w-full flex-col rounded-md border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-1 text-left text-[11px] ${
                  task.status === "done" ? "line-through opacity-60" : ""
                }`;

                return isInteractive ? (
                  <button
                    key={task.id}
                    type="button"
                    onClick={() => openTaskModal({ mode: "reschedule", task })}
                    className={`${baseClass} hover:bg-[var(--bg-muted)]`}
                  >
                    {content}
                  </button>
                ) : (
                  <div key={task.id} className={`${baseClass} cursor-default`}>
                    {content}
                  </div>
                );
              })}

              {dayEvents.length === 0 && dayTasks.length === 0 && (
                <p className="px-1 text-[11px] text-[var(--text-secondary)]/60">
                  No items
                </p>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}

import { CalendarDays, CheckSquare, Clock, Repeat } from "lucide-react";
import type { CalendarEvent, TaskExecution, TimeFormat, WeekStart } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import {
  eventCoversLocalDate,
  formatTimedEventStart,
  getMonthGrid,
  getOrderedWeekdayLabels,
} from "./calendar-dates";

interface CalendarMonthViewProps {
  selectedDate: string;
  logicalToday: string;
  weekStartsOn: WeekStart;
  events: CalendarEvent[];
  tasks: TaskExecution[];
  timezone: string;
  timeFormat: TimeFormat;
  onSelectDate: (date: string) => void;
}

export function CalendarMonthView({
  selectedDate,
  logicalToday,
  weekStartsOn,
  events,
  tasks,
  timezone,
  timeFormat,
  onSelectDate,
}: CalendarMonthViewProps) {
  const openEventModal = useUiStore((s) => s.openCalendarEventModal);
  const openTaskModal = useUiStore((s) => s.openCalendarTaskModal);
  const { cells } = getMonthGrid(selectedDate, weekStartsOn);
  const weekdayLabels = getOrderedWeekdayLabels(weekStartsOn);

  return (
    <div role="region" aria-label="Month calendar view" className="space-y-2">
      <div className="grid grid-cols-7 gap-1.5 text-center text-[11px] font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
        {weekdayLabels.map((label) => (
          <div key={label} className="py-1">
            {label}
          </div>
        ))}
      </div>

      <div className="grid grid-cols-7 gap-1.5">
        {cells.map((cell) => {
          const dayEvents = events.filter((ev) =>
            eventCoversLocalDate(ev, cell.date, timezone),
          );
          const dayTasks = tasks.filter((t) => t.scheduledDate === cell.date);
          const isToday = cell.date === logicalToday;
          const isSelected = cell.date === selectedDate;

          return (
            <div
              key={cell.date}
              data-testid={`month-cell-${cell.date}`}
              className={`flex min-h-28 flex-col rounded-xl border p-1.5 ${
                cell.inCurrentMonth
                  ? "bg-[var(--bg-surface)]"
                  : "bg-[var(--bg-canvas)] opacity-60"
              } ${
                isSelected
                  ? "border-[var(--accent)]"
                  : "border-[var(--border-subtle)]"
              }`}
            >
              <button
                type="button"
                onClick={() => onSelectDate(cell.date)}
                aria-label={`Open ${cell.date} in Day view`}
                className={`mb-1 inline-flex h-6 w-6 items-center justify-center self-start rounded-full text-xs font-medium hover:bg-[var(--bg-muted)] ${
                  isToday
                    ? "bg-[var(--accent)] text-[var(--accent-foreground)]"
                    : "text-[var(--text-primary)]"
                }`}
              >
                {cell.dayNumber}
              </button>

              <div className="flex-1 space-y-1">
                {dayEvents.map((ev) => (
                  <button
                    key={`${cell.date}-${ev.id}`}
                    type="button"
                    onClick={() => openEventModal({ mode: "edit", eventId: ev.id })}
                    className={`flex w-full items-center gap-1 rounded px-1.5 py-0.5 text-left text-[10px] hover:bg-[var(--bg-muted)] ${
                      ev.allDay
                        ? "bg-[var(--accent)]/12 font-medium text-[var(--text-primary)]"
                        : "bg-[var(--bg-muted)]/60 text-[var(--text-primary)]"
                    } ${ev.deletedAt ? "opacity-55" : ""}`}
                    style={
                      ev.color
                        ? { borderLeftWidth: "2px", borderLeftColor: ev.color }
                        : undefined
                    }
                  >
                    {ev.allDay ? (
                      <CalendarDays className="h-2.5 w-2.5 shrink-0 text-[var(--accent)]" />
                    ) : (
                      <Clock className="h-2.5 w-2.5 shrink-0 text-[var(--text-secondary)]" />
                    )}
                    <span className="truncate">
                      {!ev.allDay && ev.startAt
                        ? `${formatTimedEventStart(ev.startAt, timezone, timeFormat)} `
                        : ""}
                      {ev.title}
                    </span>
                  </button>
                ))}

                {dayTasks.map((task) => {
                  const isInteractive =
                    task.source === "manual" || task.source === "recurring";
                  const content = (
                    <>
                      {task.source === "recurring" ? (
                        <Repeat className="h-2.5 w-2.5 shrink-0 text-violet-500" />
                      ) : (
                        <CheckSquare className="h-2.5 w-2.5 shrink-0 text-[var(--text-secondary)]" />
                      )}
                      <span className="truncate">
                        {task.plannedStart ? `${task.plannedStart} ` : ""}
                        {task.title}
                      </span>
                    </>
                  );
                  const baseClass = `flex w-full items-center gap-1 rounded border border-dashed border-[var(--border-subtle)] px-1.5 py-0.5 text-left text-[10px] ${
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
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Calendar, ChevronLeft, ChevronRight, Plus, RefreshCw } from "lucide-react";
import { commands, type CalendarView } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { useManualRolloverTrigger } from "../rollover/useRolloverLifecycle";
import { useLogicalTodayQuery, useTasksQuery } from "../tasks/task-queries";
import { CalendarDayView } from "./CalendarDayView";
import { CalendarMonthView } from "./CalendarMonthView";
import { CalendarTaskModal } from "./CalendarTaskModal";
import { CalendarWeekView } from "./CalendarWeekView";
import {
  formatCalendarDayHeading,
  formatMonthHeading,
  formatWeekRangeHeading,
  getMonthGrid,
  getWeekRange,
  stepCalendarDate,
  stepCalendarMonth,
} from "./calendar-dates";
import { useCalendarEventsInRangeQuery } from "./calendar-queries";
import { EventFormModal } from "./EventFormModal";

const VIEW_LABELS: Record<CalendarView, string> = {
  day: "Day",
  week: "Week",
  month: "Month",
};

export function CalendarPage() {
  const openEventModal = useUiStore((s) => s.openCalendarEventModal);
  const openTaskModal = useUiStore((s) => s.openCalendarTaskModal);
  const {
    runRollover,
    isRunning: isLifecycleRunning,
    error: lifecycleError,
  } = useManualRolloverTrigger();

  useEffect(() => {
    void runRollover(false).catch(() => {});
  }, [runRollover]);

  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const {
    data: logicalToday,
    isLoading: isTodayLoading,
    error: todayError,
  } = useLogicalTodayQuery();

  const [selectedDateOverride, setSelectedDateOverride] = useState<string | null>(null);
  const [viewModeOverride, setViewModeOverride] = useState<CalendarView | null>(null);
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const selectedDate = selectedDateOverride ?? logicalToday ?? "";
  const activeView: CalendarView =
    viewModeOverride ?? settings?.defaultCalendarView ?? "week";
  const weekStartsOn = settings?.weekStartsOn ?? "monday";
  const timezone = settings?.timezone ?? "UTC";
  const timeFormat = settings?.timeFormat ?? "24h";

  const weekRange = selectedDate
    ? getWeekRange(selectedDate, weekStartsOn)
    : null;
  const monthGrid = selectedDate
    ? getMonthGrid(selectedDate, weekStartsOn)
    : null;

  const queryStartDate =
    activeView === "day"
      ? selectedDate
      : activeView === "week"
        ? (weekRange?.startDate ?? selectedDate)
        : (monthGrid?.gridStartDate ?? selectedDate);

  const queryEndDate =
    activeView === "day"
      ? selectedDate
      : activeView === "week"
        ? (weekRange?.endDate ?? selectedDate)
        : (monthGrid?.gridEndDate ?? selectedDate);

  const {
    data: events = [],
    isLoading: isEventsLoading,
    error: eventsError,
  } = useCalendarEventsInRangeQuery(
    queryStartDate || undefined,
    queryEndDate || undefined,
    includeDeleted,
  );

  const {
    data: scheduledTasks = [],
    isLoading: isTasksLoading,
    error: tasksError,
  } = useTasksQuery(
    queryStartDate && queryEndDate
      ? { scheduledDateFrom: queryStartDate, scheduledDateTo: queryEndDate }
      : {},
    Boolean(queryStartDate && queryEndDate),
  );

  if (isTodayLoading || !logicalToday) {
    return (
      <div className="mx-auto max-w-5xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Calendar…
      </div>
    );
  }

  const loadError = todayError ?? eventsError ?? tasksError;
  if (loadError) {
    return (
      <div
        role="alert"
        className="mx-auto max-w-5xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {getErrorMessage(loadError, "Failed to load Calendar.")}
      </div>
    );
  }

  const showCompleted = settings?.showCompletedTasks ?? true;
  const showCancelled = settings?.showCancelledTasks ?? false;
  const visibleTasks = scheduledTasks.filter((t) => {
    if (!showCompleted && t.status === "done") return false;
    if (!showCancelled && t.status === "cancelled") return false;
    return true;
  });

  const handleStepPeriod = (direction: -1 | 1) => {
    if (activeView === "day") {
      setSelectedDateOverride(stepCalendarDate(selectedDate, direction));
    } else if (activeView === "week") {
      setSelectedDateOverride(stepCalendarDate(selectedDate, direction * 7));
    } else {
      setSelectedDateOverride(stepCalendarMonth(selectedDate, direction));
    }
  };

  const handleOpenDayView = (dateStr: string) => {
    setSelectedDateOverride(dateStr);
    setViewModeOverride("day");
  };

  const headingSubtitle =
    activeView === "day"
      ? `${formatCalendarDayHeading(selectedDate)} · ${selectedDate}`
      : activeView === "week" && weekRange
        ? `${formatWeekRangeHeading(weekRange.startDate, weekRange.endDate)} (${weekRange.startDate} – ${weekRange.endDate})`
        : formatMonthHeading(selectedDate);

  const prevLabel =
    activeView === "day"
      ? "Previous day"
      : activeView === "week"
        ? "Previous week"
        : "Previous month";
  const nextLabel =
    activeView === "day"
      ? "Next day"
      : activeView === "week"
        ? "Next week"
        : "Next month";

  return (
    <section
      className={`mx-auto space-y-6 ${
        activeView === "day" ? "max-w-3xl" : "max-w-6xl"
      }`}
    >
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <Calendar className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Calendar</h1>
            <span className="rounded-full bg-[var(--bg-muted)] px-2.5 py-0.5 text-xs font-medium text-[var(--text-secondary)]">
              {VIEW_LABELS[activeView]}
            </span>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">{headingSubtitle}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div
            role="group"
            aria-label="Calendar view"
            className="inline-flex items-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5"
          >
            {(["day", "week", "month"] as const).map((view) => (
              <button
                key={view}
                type="button"
                aria-pressed={activeView === view}
                onClick={() => setViewModeOverride(view)}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                  activeView === view
                    ? "bg-[var(--accent)] text-[var(--accent-foreground)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                {VIEW_LABELS[view]}
              </button>
            ))}
          </div>

          <div className="inline-flex items-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
            <button
              type="button"
              aria-label={prevLabel}
              onClick={() => handleStepPeriod(-1)}
              className="px-2.5 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => setSelectedDateOverride(logicalToday)}
              className="border-x border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
            >
              Today
            </button>
            <button
              type="button"
              aria-label={nextLabel}
              onClick={() => handleStepPeriod(1)}
              className="px-2.5 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>

          <button
            type="button"
            disabled={isLifecycleRunning}
            onClick={() => void runRollover(true).catch(() => {})}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)] disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${isLifecycleRunning ? "animate-spin" : ""}`} />
            Refresh
          </button>

          <button
            type="button"
            onClick={() => openTaskModal({ mode: "create", defaultDate: selectedDate })}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
          >
            <Plus className="h-3.5 w-3.5" />
            New Task
          </button>

          <button
            type="button"
            onClick={() => openEventModal({ mode: "create", defaultDate: selectedDate })}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)]"
          >
            <Plus className="h-3.5 w-3.5" />
            New Event
          </button>
        </div>
      </header>

      <div className="flex items-center justify-end">
        <label className="inline-flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={includeDeleted}
            onChange={(e) => setIncludeDeleted(e.target.checked)}
          />
          <span>Show deleted events</span>
        </label>
      </div>

      {(lifecycleError || actionError) && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-xs text-red-700 dark:text-red-300"
        >
          {lifecycleError ?? actionError}
        </div>
      )}

      {isEventsLoading || isTasksLoading ? (
        <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
          Loading schedule…
        </div>
      ) : activeView === "day" ? (
        <CalendarDayView
          selectedDate={selectedDate}
          logicalToday={logicalToday}
          events={events}
          tasks={visibleTasks}
          timezone={timezone}
          timeFormat={timeFormat}
          onActionError={setActionError}
        />
      ) : activeView === "week" ? (
        <CalendarWeekView
          selectedDate={selectedDate}
          logicalToday={logicalToday}
          weekStartsOn={weekStartsOn}
          events={events}
          tasks={visibleTasks}
          timezone={timezone}
          timeFormat={timeFormat}
          onSelectDate={handleOpenDayView}
        />
      ) : (
        <CalendarMonthView
          selectedDate={selectedDate}
          logicalToday={logicalToday}
          weekStartsOn={weekStartsOn}
          events={events}
          tasks={visibleTasks}
          timezone={timezone}
          timeFormat={timeFormat}
          onSelectDate={handleOpenDayView}
        />
      )}

      <EventFormModal />
      <CalendarTaskModal />
    </section>
  );
}

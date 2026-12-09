import type { CalendarEvent, TimeFormat, WeekStart } from "../../lib/bindings";
import { utcIsoToConfiguredLocalInput } from "../timer/time-format";

const WEEKDAY_NAMES_SUN_FIRST = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;

function parseYmd(dateStr: string): { year: number; month: number; day: number } | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim());
  if (!match) return null;
  return {
    year: Number.parseInt(match[1], 10),
    month: Number.parseInt(match[2], 10),
    day: Number.parseInt(match[3], 10),
  };
}

function formatYmdUtc(d: Date): string {
  const yyyy = String(d.getUTCFullYear()).padStart(4, "0");
  const mm = String(d.getUTCMonth() + 1).padStart(2, "0");
  const dd = String(d.getUTCDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

export function getWeekStartDayIndex(weekStartsOn: WeekStart): number {
  switch (weekStartsOn) {
    case "sunday":
      return 0;
    case "monday":
      return 1;
    case "saturday":
      return 6;
  }
}

export function getOrderedWeekdayLabels(weekStartsOn: WeekStart): string[] {
  const start = getWeekStartDayIndex(weekStartsOn);
  return Array.from({ length: 7 }, (_, idx) => WEEKDAY_NAMES_SUN_FIRST[(start + idx) % 7]);
}

/** Pure `YYYY-MM-DD` calendar-day stepping (handles month/year/leap-year boundaries cleanly). */
export function stepCalendarDate(dateStr: string, deltaDays: number): string {
  const parts = parseYmd(dateStr);
  if (!parts) return dateStr;
  const d = new Date(Date.UTC(parts.year, parts.month - 1, parts.day + deltaDays));
  return formatYmdUtc(d);
}

/**
 * Steps a `YYYY-MM-DD` date by `deltaMonths` without day-of-month overflow
 * (e.g. `2024-01-31` + 1 month -> `2024-02-29`, `2026-01-31` + 1 month -> `2026-02-28`).
 */
export function stepCalendarMonth(dateStr: string, deltaMonths: number): string {
  const parts = parseYmd(dateStr);
  if (!parts) return dateStr;
  const zeroBasedMonth = parts.month - 1 + deltaMonths;
  const targetYear = parts.year + Math.floor(zeroBasedMonth / 12);
  const targetMonthIndex = ((zeroBasedMonth % 12) + 12) % 12;
  const daysInTargetMonth = new Date(Date.UTC(targetYear, targetMonthIndex + 1, 0)).getUTCDate();
  const clampedDay = Math.min(parts.day, daysInTargetMonth);
  return formatYmdUtc(new Date(Date.UTC(targetYear, targetMonthIndex, clampedDay)));
}

/** Computes the 7-day week containing `anchorDate` according to `weekStartsOn`. */
export function getWeekRange(
  anchorDate: string,
  weekStartsOn: WeekStart,
): { startDate: string; endDate: string; dates: string[] } {
  const parts = parseYmd(anchorDate);
  if (!parts) {
    return { startDate: anchorDate, endDate: anchorDate, dates: [anchorDate] };
  }
  const dt = new Date(Date.UTC(parts.year, parts.month - 1, parts.day));
  const dayOfWeek = dt.getUTCDay();
  const weekStartIndex = getWeekStartDayIndex(weekStartsOn);
  const offsetFromStart = (dayOfWeek - weekStartIndex + 7) % 7;
  const startDate = stepCalendarDate(anchorDate, -offsetFromStart);
  const dates = Array.from({ length: 7 }, (_, i) => stepCalendarDate(startDate, i));
  return {
    startDate,
    endDate: dates[6],
    dates,
  };
}

export interface MonthGridCell {
  date: string;
  dayNumber: number;
  inCurrentMonth: boolean;
}

/** Computes the complete 7-column calendar grid for the month of `anchorDate`, including adjacent-month padding cells. */
export function getMonthGrid(
  anchorDate: string,
  weekStartsOn: WeekStart,
): {
  monthStartDate: string;
  monthEndDate: string;
  gridStartDate: string;
  gridEndDate: string;
  cells: MonthGridCell[];
} {
  const parts = parseYmd(anchorDate);
  if (!parts) {
    return {
      monthStartDate: anchorDate,
      monthEndDate: anchorDate,
      gridStartDate: anchorDate,
      gridEndDate: anchorDate,
      cells: [],
    };
  }
  const monthStart = new Date(Date.UTC(parts.year, parts.month - 1, 1));
  const monthEnd = new Date(Date.UTC(parts.year, parts.month, 0));
  const monthStartDate = formatYmdUtc(monthStart);
  const monthEndDate = formatYmdUtc(monthEnd);

  const weekStartIndex = getWeekStartDayIndex(weekStartsOn);
  const leadingDays = (monthStart.getUTCDay() - weekStartIndex + 7) % 7;
  const totalMonthDays = monthEnd.getUTCDate();
  const totalCells = Math.ceil((leadingDays + totalMonthDays) / 7) * 7;

  const gridStartDate = stepCalendarDate(monthStartDate, -leadingDays);
  const cells: MonthGridCell[] = Array.from({ length: totalCells }, (_, idx) => {
    const cellDate = stepCalendarDate(gridStartDate, idx);
    const cellParts = parseYmd(cellDate)!;
    return {
      date: cellDate,
      dayNumber: cellParts.day,
      inCurrentMonth: cellParts.year === parts.year && cellParts.month === parts.month,
    };
  });

  return {
    monthStartDate,
    monthEndDate,
    gridStartDate,
    gridEndDate: cells[cells.length - 1]?.date ?? monthEndDate,
    cells,
  };
}

/** Returns true if `event` covers local calendar date `dateStr` in Morrow's configured `timeZone`. */
export function eventCoversLocalDate(
  event: CalendarEvent,
  dateStr: string,
  timeZone: string,
): boolean {
  if (event.allDay) {
    if (!event.startDate) return false;
    const endDate = event.endDate ?? event.startDate;
    return event.startDate <= dateStr && dateStr <= endDate;
  }

  if (!event.startAt || !event.endAt) return false;
  const startMs = Date.parse(event.startAt);
  const endMs = Date.parse(event.endAt);
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs)) return false;

  const startLocalDate = utcIsoToConfiguredLocalInput(event.startAt, timeZone).slice(0, 10);
  if (endMs <= startMs) {
    return startLocalDate === dateStr;
  }
  // Timed events are half-open [startAt, endAt), so ending at 00:00:00.000 local on day D does not cover day D.
  const lastCoveredIso = new Date(endMs - 1).toISOString();
  const endLocalDate = utcIsoToConfiguredLocalInput(lastCoveredIso, timeZone).slice(0, 10);
  return startLocalDate <= dateStr && dateStr <= endLocalDate;
}

/** Formats a `YYYY-MM-DD` date into a readable label in UTC calendar terms (no OS timezone shift). */
export function formatCalendarDayHeading(dateStr: string): string {
  const parts = parseYmd(dateStr);
  if (!parts) return dateStr;
  const dt = new Date(Date.UTC(parts.year, parts.month - 1, parts.day));
  return new Intl.DateTimeFormat("en-US", {
    timeZone: "UTC",
    weekday: "long",
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(dt);
}

/** Formats a week range heading (e.g. "Dec 28, 2026 – Jan 3, 2027"). */
export function formatWeekRangeHeading(startDate: string, endDate: string): string {
  const s = parseYmd(startDate);
  const e = parseYmd(endDate);
  if (!s || !e) return `${startDate} – ${endDate}`;
  const fmt = new Intl.DateTimeFormat("en-US", {
    timeZone: "UTC",
    month: "short",
    day: "numeric",
    year: "numeric",
  });
  return `${fmt.format(new Date(Date.UTC(s.year, s.month - 1, s.day)))} – ${fmt.format(
    new Date(Date.UTC(e.year, e.month - 1, e.day)),
  )}`;
}

/** Formats a month heading (e.g. "December 2026"). */
export function formatMonthHeading(dateStr: string): string {
  const parts = parseYmd(dateStr);
  if (!parts) return dateStr;
  const dt = new Date(Date.UTC(parts.year, parts.month - 1, 1));
  return new Intl.DateTimeFormat("en-US", {
    timeZone: "UTC",
    month: "long",
    year: "numeric",
  }).format(dt);
}

/** Formats a timed event's UTC interval in Morrow's configured timezone and time format. */
export function formatTimedEventRange(
  startAtIso: string,
  endAtIso: string,
  timeZone: string,
  timeFormat: TimeFormat,
): string {
  const startMs = Date.parse(startAtIso);
  const endMs = Date.parse(endAtIso);
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs)) {
    return `${startAtIso} – ${endAtIso}`;
  }

  const formatter = new Intl.DateTimeFormat("en-US", {
    timeZone,
    hour: "2-digit",
    minute: "2-digit",
    hour12: timeFormat === "12h",
  });

  const startLocalDate = utcIsoToConfiguredLocalInput(startAtIso, timeZone).slice(0, 10);
  const endLocalDate = utcIsoToConfiguredLocalInput(endAtIso, timeZone).slice(0, 10);
  const startTime = formatter.format(new Date(startMs));
  const endTime = formatter.format(new Date(endMs));

  if (startLocalDate === endLocalDate) {
    return `${startTime} – ${endTime}`;
  }
  return `${startLocalDate} ${startTime} – ${endLocalDate} ${endTime}`;
}

/** Formats just the start clock time of a timed event in Morrow's configured timezone and time format. */
export function formatTimedEventStart(
  startAtIso: string,
  timeZone: string,
  timeFormat: TimeFormat,
): string {
  const startMs = Date.parse(startAtIso);
  if (!Number.isFinite(startMs)) return "";
  return new Intl.DateTimeFormat("en-US", {
    timeZone,
    hour: "2-digit",
    minute: "2-digit",
    hour12: timeFormat === "12h",
  }).format(new Date(startMs));
}

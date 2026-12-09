import type { TimeFormat } from "../../lib/bindings";
import { utcIsoToConfiguredLocalInput } from "../timer/time-format";

/** Pure `YYYY-MM-DD` calendar-day stepping (handles month/year/leap-year boundaries cleanly). */
export function stepCalendarDate(dateStr: string, deltaDays: number): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim());
  if (!match) return dateStr;
  const year = Number.parseInt(match[1], 10);
  const month = Number.parseInt(match[2], 10);
  const day = Number.parseInt(match[3], 10);
  const ms = Date.UTC(year, month - 1, day + deltaDays);
  const d = new Date(ms);
  const yyyy = String(d.getUTCFullYear()).padStart(4, "0");
  const mm = String(d.getUTCMonth() + 1).padStart(2, "0");
  const dd = String(d.getUTCDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

/** Formats a `YYYY-MM-DD` date into a readable label in UTC calendar terms (no OS timezone shift). */
export function formatCalendarDayHeading(dateStr: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim());
  if (!match) return dateStr;
  const year = Number.parseInt(match[1], 10);
  const month = Number.parseInt(match[2], 10);
  const day = Number.parseInt(match[3], 10);
  const dt = new Date(Date.UTC(year, month - 1, day));
  return new Intl.DateTimeFormat("en-US", {
    timeZone: "UTC",
    weekday: "long",
    month: "short",
    day: "numeric",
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

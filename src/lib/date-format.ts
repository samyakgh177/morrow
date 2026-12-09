import { format, isValid, parseISO } from "date-fns";
import type { TimeFormat } from "./bindings";

export function formatDisplayDate(yyyyMmDd: string): string {
  const parsed = parseISO(yyyyMmDd);
  if (!isValid(parsed)) {
    return yyyyMmDd;
  }
  return format(parsed, "EEE, MMM d, yyyy");
}

export function formatWallClockTime(hhMm: string, timeFormat: TimeFormat): string {
  if (timeFormat === "24h") {
    return hhMm;
  }
  const [hourRaw, minuteRaw] = hhMm.split(":");
  const hour = Number.parseInt(hourRaw ?? "", 10);
  const minute = Number.parseInt(minuteRaw ?? "", 10);
  if (Number.isNaN(hour) || Number.isNaN(minute)) {
    return hhMm;
  }
  const suffix = hour >= 12 ? "PM" : "AM";
  const displayHour = hour % 12 === 0 ? 12 : hour % 12;
  return `${displayHour}:${String(minute).padStart(2, "0")} ${suffix}`;
}

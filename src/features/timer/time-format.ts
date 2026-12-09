/**
 * Pure display formatting and configured-timezone conversion helpers for Gate 3B.
 * Never persists timer state or relies on OS-local `Date` parsing for configured timezones.
 */

export interface LocalDateTimeParts {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  second: number;
  millisecond: number;
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function pad3(n: number): string {
  return String(n).padStart(3, "0");
}

function pad4(n: number): string {
  return String(n).padStart(4, "0");
}

/** Formats elapsed seconds as `HH:MM:SS`, clamping negatives to `00:00:00`. */
export function formatElapsedDuration(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  return `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}`;
}

/** Formats accumulated seconds concisely (e.g. `1h 20m`, `45m`, `30s`, `0m`). */
export function formatSummaryDuration(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  if (safe === 0) return "0m";
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  if (hours > 0) {
    return minutes > 0 ? `${hours}h ${minutes}m` : `${hours}h`;
  }
  if (minutes > 0) {
    return `${minutes}m`;
  }
  return `${seconds}s`;
}

/** Computes non-negative elapsed seconds between `startAtIso` and `nowMs`. */
export function computeElapsedSeconds(startAtIso: string, nowMs: number): number {
  const startMs = Date.parse(startAtIso);
  if (!Number.isFinite(startMs)) return 0;
  return Math.max(0, Math.floor((nowMs - startMs) / 1000));
}

function formatPartsInTimeZone(utcMs: number, timeZone: string): LocalDateTimeParts {
  const formatter = new Intl.DateTimeFormat("en-CA", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  });

  const parts = formatter.formatToParts(new Date(utcMs));
  const lookup = (type: string): number => {
    const found = parts.find((p) => p.type === type)?.value;
    return found ? Number.parseInt(found, 10) : 0;
  };

  // Some ICU builds emit `24` for midnight even with h23; normalize `24 -> 0` if ever seen.
  const rawHour = lookup("hour");
  return {
    year: lookup("year"),
    month: lookup("month"),
    day: lookup("day"),
    hour: rawHour === 24 ? 0 : rawHour,
    minute: lookup("minute"),
    second: lookup("second"),
    millisecond: ((utcMs % 1000) + 1000) % 1000,
  };
}

function partsEqual(a: LocalDateTimeParts, b: LocalDateTimeParts): boolean {
  return (
    a.year === b.year &&
    a.month === b.month &&
    a.day === b.day &&
    a.hour === b.hour &&
    a.minute === b.minute &&
    a.second === b.second &&
    a.millisecond === b.millisecond
  );
}

/**
 * Converts a canonical UTC ISO timestamp to a `datetime-local` value (`YYYY-MM-DDTHH:mm:ss.SSS`)
 * in Morrow's configured application `timeZone`, preserving millisecond precision.
 */
export function utcIsoToConfiguredLocalInput(utcIso: string, timeZone: string): string {
  const utcMs = Date.parse(utcIso);
  if (!Number.isFinite(utcMs)) return "";
  const p = formatPartsInTimeZone(utcMs, timeZone);
  return `${pad4(p.year)}-${pad2(p.month)}-${pad2(p.day)}T${pad2(p.hour)}:${pad2(p.minute)}:${pad2(p.second)}.${pad3(p.millisecond)}`;
}

/** Formats a UTC ISO timestamp for human display in Morrow's configured `timeZone`. */
export function formatTimestampInTimeZone(utcIso: string, timeZone: string): string {
  const utcMs = Date.parse(utcIso);
  if (!Number.isFinite(utcMs)) return utcIso;
  const p = formatPartsInTimeZone(utcMs, timeZone);
  return `${pad4(p.year)}-${pad2(p.month)}-${pad2(p.day)} ${pad2(p.hour)}:${pad2(p.minute)}:${pad2(p.second)}`;
}

export function parseLocalDateTimeInput(raw: string): LocalDateTimeParts | null {
  const trimmed = raw.trim();
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,3}))?)?$/.exec(
    trimmed,
  );
  if (!match) return null;

  const year = Number.parseInt(match[1], 10);
  const month = Number.parseInt(match[2], 10);
  const day = Number.parseInt(match[3], 10);
  const hour = Number.parseInt(match[4], 10);
  const minute = Number.parseInt(match[5], 10);
  const second = match[6] ? Number.parseInt(match[6], 10) : 0;
  const msStr = match[7] ? match[7].padEnd(3, "0") : "000";
  const millisecond = Number.parseInt(msStr, 10);

  if (
    month < 1 ||
    month > 12 ||
    day < 1 ||
    day > 31 ||
    hour > 23 ||
    minute > 59 ||
    second > 59 ||
    millisecond > 999
  ) {
    return null;
  }

  // Validate calendar day (e.g. reject Feb 30).
  const check = new Date(Date.UTC(year, month - 1, day, hour, minute, second, millisecond));
  if (
    check.getUTCFullYear() !== year ||
    check.getUTCMonth() !== month - 1 ||
    check.getUTCDate() !== day
  ) {
    return null;
  }

  return { year, month, day, hour, minute, second, millisecond };
}

/**
 * Converts a `datetime-local` string interpreted in Morrow's configured `timeZone`
 * into a canonical UTC millisecond ISO string (`YYYY-MM-DDTHH:mm:ss.SSSZ`).
 *
 * Uses broad 15-minute candidate probing across `[approxUtcMs - 15h, approxUtcMs + 15h]`
 * so non-whole-hour offsets and DST shifts (e.g. 30-min `Australia/Lord_Howe`) are resolved accurately.
 * - Rejects nonexistent DST spring-forward gap times with a descriptive error.
 * - Selects the earliest UTC instant for ambiguous DST fall-back fold times.
 */
export function configuredLocalInputToUtcIso(
  localInput: string,
  timeZone: string,
): { ok: true; utcIso: string } | { ok: false; error: string } {
  const target = parseLocalDateTimeInput(localInput);
  if (!target) {
    return { ok: false, error: "Enter a valid date and time." };
  }

  const approxUtcMs = Date.UTC(
    target.year,
    target.month - 1,
    target.day,
    target.hour,
    target.minute,
    target.second,
    target.millisecond,
  );

  const stepMs = 15 * 60 * 1000;
  const spanMs = 15 * 60 * 60 * 1000;
  const candidates = new Set<number>();

  for (let delta = -spanMs; delta <= spanMs; delta += stepMs) {
    const probeMs = approxUtcMs + delta;
    const probeParts = formatPartsInTimeZone(probeMs, timeZone);
    const probeLocalAsUtcMs = Date.UTC(
      probeParts.year,
      probeParts.month - 1,
      probeParts.day,
      probeParts.hour,
      probeParts.minute,
      probeParts.second,
      probeParts.millisecond,
    );
    const observedOffsetMs = probeLocalAsUtcMs - probeMs;
    candidates.add(approxUtcMs - observedOffsetMs);
  }

  const exactMatches: number[] = [];
  for (const candidateMs of candidates) {
    const formatted = formatPartsInTimeZone(candidateMs, timeZone);
    if (partsEqual(formatted, target)) {
      exactMatches.push(candidateMs);
    }
  }

  if (exactMatches.length === 0) {
    return {
      ok: false,
      error: `Selected time does not exist in ${timeZone} due to a daylight-saving time transition.`,
    };
  }

  const earliestUtcMs = Math.min(...exactMatches);
  return { ok: true, utcIso: new Date(earliestUtcMs).toISOString() };
}

/** Returns `YYYY-MM-DD` for `nowMs` in Morrow's configured `timeZone`. */
export function configuredDateInputForInstant(nowMs: number, timeZone: string): string {
  const p = formatPartsInTimeZone(nowMs, timeZone);
  return `${pad4(p.year)}-${pad2(p.month)}-${pad2(p.day)}`;
}

/** Splits a `YYYY-MM-DDTHH:mm:ss.SSS` string into `{ date, time }` for Date + Time inputs. */
export function splitConfiguredLocalInput(localInput: string): { date: string; time: string } {
  const [date = "", time = ""] = localInput.split("T");
  return { date, time };
}

/** Advances a `YYYY-MM-DD` calendar date by 1 day using pure calendar math. */
export function nextCalendarDate(dateStr: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim());
  if (!match) return dateStr;
  const y = Number.parseInt(match[1], 10);
  const m = Number.parseInt(match[2], 10);
  const d = Number.parseInt(match[3], 10);
  const next = new Date(Date.UTC(y, m - 1, d + 1));
  return `${pad4(next.getUTCFullYear())}-${pad2(next.getUTCMonth() + 1)}-${pad2(next.getUTCDate())}`;
}

function parseTimeClockMs(raw: string): {
  hour: number;
  minute: number;
  second: number;
  millisecond: number;
  hasSeconds: boolean;
  hasMs: boolean;
  clockMs: number;
} | null {
  const match = /^(\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,3}))?)?$/.exec(raw.trim());
  if (!match) return null;
  const hour = Number.parseInt(match[1], 10);
  const minute = Number.parseInt(match[2], 10);
  const second = match[3] ? Number.parseInt(match[3], 10) : 0;
  const millisecond = match[4] ? Number.parseInt(match[4].padEnd(3, "0"), 10) : 0;
  if (hour > 23 || minute > 59 || second > 59 || millisecond > 999) return null;
  const clockMs = ((hour * 60 + minute) * 60 + second) * 1000 + millisecond;
  return {
    hour,
    minute,
    second,
    millisecond,
    hasSeconds: Boolean(match[3]),
    hasMs: Boolean(match[4]),
    clockMs,
  };
}

/** Adds `minutesToAdd` to a `HH:mm(:ss.SSS)` time string, wrapping past midnight. */
export function addMinutesToTimeString(
  timeStr: string,
  minutesToAdd: number,
): { time: string; crossesMidnight: boolean } | null {
  const parsed = parseTimeClockMs(timeStr);
  if (!parsed) return null;
  const totalMinutes = parsed.hour * 60 + parsed.minute + minutesToAdd;
  const crossesMidnight = totalMinutes >= 1440;
  const wrapped = ((totalMinutes % 1440) + 1440) % 1440;
  const nextHour = Math.floor(wrapped / 60);
  const nextMinute = wrapped % 60;
  let formatted = `${pad2(nextHour)}:${pad2(nextMinute)}`;
  if (parsed.hasSeconds) {
    formatted += `:${pad2(parsed.second)}`;
    if (parsed.hasMs) {
      formatted += `.${pad3(parsed.millisecond)}`;
    }
  }
  return { time: formatted, crossesMidnight };
}

/**
 * Resolves a shared `date` + `startTime` + `endTime` interval in Morrow's configured `timeZone`.
 * Automatically rolls `endDate` to `nextCalendarDate(date)` when `endTime < startTime` (crossing midnight).
 */
export function resolveConfiguredDateAndTimeRange({
  date,
  startTime,
  endTime,
  timeZone,
}: {
  date: string;
  startTime: string;
  endTime: string;
  timeZone: string;
}):
  | {
      ok: true;
      startUtcIso: string;
      endUtcIso: string;
      endDate: string;
      crossesMidnight: boolean;
      durationSeconds: number;
    }
  | { ok: false; error: string } {
  if (!date.trim() || !startTime.trim() || !endTime.trim()) {
    return { ok: false, error: "Select a date, start time, and end time." };
  }

  const parsedStartClock = parseTimeClockMs(startTime);
  const parsedEndClock = parseTimeClockMs(endTime);
  if (!parsedStartClock || !parsedEndClock) {
    return { ok: false, error: "Enter valid start and end times." };
  }

  const crossesMidnight = parsedEndClock.clockMs < parsedStartClock.clockMs;
  const endDate = crossesMidnight ? nextCalendarDate(date) : date;

  const startResult = configuredLocalInputToUtcIso(`${date}T${startTime}`, timeZone);
  if (!startResult.ok) return startResult;

  const endResult = configuredLocalInputToUtcIso(`${endDate}T${endTime}`, timeZone);
  if (!endResult.ok) return endResult;

  const startMs = Date.parse(startResult.utcIso);
  const endMs = Date.parse(endResult.utcIso);
  const durationSeconds = Math.floor((endMs - startMs) / 1000);

  if (endMs <= startMs || durationSeconds < 1) {
    return { ok: false, error: "Manual time entries must be at least 1 second long." };
  }

  return {
    ok: true,
    startUtcIso: startResult.utcIso,
    endUtcIso: endResult.utcIso,
    endDate,
    crossesMidnight,
    durationSeconds,
  };
}

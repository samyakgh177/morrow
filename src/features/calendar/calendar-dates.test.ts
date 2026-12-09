import { describe, expect, it } from "vitest";
import type { CalendarEvent } from "../../lib/bindings";
import {
  eventCoversLocalDate,
  getMonthGrid,
  getOrderedWeekdayLabels,
  getWeekRange,
  stepCalendarDate,
  stepCalendarMonth,
} from "./calendar-dates";

function makeEvent(overrides: Partial<CalendarEvent> = {}): CalendarEvent {
  return {
    id: "evt-1",
    title: "Event",
    description: null,
    allDay: false,
    startAt: null,
    endAt: null,
    startDate: null,
    endDate: null,
    location: null,
    color: null,
    reminderMinutes: null,
    areaId: null,
    projectId: null,
    goalId: null,
    createdAt: "2026-12-09T00:00:00.000Z",
    updatedAt: "2026-12-09T00:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

describe("calendar-dates utilities", () => {
  it("computes week ranges and weekday order for monday, sunday, and saturday starts", () => {
    // 2026-12-09 is Wednesday
    const mon = getWeekRange("2026-12-09", "monday");
    expect(mon.startDate).toBe("2026-12-07");
    expect(mon.endDate).toBe("2026-12-13");
    expect(mon.dates).toHaveLength(7);
    expect(getOrderedWeekdayLabels("monday")).toEqual([
      "Mon",
      "Tue",
      "Wed",
      "Thu",
      "Fri",
      "Sat",
      "Sun",
    ]);

    const sun = getWeekRange("2026-12-09", "sunday");
    expect(sun.startDate).toBe("2026-12-06");
    expect(sun.endDate).toBe("2026-12-12");
    expect(getOrderedWeekdayLabels("sunday")[0]).toBe("Sun");

    const sat = getWeekRange("2026-12-09", "saturday");
    expect(sat.startDate).toBe("2026-12-05");
    expect(sat.endDate).toBe("2026-12-11");
    expect(getOrderedWeekdayLabels("saturday")[0]).toBe("Sat");
  });

  it("steps weeks across month and year boundaries by exactly 7 days", () => {
    expect(stepCalendarDate("2026-12-28", 7)).toBe("2027-01-04");
    expect(stepCalendarDate("2027-01-04", -7)).toBe("2026-12-28");
  });

  it("steps months across year boundaries and clamps month-end dates without overflow", () => {
    expect(stepCalendarMonth("2026-12-15", 1)).toBe("2027-01-15");
    expect(stepCalendarMonth("2027-01-15", -1)).toBe("2026-12-15");
    // Leap year Feb 29 vs non-leap Feb 28
    expect(stepCalendarMonth("2024-01-31", 1)).toBe("2024-02-29");
    expect(stepCalendarMonth("2026-01-31", 1)).toBe("2026-02-28");
    expect(stepCalendarMonth("2026-03-31", -1)).toBe("2026-02-28");
  });

  it("generates complete month grids with adjacent-month dates and leap-year February", () => {
    // Leap year February 2024 (starts on Thursday)
    const feb2024 = getMonthGrid("2024-02-15", "monday");
    expect(feb2024.monthStartDate).toBe("2024-02-01");
    expect(feb2024.monthEndDate).toBe("2024-02-29");
    expect(feb2024.gridStartDate).toBe("2024-01-29");
    expect(feb2024.gridEndDate).toBe("2024-03-03");
    expect(feb2024.cells).toHaveLength(35);
    expect(feb2024.cells[0].inCurrentMonth).toBe(false);
    expect(feb2024.cells.some((c) => c.date === "2024-02-29" && c.inCurrentMonth)).toBe(true);

    // December 2026 (starts on Tuesday, ends on Thursday)
    const dec2026 = getMonthGrid("2026-12-09", "sunday");
    expect(dec2026.gridStartDate).toBe("2026-11-29");
    expect(dec2026.gridEndDate).toBe("2027-01-02");
    expect(dec2026.cells).toHaveLength(35);
  });

  it("evaluates inclusive all-day spans and half-open timed midnight crossings in configured timezone", () => {
    const multiAllDay = makeEvent({
      allDay: true,
      startDate: "2026-12-30",
      endDate: "2027-01-01",
    });
    expect(eventCoversLocalDate(multiAllDay, "2026-12-29", "America/New_York")).toBe(false);
    expect(eventCoversLocalDate(multiAllDay, "2026-12-30", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(multiAllDay, "2026-12-31", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(multiAllDay, "2027-01-01", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(multiAllDay, "2027-01-02", "America/New_York")).toBe(false);

    // 2026-12-31 23:00 EST -> 2027-01-01 01:00 EST (crosses midnight in New York)
    const midnightCrossing = makeEvent({
      allDay: false,
      startAt: "2027-01-01T04:00:00.000Z",
      endAt: "2027-01-01T06:00:00.000Z",
    });
    expect(eventCoversLocalDate(midnightCrossing, "2026-12-31", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(midnightCrossing, "2027-01-01", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(midnightCrossing, "2027-01-02", "America/New_York")).toBe(false);

    // Half-open [start, end) ending exactly at 2027-01-01 00:00:00 EST does NOT cover 2027-01-01
    const exactMidnightEnd = makeEvent({
      allDay: false,
      startAt: "2027-01-01T03:00:00.000Z", // 22:00 EST Dec 31
      endAt: "2027-01-01T05:00:00.000Z", // 00:00 EST Jan 1
    });
    expect(eventCoversLocalDate(exactMidnightEnd, "2026-12-31", "America/New_York")).toBe(true);
    expect(eventCoversLocalDate(exactMidnightEnd, "2027-01-01", "America/New_York")).toBe(false);
  });
});

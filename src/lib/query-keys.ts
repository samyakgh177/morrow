import type { DataDomain } from "./bindings";

export const queryKeys = {
  settings: ["settings"] as const,
  logicalToday: ["logicalToday"] as const,
  tasks: ["tasks"] as const,
  pendingRollover: ["tasks", "pendingRollover"] as const,
  recurrence: ["recurrence"] as const,
  pendingMissedPrompts: ["recurrence", "pendingMissed"] as const,
  timer: ["timer"] as const,
  activeTimer: ["timer", "active"] as const,
  taskTimeSummary: (taskId: string) => ["timer", "task", taskId] as const,
  inbox: ["inbox"] as const,
  inboxActivity: (id: string) => ["inbox", "activity", id] as const,
  notes: ["notes"] as const,
  noteActivity: (id: string) => ["notes", "activity", id] as const,
  calendar: ["calendar"] as const,
  calendarRange: (startDate: string, endDate: string, includeDeleted = false) =>
    ["calendar", "range", startDate, endDate, includeDeleted] as const,
  calendarActivity: (id: string) => ["calendar", "activity", id] as const,
  habits: ["habits"] as const,
  habitsWithProgress: ["habits", "withProgress"] as const,
  habitsForDate: (date: string) => ["habits", "forDate", date] as const,
  habitProgress: (habitId: string) => ["habits", "progress", habitId] as const,
  habitLogs: (
    habitId: string,
    dateFrom?: string,
    dateTo?: string,
    includeDeleted = false,
  ) => ["habits", "logs", habitId, dateFrom ?? "", dateTo ?? "", includeDeleted] as const,
  habitActivity: (habitId: string) => ["habits", "activity", habitId] as const,
};

export function queryRootsForDomain(domain: DataDomain): readonly (readonly string[])[] {
  switch (domain) {
    case "settings":
      return [queryKeys.settings, queryKeys.logicalToday];
    case "tasks":
      return [queryKeys.tasks];
    case "inbox":
      return [queryKeys.inbox];
    case "notes":
      return [queryKeys.notes];
    case "recurrence":
      return [queryKeys.recurrence];
    case "timer":
      return [queryKeys.timer];
    case "calendar":
      return [queryKeys.calendar];
    case "habits":
      return [queryKeys.habits];
    default:
      return [[domain]];
  }
}

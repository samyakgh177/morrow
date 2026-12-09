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
    default:
      return [[domain]];
  }
}

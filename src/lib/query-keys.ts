import type { DataDomain } from "./bindings";

export const queryKeys = {
  settings: ["settings"] as const,
  logicalToday: ["settings", "logicalToday"] as const,
  tasksRoot: ["tasks"] as const,
  allTasks: ["tasks", "list", "all"] as const,
  rolloverPending: ["tasks", "rollover", "pending"] as const,
};

export function queryRootsForDomain(domain: DataDomain): readonly (readonly string[])[] {
  switch (domain) {
    case "settings":
      return [queryKeys.settings];
    case "tasks":
      return [queryKeys.tasksRoot];
    default:
      return [[domain]];
  }
}

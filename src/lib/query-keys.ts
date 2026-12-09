import type { DataDomain } from "./bindings";

export const queryKeys = {
  settings: ["settings"] as const,
  logicalToday: ["logicalToday"] as const,
  tasks: ["tasks"] as const,
  pendingRollover: ["tasks", "pendingRollover"] as const,
};

export function queryRootsForDomain(domain: DataDomain): readonly (readonly string[])[] {
  switch (domain) {
    case "settings":
      return [queryKeys.settings, queryKeys.logicalToday];
    case "tasks":
      return [queryKeys.tasks];
    default:
      return [[domain]];
  }
}

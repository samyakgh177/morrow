import type { DataDomain } from "./bindings";

export const queryKeys = {
  settings: ["settings"] as const,
};

export function queryRootsForDomain(domain: DataDomain): readonly (readonly string[])[] {
  switch (domain) {
    case "settings":
      return [queryKeys.settings];
    default:
      return [[domain]];
  }
}

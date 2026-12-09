import { useQuery } from "@tanstack/react-query";
import { commands, type HistoryFilter } from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useHistoryEntriesQuery(filter: HistoryFilter, enabled = true) {
  return useQuery({
    queryKey: [...queryKeys.history, filter],
    enabled,
    queryFn: () => commands.listHistoryEntries(filter),
  });
}

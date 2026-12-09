import { useQuery } from "@tanstack/react-query";
import { commands } from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

/**
 * Shared read queries for Today and Upcoming views (strictly read-only).
 */
export function useWorkspaceData() {
  const settingsQuery = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const logicalTodayQuery = useQuery({
    queryKey: queryKeys.logicalToday,
    queryFn: () => commands.getLogicalToday(),
  });

  const tasksQuery = useQuery({
    queryKey: queryKeys.allTasks,
    queryFn: () => commands.listTasks({}),
  });

  const pendingRolloverQuery = useQuery({
    queryKey: queryKeys.rolloverPending,
    queryFn: () => commands.listPendingRolloverTasks(),
  });

  return {
    settingsQuery,
    logicalTodayQuery,
    tasksQuery,
    pendingRolloverQuery,
  };
}

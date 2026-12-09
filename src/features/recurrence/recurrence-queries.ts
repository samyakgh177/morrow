import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ActiveTimerView_Serialize,
  type CreateRecurringTaskInput_Deserialize,
  type RecurringTaskStatus,
  type TaskExecution,
  type TaskStatus,
  type UpdateRecurringOccurrenceInput_Deserialize,
  type UpdateRecurringSeriesInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useRecurringSeriesListQuery(
  includeDeleted = false,
  statusFilter: RecurringTaskStatus | null = null,
) {
  return useQuery({
    queryKey: [...queryKeys.recurrence, "list", { includeDeleted, statusFilter }],
    queryFn: () => commands.listRecurringSeries(includeDeleted, statusFilter),
  });
}

export function useRecurringSeriesQuery(recurringTaskId: string | null) {
  return useQuery({
    queryKey: recurringTaskId
      ? [...queryKeys.recurrence, "detail", recurringTaskId]
      : ["recurrence", "detail", "none"],
    queryFn: () => commands.getRecurringSeries(recurringTaskId!),
    enabled: recurringTaskId !== null,
  });
}

export function usePendingMissedPromptsQuery() {
  return useQuery<TaskExecution[]>({
    queryKey: queryKeys.pendingMissedPrompts,
    queryFn: async () => {
      const result = await commands.evaluateRecurrence();
      return result.pendingMissedPrompts;
    },
  });
}

export function useCreateRecurringTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateRecurringTaskInput_Deserialize) =>
      commands.createRecurringTask(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useUpdateRecurringSeriesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateRecurringSeriesInput_Deserialize) =>
      commands.updateRecurringSeries(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useUpdateRecurringOccurrenceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateRecurringOccurrenceInput_Deserialize) =>
      commands.updateRecurringOccurrence(input),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useSetRecurringOccurrenceStatusMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ occurrenceId, status }: { occurrenceId: string; status: TaskStatus }) =>
      commands.setRecurringOccurrenceStatus(occurrenceId, status),
    onSuccess: async (outcome) => {
      const invalidations = [
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
      ];
      if (outcome.stoppedActiveTimer) {
        invalidations.push(queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }));
      }
      await Promise.all(invalidations);

      // Refresh pending missed prompts if we were at the 100-item batch cap so next items surface.
      const prevPrompts =
        queryClient.getQueryData<TaskExecution[]>(queryKeys.pendingMissedPrompts) ?? [];
      if (prevPrompts.length >= 100) {
        const evalRes = await commands.evaluateRecurrence();
        queryClient.setQueryData(queryKeys.pendingMissedPrompts, evalRes.pendingMissedPrompts);
      }
    },
  });
}

export function useDeleteRecurringOccurrenceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (occurrenceId: string) => commands.deleteRecurringOccurrence(occurrenceId),
    onSuccess: async (_res, occurrenceId) => {
      const activeTimer = queryClient.getQueryData<ActiveTimerView_Serialize | null>(
        queryKeys.activeTimer,
      );
      const invalidations = [
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
      ];
      if (activeTimer?.timeLog.taskExecutionId === occurrenceId) {
        invalidations.push(queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }));
      }
      await Promise.all(invalidations);
    },
  });
}

export function usePauseSeriesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (recurringTaskId: string) => commands.pauseRecurringSeries(recurringTaskId),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] });
    },
  });
}

export function useResumeSeriesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (recurringTaskId: string) => commands.resumeRecurringSeries(recurringTaskId),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useEndSeriesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (recurringTaskId: string) => commands.endRecurringSeries(recurringTaskId),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useDeleteSeriesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (recurringTaskId: string) => commands.deleteRecurringSeries(recurringTaskId),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.recurrence] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

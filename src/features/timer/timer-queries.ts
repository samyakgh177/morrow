import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateManualTimeLogInput_Deserialize,
  type UpdateManualTimeLogInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useActiveTimerQuery() {
  return useQuery({
    queryKey: queryKeys.activeTimer,
    queryFn: () => commands.getActiveTimer(),
  });
}

export function useTaskTimeSummaryQuery(taskId: string | null) {
  return useQuery({
    queryKey: taskId ? queryKeys.taskTimeSummary(taskId) : ["timer", "task", "none"],
    queryFn: () => {
      if (!taskId) {
        throw new Error("Task ID is required.");
      }
      return commands.getTaskTimeSummary(taskId);
    },
    enabled: taskId !== null,
  });
}

export function useStartTimerMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      taskExecutionId,
      note = null,
    }: {
      taskExecutionId: string;
      note?: string | null;
    }) => commands.startTimer(taskExecutionId, note),
    onSuccess: async (outcome) => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
      if (outcome.taskStatusChanged) {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
      }
    },
  });
}

export function useStopActiveTimerMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (note: string | null = null) => commands.stopActiveTimer(note),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
    },
  });
}

export function useSwitchTimerMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      targetTaskExecutionId,
      noteForStopped = null,
    }: {
      targetTaskExecutionId: string;
      noteForStopped?: string | null;
    }) => commands.switchTimer(targetTaskExecutionId, noteForStopped),
    onSuccess: async (outcome) => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
      if (outcome.taskStatusChanged) {
        await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
      }
    },
  });
}

export function useCreateManualTimeLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateManualTimeLogInput_Deserialize) =>
      commands.createManualTimeLog(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
    },
  });
}

export function useUpdateManualTimeLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateManualTimeLogInput_Deserialize) =>
      commands.updateManualTimeLog(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
    },
  });
}

export function useDeleteManualTimeLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteManualTimeLog(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] });
    },
  });
}

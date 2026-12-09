import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateTaskInput_Deserialize,
  type RescheduleTaskInput_Deserialize,
  type TaskFilter_Deserialize,
  type TaskStatus,
  type UpdateTaskInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useLogicalTodayQuery() {
  return useQuery({
    queryKey: queryKeys.logicalToday,
    queryFn: () => commands.getLogicalToday(),
  });
}

export function useTasksQuery(filter: TaskFilter_Deserialize = {}, enabled = true) {
  return useQuery({
    queryKey: [...queryKeys.tasks, filter],
    enabled,
    queryFn: () => commands.listTasks(filter),
  });
}

export function usePendingRolloverQuery() {
  return useQuery({
    queryKey: queryKeys.pendingRollover,
    queryFn: () => commands.listPendingRolloverTasks(),
  });
}

export function useCreateTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateTaskInput_Deserialize) => commands.createTask(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    },
  });
}

export function useSetTaskStatusMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, status }: { id: string; status: TaskStatus }) =>
      commands.setTaskStatus(id, status),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }),
      ]);
    },
  });
}

export function useUpdateTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateTaskInput_Deserialize) => commands.updateTask(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    },
  });
}

export function useRescheduleTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: RescheduleTaskInput_Deserialize) => commands.rescheduleTask(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    },
  });
}

export function useDeleteTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.deleteTask(id),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.timer] }),
      ]);
    },
  });
}

export function useConfirmRolloverMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (taskIds: string[]) => commands.confirmTaskRollover(taskIds),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    },
  });
}

export function useDismissRolloverMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (taskIds: string[]) => commands.dismissTaskRollover(taskIds),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] });
    },
  });
}

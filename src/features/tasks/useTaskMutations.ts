import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateTaskInput_Deserialize,
  type RescheduleTaskInput_Deserialize,
  type TaskStatus,
  type UpdateTaskInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

/**
 * Shared TanStack Query mutations for manual task operations and rollover resolution.
 * All mutations invalidate `queryKeys.tasksRoot` so Today, Upcoming, and Pending Prompts
 * stay synchronized immediately in both native Tauri and mocked test environments.
 */
export function useTaskMutations() {
  const queryClient = useQueryClient();

  const invalidateTasks = () => {
    void queryClient.invalidateQueries({ queryKey: [...queryKeys.tasksRoot] });
  };

  const createTask = useMutation({
    mutationFn: (input: CreateTaskInput_Deserialize) => commands.createTask(input),
    onSuccess: invalidateTasks,
  });

  const updateTask = useMutation({
    mutationFn: (input: UpdateTaskInput_Deserialize) => commands.updateTask(input),
    onSuccess: invalidateTasks,
  });

  const setTaskStatus = useMutation({
    mutationFn: ({ id, status }: { id: string; status: TaskStatus }) =>
      commands.setTaskStatus(id, status),
    onSuccess: invalidateTasks,
  });

  const rescheduleTask = useMutation({
    mutationFn: (input: RescheduleTaskInput_Deserialize) => commands.rescheduleTask(input),
    onSuccess: invalidateTasks,
  });

  const deleteTask = useMutation({
    mutationFn: (id: string) => commands.deleteTask(id),
    onSuccess: invalidateTasks,
  });

  const duplicateTask = useMutation({
    mutationFn: (id: string) => commands.duplicateTask(id),
    onSuccess: invalidateTasks,
  });

  const reorderTasks = useMutation({
    mutationFn: (taskIds: string[]) => commands.reorderTasks(taskIds),
    onSuccess: invalidateTasks,
  });

  const confirmRollover = useMutation({
    mutationFn: (taskIds: string[]) => commands.confirmTaskRollover(taskIds),
    onSuccess: invalidateTasks,
  });

  const dismissRollover = useMutation({
    mutationFn: (taskIds: string[]) => commands.dismissTaskRollover(taskIds),
    onSuccess: invalidateTasks,
  });

  return {
    createTask,
    updateTask,
    setTaskStatus,
    rescheduleTask,
    deleteTask,
    duplicateTask,
    reorderTasks,
    confirmRollover,
    dismissRollover,
  };
}

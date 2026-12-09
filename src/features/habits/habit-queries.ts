import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateHabitInput_Deserialize,
  type HabitFilter,
  type HabitLogFilter,
  type LogHabitInput,
  type UpdateHabitInput_Deserialize,
  type UpdateHabitLogInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useHabitsQuery(filter: HabitFilter = {}) {
  return useQuery({
    queryKey: [...queryKeys.habits, filter],
    queryFn: () => commands.listHabits(filter),
  });
}

export function useHabitsWithProgressQuery(filter: HabitFilter = {}) {
  return useQuery({
    queryKey: [...queryKeys.habitsWithProgress, filter],
    queryFn: () => commands.listHabitsWithProgress(filter),
  });
}

export function useHabitsForDateQuery(date: string | undefined) {
  return useQuery({
    queryKey: queryKeys.habitsForDate(date ?? ""),
    enabled: Boolean(date),
    queryFn: () => commands.listHabitsForDate(date!),
  });
}

export function useHabitProgressQuery(habitId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.habitProgress(habitId ?? ""),
    enabled: Boolean(habitId),
    queryFn: () => commands.getHabitProgress(habitId!),
  });
}

export function useHabitLogsQuery(filter: HabitLogFilter, enabled = true) {
  return useQuery({
    queryKey: queryKeys.habitLogs(
      filter.habitId,
      filter.dateFrom ?? undefined,
      filter.dateTo ?? undefined,
      filter.includeDeleted ?? false,
    ),
    enabled: enabled && Boolean(filter.habitId),
    queryFn: () => commands.listHabitLogs(filter),
  });
}

export function useHabitActivityQuery(habitId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.habitActivity(habitId ?? ""),
    enabled: Boolean(habitId),
    queryFn: () => commands.listHabitActivity(habitId!),
  });
}

export function useCreateHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateHabitInput_Deserialize) => commands.createHabit(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useUpdateHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateHabitInput_Deserialize) => commands.updateHabit(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function usePauseHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.pauseHabit(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useResumeHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.resumeHabit(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useArchiveHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.archiveHabit(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useDeleteHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteHabit(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useRestoreHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreHabit(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useLogHabitMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: LogHabitInput) => commands.logHabit(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useUpdateHabitLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateHabitLogInput_Deserialize) => commands.updateHabitLog(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useDeleteHabitLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteHabitLog(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

export function useRestoreHabitLogMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreHabitLog(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.habits] });
    },
  });
}

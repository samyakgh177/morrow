import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateCalendarEventInput_Deserialize,
  type UpdateCalendarEventInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useCalendarEventsInRangeQuery(
  rangeStartDate: string | undefined,
  rangeEndDate: string | undefined,
  includeDeleted = false,
) {
  return useQuery({
    queryKey: queryKeys.calendarRange(
      rangeStartDate ?? "",
      rangeEndDate ?? "",
      includeDeleted,
    ),
    enabled: Boolean(rangeStartDate && rangeEndDate),
    queryFn: () =>
      commands.listCalendarEventsInRange({
        rangeStartDate: rangeStartDate!,
        rangeEndDate: rangeEndDate!,
        includeDeleted,
      }),
  });
}

export function useCalendarEventQuery(id: string | undefined) {
  return useQuery({
    queryKey: [...queryKeys.calendar, "detail", id ?? ""],
    enabled: Boolean(id),
    queryFn: () => commands.getCalendarEvent(id!),
  });
}

export function useCalendarEventActivityQuery(eventId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.calendarActivity(eventId ?? ""),
    enabled: Boolean(eventId),
    queryFn: () => commands.listCalendarEventActivity(eventId!),
  });
}

export function useCreateCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateCalendarEventInput_Deserialize) =>
      commands.createCalendarEvent(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.calendar] });
    },
  });
}

export function useUpdateCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateCalendarEventInput_Deserialize) =>
      commands.updateCalendarEvent(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.calendar] });
    },
  });
}

export function useDeleteCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteCalendarEvent(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.calendar] });
    },
  });
}

export function useRestoreCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.restoreCalendarEvent(id, expectedVersion),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.calendar] });
    },
  });
}

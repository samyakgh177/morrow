import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type ConvertInboxToNoteInput_Deserialize,
  type ConvertInboxToTaskInput_Deserialize,
  type CreateInboxItemInput_Deserialize,
  type InboxFilter_Deserialize,
  type UpdateInboxItemInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useInboxListQuery(filter: InboxFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.inbox, filter],
    queryFn: () => commands.listInboxItems(filter),
  });
}

export function useInboxActivityQuery(inboxItemId: string | null) {
  return useQuery({
    queryKey: queryKeys.inboxActivity(inboxItemId ?? ""),
    queryFn: () => commands.listInboxActivity(inboxItemId!),
    enabled: Boolean(inboxItemId),
  });
}

export function useCaptureInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateInboxItemInput_Deserialize) => commands.captureInboxItem(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] });
    },
  });
}

export function useUpdateInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateInboxItemInput_Deserialize) => commands.updateInboxItem(input),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inboxActivity(updated.id)] }),
      ]);
    },
  });
}

export function useArchiveInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.archiveInboxItem(id),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inboxActivity(updated.id)] }),
      ]);
    },
  });
}

export function useUnarchiveInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.unarchiveInboxItem(id),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inboxActivity(updated.id)] }),
      ]);
    },
  });
}

export function useDeleteInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.deleteInboxItem(id),
    onSuccess: async (_res, id) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inboxActivity(id)] }),
      ]);
    },
  });
}

export function useRestoreInboxMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.restoreInboxItem(id),
    onSuccess: async (restored) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inboxActivity(restored.id)] }),
      ]);
    },
  });
}

export function useConvertInboxToTaskMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ConvertInboxToTaskInput_Deserialize) =>
      commands.convertInboxToTask(input),
    onSuccess: async (result) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.inboxActivity(result.inboxItem.id)],
        }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.tasks] }),
      ]);
    },
  });
}

export function useConvertInboxToNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: ConvertInboxToNoteInput_Deserialize) =>
      commands.convertInboxToNote(input),
    onSuccess: async (result) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.inbox] }),
        queryClient.invalidateQueries({
          queryKey: [...queryKeys.inboxActivity(result.inboxItem.id)],
        }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
      ]);
    },
  });
}

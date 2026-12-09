import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commands,
  type CreateNoteInput_Deserialize,
  type NoteFilter_Deserialize,
  type UpdateNoteInput_Deserialize,
} from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useNotesListQuery(filter: NoteFilter_Deserialize = {}) {
  return useQuery({
    queryKey: [...queryKeys.notes, filter],
    queryFn: () => commands.listNotes(filter),
  });
}

export function useNoteActivityQuery(noteId: string | null) {
  return useQuery({
    queryKey: queryKeys.noteActivity(noteId ?? ""),
    queryFn: () => commands.listNoteActivity(noteId!),
    enabled: Boolean(noteId),
  });
}

export function useCreateNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateNoteInput_Deserialize) => commands.createNote(input),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] });
    },
  });
}

export function useUpdateNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateNoteInput_Deserialize) => commands.updateNote(input),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(updated.id)] }),
      ]);
    },
  });
}

export function useSetNotePinnedMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, isPinned }: { id: string; isPinned: boolean }) =>
      commands.setNotePinned(id, isPinned),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(updated.id)] }),
      ]);
    },
  });
}

export function useArchiveNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.archiveNote(id),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(updated.id)] }),
      ]);
    },
  });
}

export function useUnarchiveNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.unarchiveNote(id),
    onSuccess: async (updated) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(updated.id)] }),
      ]);
    },
  });
}

export function useDeleteNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.deleteNote(id),
    onSuccess: async (_res, id) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(id)] }),
      ]);
    },
  });
}

export function useRestoreNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => commands.restoreNote(id),
    onSuccess: async (restored) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.noteActivity(restored.id)] }),
      ]);
    },
  });
}

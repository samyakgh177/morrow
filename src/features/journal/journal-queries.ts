import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { commands, type CreateReviewNoteInput, type UpsertDailyReviewInput } from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

export function useDailyReviewQuery(reviewDate: string | undefined) {
  return useQuery({
    queryKey: queryKeys.journalReview(reviewDate ?? ""),
    enabled: Boolean(reviewDate),
    queryFn: () => commands.getDailyReview(reviewDate!),
  });
}

export function useRecentDailyReviewsQuery(limit = 14) {
  return useQuery({
    queryKey: queryKeys.journalRecent,
    queryFn: () => commands.listDailyReviews(limit, 0),
  });
}

export function useReviewNotesQuery(reviewId: string | undefined) {
  return useQuery({
    queryKey: queryKeys.journalReviewNotes(reviewId ?? ""),
    enabled: Boolean(reviewId),
    queryFn: () => commands.listReviewNotes(reviewId!),
  });
}

export function useUpsertDailyReviewMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpsertDailyReviewInput) => commands.upsertDailyReview(input),
    onSuccess: async (saved) => {
      queryClient.setQueryData(queryKeys.journalReview(saved.reviewDate), saved);
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.journalRecent] });
    },
  });
}

export function useDeleteDailyReviewMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, expectedVersion }: { id: string; expectedVersion: number }) =>
      commands.deleteDailyReview(id, expectedVersion),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.journal] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
      ]);
    },
  });
}

export function useCreateReviewNoteMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: CreateReviewNoteInput) => commands.createReviewNote(input),
    onSuccess: async (_saved, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.journalReviewNotes(vars.reviewId)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
      ]);
    },
  });
}

export function useLinkNoteToReviewMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      noteId,
      reviewId,
      noteVersion,
    }: {
      noteId: string;
      reviewId: string;
      noteVersion: number;
    }) => commands.linkNoteToReview(noteId, reviewId, noteVersion),
    onSuccess: async (_saved, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.journalReviewNotes(vars.reviewId)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
      ]);
    },
  });
}

export function useUnlinkNoteFromReviewMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      noteId,
      noteVersion,
    }: {
      noteId: string;
      noteVersion: number;
      reviewId: string;
    }) => commands.unlinkNoteFromReview(noteId, noteVersion),
    onSuccess: async (_saved, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: [...queryKeys.journalReviewNotes(vars.reviewId)] }),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] }),
      ]);
    },
  });
}

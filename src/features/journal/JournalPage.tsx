import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { addDays, format, parseISO } from "date-fns";
import {
  BookHeart,
  ChevronLeft,
  ChevronRight,
  FilePlus2,
  Link2,
  Link2Off,
  Save,
  Trash2,
} from "lucide-react";
import { commands, type Note } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import {
  useUiStore,
  type JournalNoteDraft,
  type JournalReflectionDraft,
} from "../../stores/ui-store";
import { MarkdownPreview } from "../notes/MarkdownPreview";
import {
  useCreateReviewNoteMutation,
  useDailyReviewQuery,
  useDeleteDailyReviewMutation,
  useLinkNoteToReviewMutation,
  useRecentDailyReviewsQuery,
  useReviewNotesQuery,
  useUnlinkNoteFromReviewMutation,
  useUpsertDailyReviewMutation,
} from "./journal-queries";

function shiftIsoDate(isoDate: string, deltaDays: number): string {
  return format(addDays(parseISO(isoDate), deltaDays), "yyyy-MM-dd");
}

export function JournalPage() {
  const queryClient = useQueryClient();
  const { data: logicalToday, isLoading: loadingToday } = useQuery({
    queryKey: queryKeys.logicalToday,
    queryFn: () => commands.getLogicalToday(),
  });

  const selectedDate = useUiStore((s) => s.journalSelectedDate);
  const setSelectedDate = useUiStore((s) => s.setJournalSelectedDate);
  const reflectionDraftsByDate = useUiStore((s) => s.journalReflectionDraftsByDate);
  const setJournalReflectionDraft = useUiStore((s) => s.setJournalReflectionDraft);
  const clearJournalReflectionDraftIfUnchanged = useUiStore(
    (s) => s.clearJournalReflectionDraftIfUnchanged,
  );
  const editingNoteId = useUiStore((s) => s.journalEditingNoteId);
  const setEditingNoteId = useUiStore((s) => s.setJournalEditingNoteId);
  const noteDraftsById = useUiStore((s) => s.journalNoteDraftsById);
  const setJournalNoteDraft = useUiStore((s) => s.setJournalNoteDraft);
  const clearJournalNoteDraftIfUnchanged = useUiStore(
    (s) => s.clearJournalNoteDraftIfUnchanged,
  );

  useEffect(() => {
    if (logicalToday && !selectedDate) {
      setSelectedDate(logicalToday);
    }
  }, [logicalToday, selectedDate, setSelectedDate]);

  const activeDate = selectedDate || logicalToday || "";

  const {
    data: review,
    isLoading: loadingReview,
    error: reviewError,
    refetch: refetchReview,
  } = useDailyReviewQuery(activeDate || undefined);

  const { data: recentReviews = [] } = useRecentDailyReviewsQuery(14);
  const { data: linkedNotes = [] } = useReviewNotesQuery(review?.id);
  const { data: allNotes = [] } = useQuery({
    queryKey: [...queryKeys.notes, "journal-linkable"],
    queryFn: () => commands.listNotes({ status: "active", includeDeleted: false }),
    enabled: Boolean(review?.id),
  });

  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const activeDraft = activeDate ? reflectionDraftsByDate[activeDate] : undefined;
  const wentWell = activeDraft?.wentWell ?? review?.wentWell ?? "";
  const toImprove = activeDraft?.toImprove ?? review?.toImprove ?? "";
  const notes = activeDraft?.notes ?? review?.notes ?? "";

  const updateReflectionField = (field: keyof JournalReflectionDraft, value: string) => {
    if (!activeDate) return;
    const base: JournalReflectionDraft = reflectionDraftsByDate[activeDate] ?? {
      wentWell: review?.wentWell ?? "",
      toImprove: review?.toImprove ?? "",
      notes: review?.notes ?? "",
    };
    setJournalReflectionDraft(activeDate, {
      ...base,
      [field]: value,
    });
  };

  useEffect(() => {
    setStatusMessage(null);
    setErrorMsg(null);
  }, [activeDate]);

  const isDirty =
    wentWell !== (review?.wentWell ?? "") ||
    toImprove !== (review?.toImprove ?? "") ||
    notes !== (review?.notes ?? "");

  const upsertMutation = useUpsertDailyReviewMutation();
  const deleteMutation = useDeleteDailyReviewMutation();
  const createNoteMutation = useCreateReviewNoteMutation();
  const linkNoteMutation = useLinkNoteToReviewMutation();
  const unlinkNoteMutation = useUnlinkNoteFromReviewMutation();

  // Linked note creation & inline editing state (persisted in ui-store across route unmounts)
  const [newNoteTitle, setNewNoteTitle] = useState("");
  const [newNoteBody, setNewNoteBody] = useState("");
  const [selectedLinkNoteId, setSelectedLinkNoteId] = useState("");
  const [editingPreview, setEditingPreview] = useState(false);

  const updateNoteMutation = useMutation({
    mutationFn: (input: { id: string; title: string; body: string }) =>
      commands.updateNote({ id: input.id, title: input.title, body: input.body }),
    onSuccess: async (_updated, submitted) => {
      const cleared = clearJournalNoteDraftIfUnchanged(submitted.id, {
        title: submitted.title,
        body: submitted.body,
      });
      if (review?.id) {
        await queryClient.invalidateQueries({
          queryKey: [...queryKeys.journalReviewNotes(review.id)],
        });
      }
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.notes] });
      if (cleared && useUiStore.getState().journalEditingNoteId === submitted.id) {
        setEditingNoteId(null);
      }
    },
  });

  const linkableNotes = allNotes.filter((n) => !n.dailyReviewId);

  const handleSave = async () => {
    if (!activeDate) return;
    const submittedDate = activeDate;
    const submitted: JournalReflectionDraft = { wentWell, toImprove, notes };
    setErrorMsg(null);
    setStatusMessage(null);
    try {
      const saved = await upsertMutation.mutateAsync({
        reviewDate: submittedDate,
        wentWell: submitted.wentWell,
        toImprove: submitted.toImprove,
        notes: submitted.notes,
        expectedVersion: review ? review.version : null,
      });
      clearJournalReflectionDraftIfUnchanged(submittedDate, submitted);
      setStatusMessage(`Saved daily reflection (v${saved.version}).`);
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to save daily review."));
    }
  };

  const handleDelete = async () => {
    if (!review) return;
    setErrorMsg(null);
    setStatusMessage(null);
    try {
      await deleteMutation.mutateAsync({ id: review.id, expectedVersion: review.version });
      setStatusMessage("Daily review deleted. Linked notes were preserved.");
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to delete daily review."));
    }
  };

  const handleCreateLinkedNote = async () => {
    if (!review || !newNoteTitle.trim()) return;
    setErrorMsg(null);
    try {
      await createNoteMutation.mutateAsync({
        reviewId: review.id,
        title: newNoteTitle.trim(),
        body: newNoteBody,
      });
      setNewNoteTitle("");
      setNewNoteBody("");
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to create linked note."));
    }
  };

  const handleLinkExisting = async () => {
    if (!review || !selectedLinkNoteId) return;
    const target = linkableNotes.find((n) => n.id === selectedLinkNoteId);
    if (!target) return;
    setErrorMsg(null);
    try {
      await linkNoteMutation.mutateAsync({
        noteId: target.id,
        reviewId: review.id,
        noteVersion: target.version,
      });
      setSelectedLinkNoteId("");
    } catch (err) {
      setErrorMsg(getErrorMessage(err, "Failed to link note."));
    }
  };

  const openNoteEditor = (note: Note) => {
    setEditingNoteId(note.id);
    if (!noteDraftsById[note.id]) {
      setJournalNoteDraft(note.id, { title: note.title, body: note.body });
    }
    setEditingPreview(false);
  };

  const updateNoteDraftField = (note: Note, field: keyof JournalNoteDraft, value: string) => {
    const base = noteDraftsById[note.id] ?? { title: note.title, body: note.body };
    setJournalNoteDraft(note.id, { ...base, [field]: value });
  };

  if (loadingToday && !activeDate) {
    return (
      <div className="mx-auto max-w-4xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading Journal…
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-5xl space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold text-[var(--text-primary)]">Journal</h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Daily reflection and linked Markdown notes by logical day.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            aria-label="Previous day"
            onClick={() => activeDate && setSelectedDate(shiftIsoDate(activeDate, -1))}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2 hover:bg-[var(--bg-muted)]"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          <input
            type="date"
            aria-label="Journal date"
            value={activeDate}
            onChange={(e) => e.target.value && setSelectedDate(e.target.value)}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-sm"
          />
          <button
            type="button"
            aria-label="Next day"
            onClick={() => activeDate && setSelectedDate(shiftIsoDate(activeDate, 1))}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2 hover:bg-[var(--bg-muted)]"
          >
            <ChevronRight className="h-4 w-4" />
          </button>
          {logicalToday && activeDate !== logicalToday && (
            <button
              type="button"
              onClick={() => setSelectedDate(logicalToday)}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-muted)]"
            >
              Today
            </button>
          )}
        </div>
      </header>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
        <div className="space-y-5 lg:col-span-2">
          {reviewError ? (
            <div
              role="alert"
              className="space-y-2 rounded-xl border border-red-400/50 bg-red-500/10 p-5 text-sm text-red-700 dark:text-red-300"
            >
              <p>{getErrorMessage(reviewError, "Failed to load daily review.")}</p>
              <button
                type="button"
                onClick={() => void refetchReview()}
                className="rounded-lg border border-red-400/50 px-3 py-1 text-xs font-medium"
              >
                Retry
              </button>
            </div>
          ) : loadingReview ? (
            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
              Loading reflection for {activeDate}…
            </div>
          ) : (
            <section className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <BookHeart className="h-4 w-4 text-[var(--accent)]" />
                  <h2 className="text-sm font-semibold">Reflection for {activeDate}</h2>
                  {!review ? (
                    <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                      Unsaved draft
                    </span>
                  ) : isDirty ? (
                    <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                      Unsaved edits · v{review.version}
                    </span>
                  ) : (
                    <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                      Saved · v{review.version}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  {review && (
                    <button
                      type="button"
                      disabled={deleteMutation.isPending}
                      onClick={() => void handleDelete()}
                      aria-label="Delete daily review"
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs text-red-600 hover:bg-red-500/10 dark:text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Delete
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={upsertMutation.isPending || (!isDirty && Boolean(review))}
                    onClick={() => void handleSave()}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-white hover:opacity-95 disabled:opacity-40"
                  >
                    <Save className="h-3.5 w-3.5" />
                    {upsertMutation.isPending ? "Saving…" : "Save Reflection"}
                  </button>
                </div>
              </div>

              {statusMessage && (
                <div
                  role="status"
                  className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-700 dark:text-emerald-300"
                >
                  {statusMessage}
                </div>
              )}

              {errorMsg && (
                <div
                  role="alert"
                  className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
                >
                  <span>{errorMsg}</span>
                  <button
                    type="button"
                    onClick={() => void refetchReview()}
                    className="rounded border border-red-400/50 px-2 py-0.5 font-medium"
                  >
                    Reload
                  </button>
                </div>
              )}

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium">What went well?</span>
                <textarea
                  rows={3}
                  value={wentWell}
                  onChange={(e) => updateReflectionField("wentWell", e.target.value)}
                  placeholder="Wins, progress, or moments of clarity…"
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
                />
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium">What could be improved?</span>
                <textarea
                  rows={3}
                  value={toImprove}
                  onChange={(e) => updateReflectionField("toImprove", e.target.value)}
                  placeholder="Friction points, distractions, or adjustments for tomorrow…"
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
                />
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium">General reflection notes</span>
                <textarea
                  rows={4}
                  value={notes}
                  onChange={(e) => updateReflectionField("notes", e.target.value)}
                  placeholder="Free-form thoughts, observations, or gratitude…"
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
                />
              </label>
            </section>
          )}

          <section className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xs">
            <h2 className="text-sm font-semibold">Linked Markdown Notes</h2>
            {!review ? (
              <p className="text-xs text-[var(--text-secondary)]">
                Save today&apos;s reflection first to create or link Markdown notes.
              </p>
            ) : (
              <>
                <div className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <input
                      type="text"
                      value={newNoteTitle}
                      onChange={(e) => setNewNoteTitle(e.target.value)}
                      placeholder="New linked note title…"
                      aria-label="New linked note title"
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs"
                    />
                    <button
                      type="button"
                      disabled={!newNoteTitle.trim() || createNoteMutation.isPending}
                      onClick={() => void handleCreateLinkedNote()}
                      className="inline-flex items-center justify-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-40"
                    >
                      <FilePlus2 className="h-3.5 w-3.5" />
                      Create Linked Note
                    </button>
                  </div>
                  <textarea
                    rows={2}
                    value={newNoteBody}
                    onChange={(e) => setNewNoteBody(e.target.value)}
                    placeholder="# Markdown note content…"
                    aria-label="New linked note body"
                    className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 font-mono text-xs"
                  />

                  {linkableNotes.length > 0 && (
                    <div className="flex flex-wrap items-center gap-2 border-t border-[var(--border-subtle)] pt-2">
                      <select
                        aria-label="Select existing note to link"
                        value={selectedLinkNoteId}
                        onChange={(e) => setSelectedLinkNoteId(e.target.value)}
                        className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                      >
                        <option value="">Link an existing note…</option>
                        {linkableNotes.map((n) => (
                          <option key={n.id} value={n.id}>
                            {n.title}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        disabled={!selectedLinkNoteId || linkNoteMutation.isPending}
                        onClick={() => void handleLinkExisting()}
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface)] disabled:opacity-40"
                      >
                        <Link2 className="h-3.5 w-3.5" />
                        Link Note
                      </button>
                    </div>
                  )}
                </div>

                {linkedNotes.length === 0 ? (
                  <p className="text-xs text-[var(--text-secondary)]">
                    No Markdown notes linked to this review yet.
                  </p>
                ) : (
                  <ul className="space-y-3">
                    {linkedNotes.map((note) => {
                      const isEditing = editingNoteId === note.id;
                      const noteDraft = noteDraftsById[note.id] ?? {
                        title: note.title,
                        body: note.body,
                      };
                      return (
                        <li
                          key={note.id}
                          className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="text-sm font-medium">{note.title}</span>
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() =>
                                  isEditing ? setEditingNoteId(null) : openNoteEditor(note)
                                }
                                className="rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-surface)]"
                              >
                                {isEditing ? "Close" : "Edit"}
                              </button>
                              <button
                                type="button"
                                disabled={unlinkNoteMutation.isPending}
                                onClick={() =>
                                  void unlinkNoteMutation.mutateAsync({
                                    noteId: note.id,
                                    noteVersion: note.version,
                                    reviewId: review.id,
                                  })
                                }
                                aria-label={`Unlink ${note.title}`}
                                className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-surface)]"
                              >
                                <Link2Off className="h-3 w-3" />
                                Unlink
                              </button>
                            </div>
                          </div>

                          {isEditing ? (
                            <div className="space-y-2 border-t border-[var(--border-subtle)] pt-2">
                              <div className="flex items-center justify-between gap-2">
                                <input
                                  type="text"
                                  value={noteDraft.title}
                                  onChange={(e) =>
                                    updateNoteDraftField(note, "title", e.target.value)
                                  }
                                  aria-label="Edit linked note title"
                                  className="flex-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                                />
                                <button
                                  type="button"
                                  onClick={() => setEditingPreview((p) => !p)}
                                  className="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] font-medium"
                                >
                                  {editingPreview ? "Edit Source" : "Preview"}
                                </button>
                              </div>
                              {editingPreview ? (
                                <div className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs">
                                  <MarkdownPreview markdown={noteDraft.body} />
                                </div>
                              ) : (
                                <textarea
                                  rows={5}
                                  value={noteDraft.body}
                                  onChange={(e) =>
                                    updateNoteDraftField(note, "body", e.target.value)
                                  }
                                  aria-label="Edit linked note Markdown"
                                  className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2 font-mono text-xs"
                                />
                              )}
                              <div className="flex justify-end">
                                <button
                                  type="button"
                                  disabled={updateNoteMutation.isPending}
                                  onClick={() =>
                                    void updateNoteMutation.mutateAsync({
                                      id: note.id,
                                      title: noteDraft.title,
                                      body: noteDraft.body,
                                    })
                                  }
                                  className="rounded bg-[var(--accent)] px-3 py-1 text-xs font-medium text-white"
                                >
                                  {updateNoteMutation.isPending ? "Saving…" : "Save Note"}
                                </button>
                              </div>
                            </div>
                          ) : (
                            <div className="text-xs text-[var(--text-secondary)]">
                              <MarkdownPreview markdown={note.body || "_Empty note_"} />
                            </div>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </>
            )}
          </section>
        </div>

        <aside className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 shadow-xs">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            Recent Entries
          </h2>
          {recentReviews.length === 0 ? (
            <p className="text-xs text-[var(--text-secondary)]">
              No saved reflections yet.
            </p>
          ) : (
            <ul className="space-y-1.5">
              {recentReviews.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    onClick={() => setSelectedDate(item.reviewDate)}
                    className={`w-full rounded-lg border px-3 py-2 text-left text-xs transition-colors ${
                      item.reviewDate === activeDate
                        ? "border-[var(--accent)] bg-[var(--accent)]/10 font-medium"
                        : "border-[var(--border-subtle)] hover:bg-[var(--bg-canvas)]"
                    }`}
                  >
                    <div className="font-medium">{item.reviewDate}</div>
                    {item.wentWell && (
                      <div className="mt-0.5 line-clamp-1 text-[11px] text-[var(--text-secondary)]">
                        {item.wentWell}
                      </div>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </aside>
      </div>
    </div>
  );
}

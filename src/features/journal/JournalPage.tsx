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
import {
  AlertBanner,
  Badge,
  Button,
  Card,
  EmptyState,
  IconButton,
  Input,
  LoadingState,
  PageHeader,
  SectionHeading,
  Select,
  Textarea,
} from "../../components/ui";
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
      <div className="mx-auto max-w-5xl">
        <LoadingState label="Loading Journal…" />
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-5xl space-y-6">
      <PageHeader
        title="Journal"
        description="Daily reflection and linked Markdown notes by logical day."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <IconButton
              aria-label="Previous day"
              variant="secondary"
              size="md"
              onClick={() => activeDate && setSelectedDate(shiftIsoDate(activeDate, -1))}
            >
              <ChevronLeft className="h-4 w-4" />
            </IconButton>
            <Input
              type="date"
              aria-label="Journal date"
              value={activeDate}
              onChange={(e) => e.target.value && setSelectedDate(e.target.value)}
              className="w-auto tabular-nums"
            />
            <IconButton
              aria-label="Next day"
              variant="secondary"
              size="md"
              onClick={() => activeDate && setSelectedDate(shiftIsoDate(activeDate, 1))}
            >
              <ChevronRight className="h-4 w-4" />
            </IconButton>
            {logicalToday && activeDate !== logicalToday && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setSelectedDate(logicalToday)}
              >
                Today
              </Button>
            )}
          </div>
        }
      />

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
        <div className="space-y-5 lg:col-span-2">
          {reviewError ? (
            <AlertBanner
              tone="danger"
              onRetry={() => void refetchReview()}
            >
              {getErrorMessage(reviewError, "Failed to load daily review.")}
            </AlertBanner>
          ) : loadingReview ? (
            <LoadingState label={`Loading reflection for ${activeDate}…`} />
          ) : (
            <Card padding="lg" className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <BookHeart className="h-4 w-4 text-[var(--accent)]" />
                  <h2 className="text-sm font-semibold text-[var(--text-primary)] tabular-nums">
                    Reflection for {activeDate}
                  </h2>
                  {!review ? (
                    <Badge tone="warning">Unsaved draft</Badge>
                  ) : isDirty ? (
                    <Badge tone="warning">Unsaved edits · v{review.version}</Badge>
                  ) : (
                    <Badge tone="success">Saved · v{review.version}</Badge>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  {review && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={deleteMutation.isPending}
                      onClick={() => void handleDelete()}
                      aria-label="Delete daily review"
                      className="text-[var(--danger-text)] hover:bg-[var(--danger-subtle)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Delete
                    </Button>
                  )}
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={upsertMutation.isPending || (!isDirty && Boolean(review))}
                    onClick={() => void handleSave()}
                  >
                    <Save className="h-3.5 w-3.5" />
                    {upsertMutation.isPending ? "Saving…" : "Save Reflection"}
                  </Button>
                </div>
              </div>

              {statusMessage && (
                <AlertBanner tone="success">{statusMessage}</AlertBanner>
              )}

              {errorMsg && (
                <AlertBanner
                  tone="danger"
                  onRetry={() => void refetchReview()}
                  retryLabel="Reload"
                >
                  {errorMsg}
                </AlertBanner>
              )}

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">What went well?</span>
                <Textarea
                  rows={3}
                  value={wentWell}
                  onChange={(e) => updateReflectionField("wentWell", e.target.value)}
                  placeholder="Wins, progress, or moments of clarity…"
                  className="bg-[var(--bg-canvas)]"
                />
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">What could be improved?</span>
                <Textarea
                  rows={3}
                  value={toImprove}
                  onChange={(e) => updateReflectionField("toImprove", e.target.value)}
                  placeholder="Friction points, distractions, or adjustments for tomorrow…"
                  className="bg-[var(--bg-canvas)]"
                />
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">General reflection notes</span>
                <Textarea
                  rows={4}
                  value={notes}
                  onChange={(e) => updateReflectionField("notes", e.target.value)}
                  placeholder="Free-form thoughts, observations, or gratitude…"
                  className="bg-[var(--bg-canvas)]"
                />
              </label>
            </Card>
          )}

          <Card padding="lg" className="space-y-4">
            <SectionHeading title="Linked Markdown Notes" />
            {!review ? (
              <p className="text-xs text-[var(--text-secondary)]">
                Save today&apos;s reflection first to create or link Markdown notes.
              </p>
            ) : (
              <>
                <div className="space-y-2.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <Input
                      type="text"
                      value={newNoteTitle}
                      onChange={(e) => setNewNoteTitle(e.target.value)}
                      placeholder="New linked note title…"
                      aria-label="New linked note title"
                      className="text-xs"
                    />
                    <Button
                      variant="primary"
                      size="sm"
                      disabled={!newNoteTitle.trim() || createNoteMutation.isPending}
                      onClick={() => void handleCreateLinkedNote()}
                    >
                      <FilePlus2 className="h-3.5 w-3.5" />
                      Create Linked Note
                    </Button>
                  </div>
                  <Textarea
                    rows={2}
                    value={newNoteBody}
                    onChange={(e) => setNewNoteBody(e.target.value)}
                    placeholder="# Markdown note content…"
                    aria-label="New linked note body"
                    className="font-mono text-xs"
                  />

                  {linkableNotes.length > 0 && (
                    <div className="flex flex-wrap items-center gap-2 border-t border-[var(--border-subtle)] pt-2.5">
                      <Select
                        aria-label="Select existing note to link"
                        value={selectedLinkNoteId}
                        onChange={(e) => setSelectedLinkNoteId(e.target.value)}
                        className="flex-1 text-xs"
                      >
                        <option value="">Link an existing note…</option>
                        {linkableNotes.map((n) => (
                          <option key={n.id} value={n.id}>
                            {n.title}
                          </option>
                        ))}
                      </Select>
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={!selectedLinkNoteId || linkNoteMutation.isPending}
                        onClick={() => void handleLinkExisting()}
                      >
                        <Link2 className="h-3.5 w-3.5" />
                        Link Note
                      </Button>
                    </div>
                  )}
                </div>

                {linkedNotes.length === 0 ? (
                  <EmptyState
                    title="No linked notes yet"
                    description="Create a new Markdown note above or link an existing note to this reflection."
                  />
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
                          className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="text-sm font-medium text-[var(--text-primary)]">{note.title}</span>
                            <div className="flex items-center gap-1.5">
                              <Button
                                variant="secondary"
                                size="sm"
                                onClick={() =>
                                  isEditing ? setEditingNoteId(null) : openNoteEditor(note)
                                }
                              >
                                {isEditing ? "Close" : "Edit"}
                              </Button>
                              <Button
                                variant="ghost"
                                size="sm"
                                disabled={unlinkNoteMutation.isPending}
                                onClick={() =>
                                  void unlinkNoteMutation.mutateAsync({
                                    noteId: note.id,
                                    noteVersion: note.version,
                                    reviewId: review.id,
                                  })
                                }
                                aria-label={`Unlink ${note.title}`}
                              >
                                <Link2Off className="h-3 w-3" />
                                Unlink
                              </Button>
                            </div>
                          </div>

                          {isEditing ? (
                            <div className="space-y-2 border-t border-[var(--border-subtle)] pt-2.5">
                              <div className="flex items-center justify-between gap-2">
                                <Input
                                  type="text"
                                  value={noteDraft.title}
                                  onChange={(e) =>
                                    updateNoteDraftField(note, "title", e.target.value)
                                  }
                                  aria-label="Edit linked note title"
                                  className="flex-1 text-xs"
                                />
                                <Button
                                  variant="secondary"
                                  size="sm"
                                  onClick={() => setEditingPreview((p) => !p)}
                                >
                                  {editingPreview ? "Edit Source" : "Preview"}
                                </Button>
                              </div>
                              {editingPreview ? (
                                <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs">
                                  <MarkdownPreview markdown={noteDraft.body} />
                                </div>
                              ) : (
                                <Textarea
                                  rows={5}
                                  value={noteDraft.body}
                                  onChange={(e) =>
                                    updateNoteDraftField(note, "body", e.target.value)
                                  }
                                  aria-label="Edit linked note Markdown"
                                  className="font-mono text-xs"
                                />
                              )}
                              <div className="flex justify-end">
                                <Button
                                  variant="primary"
                                  size="sm"
                                  disabled={updateNoteMutation.isPending}
                                  onClick={() =>
                                    void updateNoteMutation.mutateAsync({
                                      id: note.id,
                                      title: noteDraft.title,
                                      body: noteDraft.body,
                                    })
                                  }
                                >
                                  {updateNoteMutation.isPending ? "Saving…" : "Save Note"}
                                </Button>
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
          </Card>
        </div>

        <Card padding="md" className="h-fit space-y-3">
          <SectionHeading title="Recent Entries" />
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
                    className={`w-full rounded-[var(--radius-md)] border px-3 py-2 text-left text-xs transition-colors ${
                      item.reviewDate === activeDate
                        ? "border-[var(--accent)] bg-[var(--accent-subtle)] font-medium text-[var(--text-primary)]"
                        : "border-[var(--border-subtle)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <div className="font-medium tabular-nums">{item.reviewDate}</div>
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
        </Card>
      </div>
    </div>
  );
}

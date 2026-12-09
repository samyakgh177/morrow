import { useState } from "react";
import {
  Archive,
  ArchiveRestore,
  Eye,
  FileText,
  Pencil,
  Pin,
  PinOff,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type { Note, NoteStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import { ActivityHistoryPanel } from "../shared/ActivityHistoryPanel";
import { MarkdownPreview } from "./MarkdownPreview";
import {
  useArchiveNoteMutation,
  useCreateNoteMutation,
  useDeleteNoteMutation,
  useNoteActivityQuery,
  useNotesListQuery,
  useRestoreNoteMutation,
  useSetNotePinnedMutation,
  useUnarchiveNoteMutation,
  useUpdateNoteMutation,
} from "./note-queries";

function formatUpdated(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function NotesPage() {
  const [statusFilter, setStatusFilter] = useState<NoteStatus | "all">("active");
  const [pinnedOnly, setPinnedOnly] = useState(false);
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [isCreating, setIsCreating] = useState(false);
  const [viewMode, setViewMode] = useState<"edit" | "preview">("edit");
  const [actionError, setActionError] = useState<string | null>(null);

  // Create note state
  const [newTitle, setNewTitle] = useState("");
  const [newBody, setNewBody] = useState("");
  const [newPinned, setNewPinned] = useState(false);
  const [newAreaId, setNewAreaId] = useState<string | null>(null);
  const [newProjectId, setNewProjectId] = useState<string | null>(null);
  const [newGoalId, setNewGoalId] = useState<string | null>(null);

  // Per-note unsaved drafts keyed by note ID so filter switches, refetches, and
  // metadata mutations never overwrite or cross-contaminate drafts.
  const [draftsById, setDraftsById] = useState<
    Record<
      string,
      {
        title: string;
        body: string;
        areaId: string | null;
        projectId: string | null;
        goalId: string | null;
      }
    >
  >({});

  const {
    data: notes = [],
    isLoading,
    error: loadError,
  } = useNotesListQuery({
    status: statusFilter === "all" ? null : statusFilter,
    isPinned: pinnedOnly ? true : null,
    search: searchQuery.trim().length > 0 ? searchQuery : null,
    includeDeleted,
  });

  const selectedNote: Note | null =
    notes.find((n) => n.id === selectedId) ?? notes[0] ?? null;

  const activeDraft = selectedNote ? draftsById[selectedNote.id] : undefined;
  const editTitle = activeDraft?.title ?? selectedNote?.title ?? "";
  const editBody = activeDraft?.body ?? selectedNote?.body ?? "";
  const editAreaId =
    activeDraft !== undefined ? activeDraft.areaId : (selectedNote?.areaId ?? null);
  const editProjectId =
    activeDraft !== undefined ? activeDraft.projectId : (selectedNote?.projectId ?? null);
  const editGoalId =
    activeDraft !== undefined ? activeDraft.goalId : (selectedNote?.goalId ?? null);

  const updateDraft = (
    note: Note,
    patch: Partial<{
      title: string;
      body: string;
      areaId: string | null;
      projectId: string | null;
      goalId: string | null;
    }>,
  ) => {
    setDraftsById((prev) => {
      const existing = prev[note.id];
      const next = {
        title: patch.title ?? existing?.title ?? note.title,
        body: patch.body ?? existing?.body ?? note.body,
        areaId: "areaId" in patch ? (patch.areaId ?? null) : (existing?.areaId ?? note.areaId ?? null),
        projectId:
          "projectId" in patch
            ? (patch.projectId ?? null)
            : (existing?.projectId ?? note.projectId ?? null),
        goalId: "goalId" in patch ? (patch.goalId ?? null) : (existing?.goalId ?? note.goalId ?? null),
      };
      if (
        next.title === note.title &&
        next.body === note.body &&
        next.areaId === (note.areaId ?? null) &&
        next.projectId === (note.projectId ?? null) &&
        next.goalId === (note.goalId ?? null)
      ) {
        if (!(note.id in prev)) return prev;
        const { [note.id]: _removed, ...rest } = prev;
        return rest;
      }
      return { ...prev, [note.id]: next };
    });
  };

  const {
    data: activityEvents,
    isLoading: isActivityLoading,
    error: activityError,
  } = useNoteActivityQuery(selectedNote?.id ?? null);

  const createMutation = useCreateNoteMutation();
  const updateMutation = useUpdateNoteMutation();
  const pinMutation = useSetNotePinnedMutation();
  const archiveMutation = useArchiveNoteMutation();
  const unarchiveMutation = useUnarchiveNoteMutation();
  const deleteMutation = useDeleteNoteMutation();
  const restoreMutation = useRestoreNoteMutation();

  const isMutating =
    createMutation.isPending ||
    updateMutation.isPending ||
    pinMutation.isPending ||
    archiveMutation.isPending ||
    unarchiveMutation.isPending ||
    deleteMutation.isPending ||
    restoreMutation.isPending;

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setActionError(null);
    try {
      const created = await createMutation.mutateAsync({
        title: newTitle,
        body: newBody,
        isPinned: newPinned,
        ...(newAreaId ? { areaId: newAreaId } : {}),
        ...(newProjectId ? { projectId: newProjectId } : {}),
        ...(newGoalId ? { goalId: newGoalId } : {}),
      });
      setNewTitle("");
      setNewBody("");
      setNewPinned(false);
      setNewAreaId(null);
      setNewProjectId(null);
      setNewGoalId(null);
      setIsCreating(false);
      setSelectedId(created.id);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to create note."));
    }
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedNote) return;
    setActionError(null);

    const submittedId = selectedNote.id;
    const submittedSnapshot = {
      title: editTitle,
      body: editBody,
      areaId: editAreaId,
      projectId: editProjectId,
      goalId: editGoalId,
    };

    try {
      const saved = await updateMutation.mutateAsync({
        id: submittedId,
        title: submittedSnapshot.title,
        body: submittedSnapshot.body,
        areaId: submittedSnapshot.areaId,
        projectId: submittedSnapshot.projectId,
        goalId: submittedSnapshot.goalId,
      });
      setDraftsById((prev) => {
        const current = prev[submittedId];
        if (!current) {
          return prev;
        }
        const matchesSubmitted =
          current.title === submittedSnapshot.title &&
          current.body === submittedSnapshot.body &&
          current.areaId === submittedSnapshot.areaId &&
          current.projectId === submittedSnapshot.projectId &&
          current.goalId === submittedSnapshot.goalId;
        const matchesSaved =
          current.title === saved.title &&
          current.body === saved.body &&
          current.areaId === (saved.areaId ?? null) &&
          current.projectId === (saved.projectId ?? null) &&
          current.goalId === (saved.goalId ?? null);

        if (!matchesSubmitted && !matchesSaved) {
          return prev;
        }

        const { [submittedId]: _cleared, ...rest } = prev;
        return rest;
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update note."));
    }
  };

  const runAction = async (fn: () => Promise<unknown>, fallbackError: string) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, fallbackError));
    }
  };

  return (
    <section className="mx-auto max-w-5xl space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <FileText className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Notes</h1>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            Markdown notes stored verbatim locally with safe preview rendering.
          </p>
        </div>

        <button
          type="button"
          onClick={() => {
            setActionError(null);
            setIsCreating((prev) => !prev);
          }}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-2 text-xs font-medium text-[var(--accent-foreground)]"
        >
          <Plus className="h-3.5 w-3.5" />
          New Note
        </button>
      </header>

      {isCreating && (
        <form
          onSubmit={handleCreate}
          className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
        >
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold">Create Markdown Note</h2>
            <label className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
              <input
                type="checkbox"
                checked={newPinned}
                onChange={(e) => setNewPinned(e.target.checked)}
                className="h-3.5 w-3.5 accent-[var(--accent)]"
              />
              Pin note
            </label>
          </div>

          <input
            type="text"
            aria-label="New note title"
            placeholder="Note title…"
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
          />

          <textarea
            rows={5}
            aria-label="New note Markdown body"
            placeholder="# Markdown content…"
            value={newBody}
            onChange={(e) => setNewBody(e.target.value)}
            className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 font-mono text-xs"
          />

          <RelationshipPickers
            compact
            idPrefix="note-create"
            areaId={newAreaId}
            projectId={newProjectId}
            goalId={newGoalId}
            onAreaChange={setNewAreaId}
            onProjectChange={setNewProjectId}
            onGoalChange={setNewGoalId}
          />

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setIsCreating(false)}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isMutating}
              className="rounded-lg bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
            >
              {createMutation.isPending ? "Creating…" : "Create Note"}
            </button>
          </div>
        </form>
      )}

      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3">
        <div className="flex flex-wrap gap-1" role="tablist" aria-label="Note status filter">
          {(["active", "archived", "all"] as const).map((status) => (
            <button
              key={status}
              type="button"
              role="tab"
              aria-selected={statusFilter === status}
              onClick={() => setStatusFilter(status)}
              className={`rounded-lg px-2.5 py-1 text-xs font-medium capitalize transition-colors ${
                statusFilter === status
                  ? "bg-[var(--accent)] text-[var(--accent-foreground)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              }`}
            >
              {status}
            </button>
          ))}
        </div>

        <input
          type="search"
          aria-label="Search notes"
          placeholder="Search notes…"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          className="min-w-44 flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1 text-xs"
        />

        <label className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={pinnedOnly}
            onChange={(e) => setPinnedOnly(e.target.checked)}
            className="h-3.5 w-3.5 accent-[var(--accent)]"
          />
          Pinned only
        </label>

        <label className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={includeDeleted}
            onChange={(e) => setIncludeDeleted(e.target.checked)}
            className="h-3.5 w-3.5 accent-[var(--accent)]"
          />
          Show deleted
        </label>
      </div>

      {actionError && (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 px-4 py-3 text-xs text-red-700 dark:text-red-300"
        >
          {actionError}
        </div>
      )}

      {isLoading ? (
        <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
          Loading Notes…
        </div>
      ) : loadError ? (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
        >
          {getErrorMessage(loadError, "Failed to load notes.")}
        </div>
      ) : notes.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center">
          <p className="text-sm font-medium">No notes found.</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Create a Markdown note above or convert an Inbox item into a note.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <ul aria-label="Notes list" className="space-y-2 lg:col-span-4">
            {notes.map((note) => {
              const isSelected = selectedNote?.id === note.id;
              return (
                <li key={note.id}>
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedId(note.id);
                      setActionError(null);
                    }}
                    className={`w-full rounded-xl border p-3.5 text-left transition-colors ${
                      isSelected
                        ? "border-[var(--accent)] bg-[var(--bg-surface)] shadow-xs"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:bg-[var(--bg-muted)]/50"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate text-sm font-medium">{note.title}</span>
                      {note.isPinned && (
                        <Pin className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
                      )}
                    </div>

                    <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[10px] text-[var(--text-secondary)]">
                      <span className="capitalize">{note.status}</span>
                      {note.deletedAt && (
                        <span className="rounded bg-red-500/15 px-1.5 py-0.5 text-red-700 dark:text-red-300">
                          Deleted
                        </span>
                      )}
                      {note.inboxItemId && (
                        <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5">
                          From Inbox
                        </span>
                      )}
                      <span>· {formatUpdated(note.updatedAt)}</span>
                    </div>
                  </button>
                </li>
              );
            })}
          </ul>

          {selectedNote && (
            <div className="min-w-0 space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 lg:col-span-8">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-3">
                <div className="min-w-0">
                  <h2 className="truncate text-base font-semibold">{selectedNote.title}</h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    Updated {formatUpdated(selectedNote.updatedAt)} · Version {selectedNote.version}
                  </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {!selectedNote.deletedAt && (
                    <>
                      <div className="flex rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-0.5">
                        <button
                          type="button"
                          onClick={() => setViewMode("edit")}
                          className={`inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium ${
                            viewMode === "edit"
                              ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-2xs"
                              : "text-[var(--text-secondary)]"
                          }`}
                        >
                          <Pencil className="h-3 w-3" />
                          Edit
                        </button>
                        <button
                          type="button"
                          onClick={() => setViewMode("preview")}
                          className={`inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium ${
                            viewMode === "preview"
                              ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-2xs"
                              : "text-[var(--text-secondary)]"
                          }`}
                        >
                          <Eye className="h-3 w-3" />
                          Preview
                        </button>
                      </div>

                      <button
                        type="button"
                        disabled={isMutating}
                        onClick={() =>
                          runAction(
                            () =>
                              pinMutation.mutateAsync({
                                id: selectedNote.id,
                                isPinned: !selectedNote.isPinned,
                              }),
                            "Failed to update pin state.",
                          )
                        }
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        {selectedNote.isPinned ? (
                          <>
                            <PinOff className="h-3.5 w-3.5" />
                            Unpin
                          </>
                        ) : (
                          <>
                            <Pin className="h-3.5 w-3.5" />
                            Pin
                          </>
                        )}
                      </button>

                      {selectedNote.status === "active" ? (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            runAction(
                              () => archiveMutation.mutateAsync(selectedNote.id),
                              "Failed to archive note.",
                            )
                          }
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Archive className="h-3.5 w-3.5" />
                          Archive
                        </button>
                      ) : (
                        <button
                          type="button"
                          disabled={isMutating}
                          onClick={() =>
                            runAction(
                              () => unarchiveMutation.mutateAsync(selectedNote.id),
                              "Failed to unarchive note.",
                            )
                          }
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <ArchiveRestore className="h-3.5 w-3.5" />
                          Unarchive
                        </button>
                      )}

                      <button
                        type="button"
                        disabled={isMutating}
                        onClick={() =>
                          runAction(
                            () => deleteMutation.mutateAsync(selectedNote.id),
                            "Failed to delete note.",
                          )
                        }
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-400"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Delete
                      </button>
                    </>
                  )}

                  {selectedNote.deletedAt && (
                    <button
                      type="button"
                      disabled={isMutating}
                      onClick={() =>
                        runAction(
                          () => restoreMutation.mutateAsync(selectedNote.id),
                          "Failed to restore note.",
                        )
                      }
                      className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-foreground)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Restore Deleted
                    </button>
                  )}
                </div>
              </div>

              {!selectedNote.deletedAt && viewMode === "edit" ? (
                <form onSubmit={handleSaveEdit} className="space-y-3">
                  <label className="flex flex-col gap-1 text-xs">
                    <span className="font-medium text-[var(--text-secondary)]">Title</span>
                    <input
                      type="text"
                      aria-label="Edit note title"
                      value={editTitle}
                      onChange={(e) => updateDraft(selectedNote, { title: e.target.value })}
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                    />
                  </label>

                  <label className="flex flex-col gap-1 text-xs">
                    <span className="font-medium text-[var(--text-secondary)]">
                      Markdown Source
                    </span>
                    <textarea
                      rows={10}
                      aria-label="Edit note Markdown source"
                      value={editBody}
                      onChange={(e) => updateDraft(selectedNote, { body: e.target.value })}
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 font-mono text-xs leading-relaxed"
                    />
                  </label>

                  <RelationshipPickers
                    compact
                    idPrefix={`note-edit-${selectedNote.id}`}
                    areaId={editAreaId}
                    projectId={editProjectId}
                    goalId={editGoalId}
                    onAreaChange={(v) => updateDraft(selectedNote, { areaId: v })}
                    onProjectChange={(v) => updateDraft(selectedNote, { projectId: v })}
                    onGoalChange={(v) => updateDraft(selectedNote, { goalId: v })}
                  />

                  <div className="flex justify-end">
                    <button
                      type="submit"
                      disabled={isMutating}
                      className="rounded-lg bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
                    >
                      {updateMutation.isPending ? "Saving…" : "Save Note"}
                    </button>
                  </div>
                </form>
              ) : (
                <div className="min-w-0 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4">
                  <MarkdownPreview markdown={editBody} />
                </div>
              )}

              <ActivityHistoryPanel
                events={activityEvents}
                isLoading={isActivityLoading}
                error={activityError}
                title="Note Activity History"
              />
            </div>
          )}
        </div>
      )}
    </section>
  );
}

import { useState, type FormEvent } from "react";
import { ExternalLink, FileText, Plus } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useCreateNoteMutation, useNotesListQuery } from "../notes/note-queries";

interface ContextualNotesSectionProps {
  areaId?: string | null;
  goalId?: string | null;
  projectId?: string | null;
  onBeforeNavigate?: () => void;
}

export function ContextualNotesSection({
  areaId = null,
  goalId = null,
  projectId = null,
  onBeforeNavigate,
}: ContextualNotesSectionProps) {
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const { data: allNotes = [], isLoading, error } = useNotesListQuery({
    includeDeleted: false,
  });
  const createNoteMutation = useCreateNoteMutation();

  const [showForm, setShowForm] = useState(false);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [formError, setFormError] = useState<string | null>(null);

  const linkedNotes = allNotes.filter((note) => {
    if (areaId && note.areaId === areaId) return true;
    if (goalId && note.goalId === goalId) return true;
    if (projectId && note.projectId === projectId) return true;
    return false;
  });

  const handleCreate = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    const trimmedTitle = title.trim();
    const trimmedBody = body.trim();
    if (!trimmedTitle && !trimmedBody) {
      setFormError("Enter a title or body for the note.");
      return;
    }

    try {
      await createNoteMutation.mutateAsync({
        title: trimmedTitle,
        body: trimmedBody || trimmedTitle,
        areaId,
        goalId,
        projectId,
      });
      setTitle("");
      setBody("");
      setShowForm(false);
    } catch (err) {
      setFormError(getErrorMessage(err, "Failed to create note."));
    }
  };

  const handleOpenNotes = () => {
    onBeforeNavigate?.();
    setActiveRoute("notes");
  };

  return (
    <section aria-label="Contextual notes" className="space-y-2.5">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
          Linked Notes ({linkedNotes.length})
        </h3>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setShowForm((v) => !v)}
            className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Note
          </button>
          <button
            type="button"
            onClick={handleOpenNotes}
            className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            Open Notes
          </button>
        </div>
      </div>

      {showForm && (
        <form
          onSubmit={handleCreate}
          className="space-y-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-muted)]/40 p-3"
        >
          {formError && (
            <p role="alert" className="text-xs text-red-700 dark:text-red-300">
              {formError}
            </p>
          )}
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Note title (optional)"
            aria-label="Contextual note title"
            className="w-full rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
          />
          <textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            rows={3}
            placeholder="Markdown content…"
            aria-label="Contextual note body"
            className="w-full rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => {
                setShowForm(false);
                setFormError(null);
              }}
              className="rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={createNoteMutation.isPending}
              className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"
            >
              {createNoteMutation.isPending ? "Saving…" : "Save Note"}
            </button>
          </div>
        </form>
      )}

      {isLoading ? (
        <p className="text-xs text-[var(--text-secondary)]">Loading notes…</p>
      ) : error ? (
        <p role="alert" className="text-xs text-red-700 dark:text-red-300">
          {getErrorMessage(error, "Failed to load linked notes.")}
        </p>
      ) : linkedNotes.length === 0 ? (
        <p className="text-xs text-[var(--text-secondary)]">No notes linked yet.</p>
      ) : (
        <ul className="space-y-1.5">
          {linkedNotes.map((note) => (
            <li
              key={note.id}
              className="flex items-start justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-2 text-xs"
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5 font-medium text-[var(--text-primary)]">
                  <FileText className="h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)]" />
                  <span className="truncate">{note.title?.trim() || "Untitled note"}</span>
                  {note.status === "archived" && (
                    <span className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] text-[var(--text-secondary)]">
                      Archived
                    </span>
                  )}
                </div>
                <p className="mt-0.5 line-clamp-2 text-[var(--text-secondary)]">{note.body}</p>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

import { useEffect, useState } from "react";
import {
  Archive,
  ArchiveRestore,
  CheckCircle2,
  FileText,
  Inbox as InboxIcon,
  ListTodo,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type { InboxItem, InboxItemType, InboxStatus, Priority } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { ActivityHistoryPanel } from "../shared/ActivityHistoryPanel";
import {
  useArchiveInboxMutation,
  useConvertInboxToNoteMutation,
  useConvertInboxToTaskMutation,
  useDeleteInboxMutation,
  useInboxActivityQuery,
  useInboxListQuery,
  useRestoreInboxMutation,
  useUnarchiveInboxMutation,
  useUpdateInboxMutation,
} from "./inbox-queries";

const TYPE_LABELS: Record<InboxItemType, string> = {
  task: "Task",
  idea: "Idea",
  note: "Note",
  reminder: "Reminder",
};

const STATUS_BADGE: Record<InboxStatus, string> = {
  inbox: "bg-sky-500/10 text-sky-700 dark:text-sky-300",
  processed: "bg-[var(--accent)]/15 text-[var(--accent)]",
  archived: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
};

export function InboxPage() {
  const openQuickCapture = useUiStore((s) => s.openQuickCapture);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);

  const [statusFilter, setStatusFilter] = useState<InboxStatus | "all">("inbox");
  const [typeFilter, setTypeFilter] = useState<InboxItemType | "all">("all");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [conversionNotice, setConversionNotice] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  // Detail editor state
  const [editTitle, setEditTitle] = useState("");
  const [editBody, setEditBody] = useState("");
  const [editType, setEditType] = useState<InboxItemType>("task");
  const [editDate, setEditDate] = useState("");
  const [editPriority, setEditPriority] = useState<Priority | "">("");

  const {
    data: items = [],
    isLoading,
    error: loadError,
  } = useInboxListQuery({
    status: statusFilter === "all" ? null : statusFilter,
    itemType: typeFilter === "all" ? null : typeFilter,
    includeDeleted,
  });

  const normalizedQuery = searchText.trim().toLowerCase();
  const visibleItems = normalizedQuery
    ? items.filter(
        (item) =>
          item.title.toLowerCase().includes(normalizedQuery) ||
          (item.body ?? "").toLowerCase().includes(normalizedQuery),
      )
    : items;

  const selectedItem: InboxItem | null =
    visibleItems.find((item) => item.id === selectedId) ?? visibleItems[0] ?? null;

  useEffect(() => {
    if (selectedItem) {
      setEditTitle(selectedItem.title);
      setEditBody(selectedItem.body ?? "");
      setEditType(selectedItem.itemType);
      setEditDate(selectedItem.scheduledDate ?? "");
      setEditPriority(selectedItem.priority ?? "");
    }
  }, [selectedItem]);

  const {
    data: activityEvents,
    isLoading: isActivityLoading,
    error: activityError,
  } = useInboxActivityQuery(selectedItem?.id ?? null);

  const updateMutation = useUpdateInboxMutation();
  const archiveMutation = useArchiveInboxMutation();
  const unarchiveMutation = useUnarchiveInboxMutation();
  const deleteMutation = useDeleteInboxMutation();
  const restoreMutation = useRestoreInboxMutation();
  const convertTaskMutation = useConvertInboxToTaskMutation();
  const convertNoteMutation = useConvertInboxToNoteMutation();

  const isMutating =
    updateMutation.isPending ||
    archiveMutation.isPending ||
    unarchiveMutation.isPending ||
    deleteMutation.isPending ||
    restoreMutation.isPending ||
    convertTaskMutation.isPending ||
    convertNoteMutation.isPending;

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedItem) return;
    setActionError(null);
    setConversionNotice(null);
    try {
      await updateMutation.mutateAsync({
        id: selectedItem.id,
        itemType: editType,
        title: editTitle,
        body: editBody.trim().length > 0 ? editBody : null,
        scheduledDate: editDate.trim().length > 0 ? editDate.trim() : null,
        priority: editPriority === "" ? null : editPriority,
      });
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to update inbox item."));
    }
  };

  const handleConvertToTask = async () => {
    if (!selectedItem) return;
    setActionError(null);
    setConversionNotice(null);
    try {
      const result = await convertTaskMutation.mutateAsync({
        inboxItemId: selectedItem.id,
      });
      setConversionNotice(`Converted to manual task "${result.task.title}".`);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to convert inbox item to task."));
    }
  };

  const handleConvertToNote = async () => {
    if (!selectedItem) return;
    setActionError(null);
    setConversionNotice(null);
    try {
      const result = await convertNoteMutation.mutateAsync({
        inboxItemId: selectedItem.id,
      });
      setConversionNotice(`Converted to Markdown note "${result.note.title}".`);
    } catch (err) {
      setActionError(getErrorMessage(err, "Failed to convert inbox item to note."));
    }
  };

  const runAction = async (fn: () => Promise<unknown>, fallbackError: string) => {
    setActionError(null);
    setConversionNotice(null);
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
            <InboxIcon className="h-5 w-5 text-[var(--accent)]" />
            <h1 className="text-2xl font-semibold tracking-tight">Inbox</h1>
          </div>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            Triage captured items and convert them into manual tasks or Markdown notes.
          </p>
        </div>

        <button
          type="button"
          onClick={openQuickCapture}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-2 text-xs font-medium text-[var(--accent-foreground)]"
        >
          <Plus className="h-3.5 w-3.5" />
          New Capture
        </button>
      </header>

      <div className="flex flex-wrap items-center gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3">
        <div className="flex flex-wrap gap-1" role="tablist" aria-label="Inbox status filter">
          {(["inbox", "processed", "archived", "all"] as const).map((status) => (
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

        <select
          aria-label="Filter by capture type"
          value={typeFilter}
          onChange={(e) => setTypeFilter(e.target.value as InboxItemType | "all")}
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs"
        >
          <option value="all">All types</option>
          <option value="task">Task</option>
          <option value="idea">Idea</option>
          <option value="note">Note</option>
          <option value="reminder">Reminder</option>
        </select>

        <input
          type="search"
          aria-label="Filter loaded inbox items"
          placeholder="Filter captures…"
          value={searchText}
          onChange={(e) => setSearchText(e.target.value)}
          className="min-w-44 flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1 text-xs"
        />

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

      {conversionNotice && (
        <div
          role="status"
          className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--accent)]/40 bg-[var(--accent)]/10 px-4 py-3 text-xs text-[var(--text-primary)]"
        >
          <span className="inline-flex items-center gap-1.5 font-medium">
            <CheckCircle2 className="h-4 w-4 text-[var(--accent)]" />
            {conversionNotice}
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setActiveRoute("today")}
              className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 font-medium hover:bg-[var(--bg-muted)]"
            >
              Go to Today
            </button>
            <button
              type="button"
              onClick={() => setActiveRoute("notes")}
              className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 font-medium hover:bg-[var(--bg-muted)]"
            >
              Open Notes
            </button>
          </div>
        </div>
      )}

      {isLoading ? (
        <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
          Loading Inbox…
        </div>
      ) : loadError ? (
        <div
          role="alert"
          className="rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
        >
          {getErrorMessage(loadError, "Failed to load Inbox items.")}
        </div>
      ) : visibleItems.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center">
          <p className="text-sm font-medium">No Inbox items match this view.</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Press ⌘K / Ctrl+K or click New Capture to save a thought or task.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <ul
            aria-label="Inbox items list"
            className="space-y-2 lg:col-span-5"
          >
            {visibleItems.map((item) => {
              const isSelected = selectedItem?.id === item.id;
              return (
                <li key={item.id}>
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedId(item.id);
                      setActionError(null);
                    }}
                    className={`w-full rounded-xl border p-3.5 text-left transition-colors ${
                      isSelected
                        ? "border-[var(--accent)] bg-[var(--bg-surface)] shadow-xs"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:bg-[var(--bg-muted)]/50"
                    }`}
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide text-[var(--text-secondary)]">
                        {TYPE_LABELS[item.itemType]}
                      </span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-medium capitalize ${
                          STATUS_BADGE[item.status]
                        }`}
                      >
                        {item.status}
                      </span>
                      {item.deletedAt && (
                        <span className="rounded-full bg-red-500/15 px-2 py-0.5 text-[10px] font-medium text-red-700 dark:text-red-300">
                          Deleted
                        </span>
                      )}
                      {item.priority && (
                        <span className="rounded-full border border-[var(--border-subtle)] px-2 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                          {item.priority}
                        </span>
                      )}
                    </div>

                    <p className="mt-1.5 text-sm font-medium">{item.title}</p>

                    {item.body && (
                      <p className="mt-1 line-clamp-2 text-xs text-[var(--text-secondary)]">
                        {item.body}
                      </p>
                    )}

                    <div className="mt-2 flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-secondary)]">
                      {item.scheduledDate && <span>Date: {item.scheduledDate}</span>}
                      {item.convertedEntityType && (
                        <span>Converted to {item.convertedEntityType}</span>
                      )}
                    </div>
                  </button>
                </li>
              );
            })}
          </ul>

          {selectedItem && (
            <div className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 lg:col-span-7">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-3">
                <div>
                  <h2 className="text-base font-semibold">{selectedItem.title}</h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    Version {selectedItem.version} · Status: {selectedItem.status}
                  </p>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {!selectedItem.deletedAt && selectedItem.status === "inbox" && (
                    <button
                      type="button"
                      disabled={isMutating}
                      onClick={() =>
                        runAction(
                          () => archiveMutation.mutateAsync(selectedItem.id),
                          "Failed to archive inbox item.",
                        )
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <Archive className="h-3.5 w-3.5" />
                      Archive
                    </button>
                  )}

                  {!selectedItem.deletedAt && selectedItem.status === "archived" && (
                    <button
                      type="button"
                      disabled={isMutating}
                      onClick={() =>
                        runAction(
                          () => unarchiveMutation.mutateAsync(selectedItem.id),
                          "Failed to restore item to inbox.",
                        )
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <ArchiveRestore className="h-3.5 w-3.5" />
                      Move to Inbox
                    </button>
                  )}

                  {!selectedItem.deletedAt ? (
                    <button
                      type="button"
                      disabled={isMutating}
                      onClick={() =>
                        runAction(
                          () => deleteMutation.mutateAsync(selectedItem.id),
                          "Failed to delete inbox item.",
                        )
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Delete
                    </button>
                  ) : (
                    <button
                      type="button"
                      disabled={isMutating}
                      onClick={() =>
                        runAction(
                          () => restoreMutation.mutateAsync(selectedItem.id),
                          "Failed to restore inbox item.",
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

              {actionError && (
                <p role="alert" className="text-xs text-red-600 dark:text-red-400">
                  {actionError}
                </p>
              )}

              {selectedItem.status === "inbox" && !selectedItem.deletedAt ? (
                <>
                  <form onSubmit={handleSaveEdit} className="space-y-3">
                    <label className="flex flex-col gap-1 text-xs">
                      <span className="font-medium text-[var(--text-secondary)]">Title</span>
                      <input
                        type="text"
                        value={editTitle}
                        onChange={(e) => setEditTitle(e.target.value)}
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                      />
                    </label>

                    <label className="flex flex-col gap-1 text-xs">
                      <span className="font-medium text-[var(--text-secondary)]">Body</span>
                      <textarea
                        rows={4}
                        value={editBody}
                        onChange={(e) => setEditBody(e.target.value)}
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                      />
                    </label>

                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                      <label className="flex flex-col gap-1 text-xs">
                        <span className="text-[var(--text-secondary)]">Type</span>
                        <select
                          value={editType}
                          onChange={(e) => setEditType(e.target.value as InboxItemType)}
                          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                        >
                          <option value="task">Task</option>
                          <option value="idea">Idea</option>
                          <option value="note">Note</option>
                          <option value="reminder">Reminder</option>
                        </select>
                      </label>

                      <label className="flex flex-col gap-1 text-xs">
                        <span className="text-[var(--text-secondary)]">Scheduled Date</span>
                        <input
                          type="date"
                          value={editDate}
                          onChange={(e) => setEditDate(e.target.value)}
                          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                        />
                      </label>

                      <label className="flex flex-col gap-1 text-xs">
                        <span className="text-[var(--text-secondary)]">Priority</span>
                        <select
                          value={editPriority}
                          onChange={(e) => setEditPriority(e.target.value as Priority | "")}
                          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                        >
                          <option value="">None</option>
                          <option value="low">Low</option>
                          <option value="medium">Medium</option>
                          <option value="high">High</option>
                          <option value="urgent">Urgent</option>
                        </select>
                      </label>
                    </div>

                    <div className="flex justify-end">
                      <button
                        type="submit"
                        disabled={isMutating}
                        className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-muted)] disabled:opacity-50"
                      >
                        Save Changes
                      </button>
                    </div>
                  </form>

                  <section
                    aria-label="Conversion actions"
                    className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4"
                  >
                    <h3 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
                      Convert Capture
                    </h3>
                    <p className="text-xs text-[var(--text-secondary)]">
                      Converting marks this capture as <strong>processed</strong> while preserving
                      its original title, body, date, priority, and activity history.
                    </p>
                    <div className="flex flex-wrap gap-2">
                      <button
                        type="button"
                        disabled={isMutating}
                        onClick={handleConvertToTask}
                        className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
                      >
                        <ListTodo className="h-3.5 w-3.5" />
                        Convert to Manual Task
                      </button>
                      <button
                        type="button"
                        disabled={isMutating}
                        onClick={handleConvertToNote}
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-muted)] disabled:opacity-50"
                      >
                        <FileText className="h-3.5 w-3.5" />
                        Convert to Markdown Note
                      </button>
                    </div>
                  </section>
                </>
              ) : (
                <div className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4 text-xs">
                  {selectedItem.body && (
                    <p className="whitespace-pre-wrap text-sm text-[var(--text-primary)]">
                      {selectedItem.body}
                    </p>
                  )}
                  {selectedItem.convertedEntityType && (
                    <p className="font-medium text-[var(--accent)]">
                      Converted to {selectedItem.convertedEntityType} ({selectedItem.convertedEntityId})
                    </p>
                  )}
                  <div className="flex flex-wrap gap-3 text-[var(--text-secondary)]">
                    <span>Type: {TYPE_LABELS[selectedItem.itemType]}</span>
                    {selectedItem.scheduledDate && (
                      <span>Captured date: {selectedItem.scheduledDate}</span>
                    )}
                    {selectedItem.priority && (
                      <span>Captured priority: {selectedItem.priority}</span>
                    )}
                  </div>
                </div>
              )}

              <ActivityHistoryPanel
                events={activityEvents}
                isLoading={isActivityLoading}
                error={activityError}
                title="Capture Activity History"
              />
            </div>
          )}
        </div>
      )}
    </section>
  );
}

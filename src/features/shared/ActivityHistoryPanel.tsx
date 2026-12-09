import { History } from "lucide-react";
import type { ActivityEvent } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";

interface ActivityHistoryPanelProps {
  events: ActivityEvent[] | undefined;
  isLoading: boolean;
  error: unknown;
  title?: string;
}

const EVENT_LABELS: Record<string, string> = {
  captured: "Captured",
  created: "Created",
  updated: "Updated",
  converted: "Converted",
  pinned: "Pinned",
  unpinned: "Unpinned",
  archived: "Archived",
  unarchived: "Unarchived",
  deleted: "Deleted",
  restored: "Restored",
};

function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function ActivityHistoryPanel({
  events,
  isLoading,
  error,
  title = "Activity History",
}: ActivityHistoryPanelProps) {
  return (
    <section
      aria-label={title}
      className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
    >
      <div className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
        <History className="h-3.5 w-3.5" />
        <h3>{title}</h3>
      </div>

      {isLoading ? (
        <p className="text-xs text-[var(--text-secondary)]">Loading history…</p>
      ) : error ? (
        <p role="alert" className="text-xs text-red-600 dark:text-red-400">
          {getErrorMessage(error, "Failed to load activity history.")}
        </p>
      ) : !events || events.length === 0 ? (
        <p className="text-xs text-[var(--text-secondary)]">No activity recorded yet.</p>
      ) : (
        <ol className="space-y-1.5">
          {events.map((event) => (
            <li
              key={event.id}
              className="flex items-center justify-between gap-2 text-xs text-[var(--text-secondary)]"
            >
              <span className="font-medium text-[var(--text-primary)]">
                {EVENT_LABELS[event.eventType] ?? event.eventType}
              </span>
              <time dateTime={event.occurredAt}>{formatTimestamp(event.occurredAt)}</time>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

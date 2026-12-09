import type { ActivityEntityType } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useOrganizationActivityQuery } from "./organization-queries";

interface OrganizationActivityListProps {
  entityType: ActivityEntityType;
  entityId: string;
}

export function OrganizationActivityList({
  entityType,
  entityId,
}: OrganizationActivityListProps) {
  const { data: events = [], isLoading, error } = useOrganizationActivityQuery(entityType, entityId);

  return (
    <section aria-label="Activity history" className="space-y-2">
      <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
        Activity History
      </h3>
      {isLoading ? (
        <p className="text-xs text-[var(--text-secondary)]">Loading activity…</p>
      ) : error ? (
        <p role="alert" className="text-xs text-red-700 dark:text-red-300">
          {getErrorMessage(error, "Failed to load activity history.")}
        </p>
      ) : events.length === 0 ? (
        <p className="text-xs text-[var(--text-secondary)]">No activity recorded yet.</p>
      ) : (
        <ul className="space-y-1.5">
          {events.map((event) => (
            <li
              key={event.id}
              className="flex items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-muted)]/40 px-2.5 py-1.5 text-xs"
            >
              <span className="font-medium capitalize text-[var(--text-primary)]">
                {event.eventType.replace(/_/g, " ")}
              </span>
              <span className="text-[var(--text-secondary)]">
                {event.occurredAt.slice(0, 16).replace("T", " ")}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

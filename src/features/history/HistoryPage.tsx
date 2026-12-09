import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { format, parseISO, subDays } from "date-fns";
import { ArrowUpRight, Clock, History as HistoryIcon } from "lucide-react";
import type { NavRouteId } from "../../app/navigation/nav-items";
import { commands, type HistoryDomain, type HistoryEntry } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { useUiStore } from "../../stores/ui-store";
import { useHistoryEntriesQuery } from "./history-queries";

const DOMAIN_OPTIONS: { value: HistoryDomain | "all"; label: string }[] = [
  { value: "all", label: "All domains" },
  { value: "tasks", label: "Tasks" },
  { value: "recurrence", label: "Recurring" },
  { value: "time_logs", label: "Time Logs" },
  { value: "habits", label: "Habits" },
  { value: "plans", label: "Plans" },
  { value: "calendar", label: "Calendar" },
  { value: "journal", label: "Journal" },
  { value: "organization", label: "Organization & Notes" },
];

const STATUS_OPTIONS = [
  { value: "", label: "All statuses" },
  { value: "done", label: "Done" },
  { value: "completed", label: "Completed" },
  { value: "logged", label: "Logged" },
  { value: "closed", label: "Closed" },
  { value: "missed", label: "Missed" },
  { value: "skipped", label: "Skipped" },
  { value: "cancelled", label: "Cancelled" },
  { value: "saved", label: "Saved" },
];

const PAGE_SIZE = 25;

function formatDuration(seconds: number): string {
  const mins = Math.floor(seconds / 60);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 60);
  const rem = mins % 60;
  return rem > 0 ? `${hrs}h ${rem}m` : `${hrs}h`;
}

function targetRouteForEntry(entry: HistoryEntry): NavRouteId | null {
  if (!entry.isEntityAvailable) return null;
  switch (entry.domain) {
    case "tasks":
    case "time_logs":
      return "today";
    case "recurrence":
      return "recurring";
    case "habits":
      return "habits";
    case "plans":
      return "plans";
    case "calendar":
      return "calendar";
    case "journal":
      return "journal";
    case "organization":
      if (entry.entityType === "note") return "notes";
      if (entry.entityType === "inbox_item") return "inbox";
      if (entry.entityType === "goal" || entry.entityType === "milestone") return "goals";
      if (entry.entityType === "project") return "projects";
      if (entry.entityType === "area") return "areas";
      return null;
  }
}

export function HistoryPage() {
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const { data: logicalToday } = useQuery({
    queryKey: queryKeys.logicalToday,
    queryFn: () => commands.getLogicalToday(),
  });

  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [domain, setDomain] = useState<HistoryDomain | "all">("all");
  const [status, setStatus] = useState("");
  const [offset, setOffset] = useState(0);

  useEffect(() => {
    if (logicalToday && !dateFrom && !dateTo) {
      setDateTo(logicalToday);
      setDateFrom(format(subDays(parseISO(logicalToday), 13), "yyyy-MM-dd"));
    }
  }, [logicalToday, dateFrom, dateTo]);

  const ready = Boolean(dateFrom && dateTo);
  const { data, isLoading, error, refetch } = useHistoryEntriesQuery(
    {
      dateFrom,
      dateTo,
      domain: domain === "all" ? null : domain,
      entityType: null,
      status: status || null,
      limit: PAGE_SIZE,
      offset,
    },
    ready,
  );

  const items = data?.items ?? [];
  const totalCount = data?.totalCount ?? 0;
  const hasMore = data?.hasMore ?? false;

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <header>
        <h1 className="text-xl font-semibold text-[var(--text-primary)]">History</h1>
        <p className="text-sm text-[var(--text-secondary)]">
          Read-only chronological archive of what happened across your workspace.
        </p>
      </header>

      <section
        aria-label="History filters"
        className="grid grid-cols-1 gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 sm:grid-cols-4"
      >
        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">From</span>
          <input
            type="date"
            aria-label="History date from"
            value={dateFrom}
            onChange={(e) => {
              setDateFrom(e.target.value);
              setOffset(0);
            }}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">To</span>
          <input
            type="date"
            aria-label="History date to"
            value={dateTo}
            onChange={(e) => {
              setDateTo(e.target.value);
              setOffset(0);
            }}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">Domain</span>
          <select
            aria-label="History domain filter"
            value={domain}
            onChange={(e) => {
              setDomain(e.target.value as HistoryDomain | "all");
              setOffset(0);
            }}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          >
            {DOMAIN_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">Status</span>
          <select
            aria-label="History status filter"
            value={status}
            onChange={(e) => {
              setStatus(e.target.value);
              setOffset(0);
            }}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          >
            {STATUS_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>
      </section>

      {isLoading || !ready ? (
        <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
          Loading history…
        </div>
      ) : error ? (
        <div
          role="alert"
          className="space-y-2 rounded-xl border border-red-400/50 bg-red-500/10 p-5 text-sm text-red-700 dark:text-red-300"
        >
          <p>{getErrorMessage(error, "Failed to load history.")}</p>
          <button
            type="button"
            onClick={() => void refetch()}
            className="rounded-lg border border-red-400/50 px-3 py-1 text-xs font-medium"
          >
            Retry
          </button>
        </div>
      ) : items.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] p-10 text-center">
          <HistoryIcon className="mx-auto mb-2 h-8 w-8 text-[var(--text-secondary)]" />
          <p className="text-sm font-medium">No operational history in this range</p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Try expanding the date range or clearing domain/status filters.
          </p>
        </div>
      ) : (
        <div className="space-y-3">
          <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
            <span>
              Showing {offset + 1}–{offset + items.length} of {totalCount} events
            </span>
          </div>

          <ul className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
            {items.map((entry) => {
              const targetRoute = targetRouteForEntry(entry);
              return (
                <li
                  key={entry.id}
                  className="flex flex-wrap items-start justify-between gap-3 px-4 py-3 text-xs"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium text-[var(--text-primary)]">
                        {entry.title}
                      </span>
                      <span className="rounded bg-[var(--bg-canvas)] px-1.5 py-0.5 text-[11px] capitalize text-[var(--text-secondary)]">
                        {entry.domain.replace("_", " ")}
                      </span>
                      {entry.status && (
                        <span className="rounded bg-sky-500/15 px-1.5 py-0.5 text-[11px] font-medium capitalize text-sky-700 dark:text-sky-300">
                          {entry.status}
                        </span>
                      )}
                      {entry.durationSeconds !== null && (
                        <span className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[11px] text-emerald-700 dark:text-emerald-300">
                          <Clock className="h-3 w-3" />
                          {formatDuration(entry.durationSeconds)}
                        </span>
                      )}
                      {!entry.isEntityAvailable && (
                        <span className="rounded bg-zinc-500/15 px-1.5 py-0.5 text-[11px] text-[var(--text-secondary)]">
                          Deleted / unavailable
                        </span>
                      )}
                    </div>
                    {entry.summary && (
                      <p className="text-[11px] text-[var(--text-secondary)]">
                        {entry.summary}
                      </p>
                    )}
                    <div className="text-[11px] text-[var(--text-secondary)]">
                      {entry.logicalDate} · {new Date(entry.occurredAt).toLocaleString()}
                    </div>
                  </div>

                  {targetRoute && (
                    <button
                      type="button"
                      onClick={() => setActiveRoute(targetRoute)}
                      aria-label={`Open ${entry.title}`}
                      className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] font-medium hover:bg-[var(--bg-canvas)]"
                    >
                      Open
                      <ArrowUpRight className="h-3 w-3" />
                    </button>
                  )}
                </li>
              );
            })}
          </ul>

          <div className="flex items-center justify-between pt-1">
            <button
              type="button"
              disabled={offset === 0}
              onClick={() => setOffset((prev) => Math.max(0, prev - PAGE_SIZE))}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium disabled:opacity-40"
            >
              Previous
            </button>
            <button
              type="button"
              disabled={!hasMore}
              onClick={() => setOffset((prev) => prev + PAGE_SIZE)}
              className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium disabled:opacity-40"
            >
              Next
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

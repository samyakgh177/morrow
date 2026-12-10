import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { format, parseISO, subDays } from "date-fns";
import { ArrowUpRight, Clock, History as HistoryIcon } from "lucide-react";
import type { NavRouteId } from "../../app/navigation/nav-items";
import {
  AlertBanner,
  Badge,
  Button,
  Card,
  EmptyState,
  Input,
  LoadingState,
  PageHeader,
  Select,
} from "../../components/ui";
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
    <div className="mx-auto max-w-4xl space-y-6">
      <PageHeader
        title="History"
        description="Read-only chronological archive of what happened across your workspace."
      />

      <Card padding="sm" aria-label="History filters">
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-4">
          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">From</span>
            <Input
              type="date"
              aria-label="History date from"
              value={dateFrom}
              onChange={(e) => {
                setDateFrom(e.target.value);
                setOffset(0);
              }}
              className="h-8 text-xs tabular-nums"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">To</span>
            <Input
              type="date"
              aria-label="History date to"
              value={dateTo}
              onChange={(e) => {
                setDateTo(e.target.value);
                setOffset(0);
              }}
              className="h-8 text-xs tabular-nums"
            />
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Domain</span>
            <Select
              aria-label="History domain filter"
              value={domain}
              onChange={(e) => {
                setDomain(e.target.value as HistoryDomain | "all");
                setOffset(0);
              }}
              className="h-8 text-xs"
            >
              {DOMAIN_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </Select>
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">Status</span>
            <Select
              aria-label="History status filter"
              value={status}
              onChange={(e) => {
                setStatus(e.target.value);
                setOffset(0);
              }}
              className="h-8 text-xs"
            >
              {STATUS_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </Select>
          </label>
        </div>
      </Card>

      {isLoading || !ready ? (
        <LoadingState label="Loading history…" />
      ) : error ? (
        <AlertBanner tone="danger" onRetry={() => void refetch()}>
          {getErrorMessage(error, "Failed to load history.")}
        </AlertBanner>
      ) : items.length === 0 ? (
        <EmptyState
          icon={<HistoryIcon className="h-4 w-4" />}
          title="No operational history in this range"
          description="Try expanding the date range or clearing domain/status filters."
        />
      ) : (
        <div className="space-y-3">
          <div className="flex items-center justify-between text-xs tabular-nums text-[var(--text-secondary)]">
            <span>
              Showing {offset + 1}–{offset + items.length} of {totalCount} events
            </span>
          </div>

          <Card padding="none">
            <ul className="divide-y divide-[var(--border-subtle)]">
              {items.map((entry) => {
                const targetRoute = targetRouteForEntry(entry);
                return (
                  <li
                    key={entry.id}
                    className="flex flex-wrap items-start justify-between gap-3 px-4 py-3 text-xs transition-colors duration-[var(--duration-fast)] hover:bg-[var(--bg-hover)]"
                  >
                    <div className="min-w-0 flex-1 space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-medium text-[var(--text-primary)]">
                          {entry.title}
                        </span>
                        <Badge tone="neutral" className="capitalize">
                          {entry.domain.replace("_", " ")}
                        </Badge>
                        {entry.status && (
                          <Badge tone="info" className="capitalize">
                            {entry.status}
                          </Badge>
                        )}
                        {entry.durationSeconds !== null && (
                          <Badge tone="success" className="gap-1 tabular-nums">
                            <Clock className="h-3 w-3" />
                            {formatDuration(entry.durationSeconds)}
                          </Badge>
                        )}
                        {!entry.isEntityAvailable && (
                          <Badge tone="neutral">Deleted / unavailable</Badge>
                        )}
                      </div>
                      {entry.summary && (
                        <p className="text-[11px] text-[var(--text-secondary)]">
                          {entry.summary}
                        </p>
                      )}
                      <div className="text-[11px] tabular-nums text-[var(--text-muted)]">
                        {entry.logicalDate} · {new Date(entry.occurredAt).toLocaleString()}
                      </div>
                    </div>

                    {targetRoute && (
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => setActiveRoute(targetRoute)}
                        aria-label={`Open ${entry.title}`}
                      >
                        Open
                        <ArrowUpRight className="h-3 w-3" />
                      </Button>
                    )}
                  </li>
                );
              })}
            </ul>
          </Card>

          <div className="flex items-center justify-between pt-1">
            <Button
              variant="secondary"
              size="sm"
              disabled={offset === 0}
              onClick={() => setOffset((prev) => Math.max(0, prev - PAGE_SIZE))}
            >
              Previous
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!hasMore}
              onClick={() => setOffset((prev) => prev + PAGE_SIZE)}
            >
              Next
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}

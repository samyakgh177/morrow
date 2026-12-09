import { BookOpen } from "lucide-react";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { PlanSessionPanel } from "./PlanSessionPanel";
import { useActivePlanSessionsQuery } from "./plan-queries";

export function ActivePlanSessionsSection() {
  const openPlanSession = useUiStore((s) => s.openPlanSession);
  const { data: activeSessions = [], isLoading, error, refetch } = useActivePlanSessionsQuery();

  if (isLoading) {
    return (
      <section aria-label="Active plan sessions" className="space-y-3">
        <div className="flex items-center gap-2">
          <BookOpen className="h-4 w-4 text-[var(--accent)]" />
          <h2 className="text-sm font-semibold text-[var(--text-primary)]">
            Active Plan Sessions
          </h2>
        </div>
        <p className="text-xs text-[var(--text-secondary)]">Loading active plan sessions…</p>
      </section>
    );
  }

  if (error) {
    return (
      <section aria-label="Active plan sessions" className="space-y-2">
        <div className="flex items-center gap-2">
          <BookOpen className="h-4 w-4 text-[var(--accent)]" />
          <h2 className="text-sm font-semibold text-[var(--text-primary)]">
            Active Plan Sessions
          </h2>
        </div>
        <div
          role="alert"
          className="space-y-2 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-700 dark:text-red-300"
        >
          <p>{getErrorMessage(error, "Failed to load active plan sessions.")}</p>
          <button
            type="button"
            onClick={() => void refetch()}
            className="rounded border border-red-400/50 px-2 py-0.5 font-medium"
          >
            Retry
          </button>
        </div>
      </section>
    );
  }

  if (activeSessions.length === 0) {
    return null;
  }

  return (
    <section aria-label="Active plan sessions" className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <BookOpen className="h-4 w-4 text-[var(--accent)]" />
          <h2 className="text-sm font-semibold text-[var(--text-primary)]">
            Active Plan Sessions
          </h2>
        </div>
        <span className="text-xs text-[var(--text-secondary)]">
          {activeSessions.length} active
        </span>
      </div>

      <div className="space-y-4">
        {activeSessions.map((detail) => (
          <div key={detail.session.id} className="space-y-2">
            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => openPlanSession(detail.session.id)}
                className="text-xs font-medium text-[var(--accent)] hover:underline"
              >
                Open in Drawer
              </button>
            </div>
            <PlanSessionPanel detail={detail} />
          </div>
        ))}
      </div>
    </section>
  );
}

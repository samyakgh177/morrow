import type { NavItem } from "../../app/navigation/nav-items";
import { useUiStore } from "../../stores/ui-store";

export function ModulePlaceholder({ item }: { item: NavItem }) {
  const Icon = item.icon;
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);

  return (
    <section className="mx-auto max-w-2xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 shadow-xs">
      <div className="mb-4 flex items-center gap-3">
        <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-[var(--bg-muted)] text-[var(--accent)]">
          <Icon className="h-5 w-5" />
        </div>
        <div>
          <span className="text-xs font-medium uppercase tracking-wider text-[var(--text-secondary)]">
            {item.milestoneLabel}
          </span>
          <h1 className="text-xl font-semibold">{item.label}</h1>
        </div>
      </div>

      <p className="text-sm leading-relaxed text-[var(--text-secondary)]">{item.description}</p>

      <div className="mt-6 flex items-center justify-between border-t border-[var(--border-subtle)] pt-4 text-xs text-[var(--text-secondary)]">
        <span>Foundation shell active (Milestone 1)</span>
        <button
          type="button"
          onClick={() => setActiveRoute("settings")}
          className="font-medium text-[var(--accent)] hover:underline"
        >
          Open Settings roundtrip
        </button>
      </div>
    </section>
  );
}

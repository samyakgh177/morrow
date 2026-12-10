import type { NavItem } from "../../app/navigation/nav-items";
import { Button, Card } from "../../components/ui";
import { useUiStore } from "../../stores/ui-store";

export function ModulePlaceholder({ item }: { item: NavItem }) {
  const Icon = item.icon;
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);

  return (
    <Card padding="lg" className="mx-auto max-w-2xl">
      <div className="mb-4 flex items-center gap-3">
        <div className="flex h-10 w-10 items-center justify-center rounded-[var(--radius-md)] bg-[var(--bg-muted)] text-[var(--accent)]">
          <Icon className="h-5 w-5" />
        </div>
        <div>
          <span className="text-xs font-medium uppercase tracking-wider text-[var(--text-muted)]">
            {item.milestoneLabel}
          </span>
          <h1 className="text-xl font-semibold">{item.label}</h1>
        </div>
      </div>

      <p className="text-sm leading-relaxed text-[var(--text-secondary)]">{item.description}</p>

      <div className="mt-6 flex items-center justify-between border-t border-[var(--border-subtle)] pt-4 text-xs text-[var(--text-secondary)]">
        <span>Foundation shell active</span>
        <Button variant="ghost" size="sm" onClick={() => setActiveRoute("settings")}>
          Open Settings
        </Button>
      </div>
    </Card>
  );
}

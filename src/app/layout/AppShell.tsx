import { PanelLeftClose, PanelLeftOpen, Plus } from "lucide-react";
import type { ReactNode } from "react";
import { QuickCaptureModal } from "../../features/inbox/QuickCaptureModal";
import { RecurringEditScopeModal } from "../../features/recurrence/RecurringEditScopeModal";
import { RecurringSeriesFormModal } from "../../features/recurrence/RecurringSeriesFormModal";
import { GlobalTimerBar } from "../../features/timer/GlobalTimerBar";
import { SwitchTimerModal } from "../../features/timer/SwitchTimerModal";
import { TaskTimeLogsDrawer } from "../../features/timer/TaskTimeLogsDrawer";
import { NAV_ITEMS, NAV_SECTIONS } from "../navigation/nav-items";
import { useUiStore } from "../../stores/ui-store";

export function AppShell({ children }: { children: ReactNode }) {
  const activeRoute = useUiStore((s) => s.activeRoute);
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const openQuickCapture = useUiStore((s) => s.openQuickCapture);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <aside
        aria-label="Primary Navigation"
        className={`flex shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-surface)] transition-[width] duration-150 ${
          sidebarCollapsed ? "w-16" : "w-60"
        }`}
      >
        <div className="flex h-13 items-center justify-between border-b border-[var(--border-subtle)] px-3">
          {!sidebarCollapsed && (
            <div className="flex items-center gap-2 px-1">
              <span className="inline-block h-2.5 w-2.5 rounded-full bg-[var(--accent)]" />
              <span className="text-sm font-semibold tracking-tight">Morrow</span>
            </div>
          )}
          <button
            type="button"
            onClick={toggleSidebar}
            aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
            className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            {sidebarCollapsed ? <PanelLeftOpen className="h-4 w-4" /> : <PanelLeftClose className="h-4 w-4" />}
          </button>
        </div>

        <div className="border-b border-[var(--border-subtle)] p-2">
          <button
            type="button"
            onClick={openQuickCapture}
            aria-label="Quick Capture"
            title={sidebarCollapsed ? "Quick Capture (⌘K)" : undefined}
            className="flex w-full items-center justify-center gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
          >
            <Plus className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
            {!sidebarCollapsed && (
              <>
                <span className="flex-1 text-left">Quick Capture</span>
                <kbd className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 text-[10px] text-[var(--text-secondary)]">
                  ⌘K
                </kbd>
              </>
            )}
          </button>
        </div>

        <nav className="flex-1 space-y-5 overflow-y-auto px-2 py-4">
          {NAV_SECTIONS.map((section) => {
            const items = NAV_ITEMS.filter((item) => item.section === section);
            return (
              <div key={section}>
                {!sidebarCollapsed && (
                  <p className="mb-1.5 px-2.5 text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
                    {section}
                  </p>
                )}
                <ul className="space-y-0.5">
                  {items.map((item) => {
                    const Icon = item.icon;
                    const isActive = activeRoute === item.id;
                    return (
                      <li key={item.id}>
                        <button
                          type="button"
                          onClick={() => setActiveRoute(item.id)}
                          aria-current={isActive ? "page" : undefined}
                          title={sidebarCollapsed ? item.label : undefined}
                          className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-sm transition-colors ${
                            isActive
                              ? "bg-[var(--accent)] font-medium text-[var(--accent-foreground)]"
                              : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
                          }`}
                        >
                          <Icon className="h-4 w-4 shrink-0" />
                          {!sidebarCollapsed && <span>{item.label}</span>}
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            );
          })}
        </nav>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <GlobalTimerBar />
        <main className="flex-1 overflow-y-auto p-8">{children}</main>
      </div>
      <QuickCaptureModal />
      <SwitchTimerModal />
      <TaskTimeLogsDrawer />
      <RecurringSeriesFormModal />
      <RecurringEditScopeModal />
    </div>
  );
}

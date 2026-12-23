import { PanelLeftClose, PanelLeftOpen, Plus, Search } from "lucide-react";
import type { MouseEvent, ReactNode } from "react";
import { IconButton } from "../../components/ui";
import { CommandPalette } from "../../features/command-palette/CommandPalette";
import { QuickCaptureModal } from "../../features/inbox/QuickCaptureModal";
import { RecurringEditScopeModal } from "../../features/recurrence/RecurringEditScopeModal";
import { RecurringSeriesFormModal } from "../../features/recurrence/RecurringSeriesFormModal";
import { GlobalTimerBar } from "../../features/timer/GlobalTimerBar";
import { UpdateAvailableBanner } from "../../features/updates/UpdateAvailableBanner";
import { SwitchTimerModal } from "../../features/timer/SwitchTimerModal";
import { TaskTimeLogsDrawer } from "../../features/timer/TaskTimeLogsDrawer";
import { NAV_ITEMS, NAV_SECTIONS } from "../navigation/nav-items";
import { useGlobalShortcuts } from "../shortcuts/shortcuts";
import { useUiStore } from "../../stores/ui-store";

function openNativePicker({ target }: MouseEvent<HTMLDivElement>) {
  if (!(target instanceof HTMLInputElement) || target.disabled || target.readOnly) return;
  if (target.type !== "date" && target.type !== "time") return;
  try {
    target.showPicker?.();
  } catch (error) {
    // Some webviews restrict programmatic pickers. Keep native input handling active.
    if (!(error instanceof DOMException)) throw error;
  }
}

export function AppShell({ children }: { children: ReactNode }) {
  useGlobalShortcuts();
  const activeRoute = useUiStore((s) => s.activeRoute);
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const openCommandPalette = useUiStore((s) => s.openCommandPalette);
  const openQuickCapture = useUiStore((s) => s.openQuickCapture);

  return (
    <div onClickCapture={openNativePicker} className="flex h-screen w-screen overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <aside
        aria-label="Primary Navigation"
        className={`flex shrink-0 select-none flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] transition-[width] duration-[var(--duration-normal)] ease-[var(--ease-standard)] ${
          sidebarCollapsed ? "w-16" : "w-60"
        }`}
      >
        <div className="flex h-12 items-center justify-between border-b border-[var(--border-subtle)] px-3">
          {!sidebarCollapsed && (
            <div className="flex items-center gap-2 px-1">
              <span className="inline-block h-2.5 w-2.5 rounded-full bg-[var(--accent)]" />
              <span className="text-sm font-semibold tracking-tight">Morrow</span>
            </div>
          )}
          <IconButton
            size="sm"
            onClick={toggleSidebar}
            aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
          >
            {sidebarCollapsed ? <PanelLeftOpen className="h-4 w-4" /> : <PanelLeftClose className="h-4 w-4" />}
          </IconButton>
        </div>

        <div className="space-y-1.5 border-b border-[var(--border-subtle)] p-2">
          <button
            type="button"
            onClick={openCommandPalette}
            aria-label="Command Palette"
            title={sidebarCollapsed ? "Command Palette (⌘K)" : undefined}
            className="flex w-full items-center justify-center gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-secondary)] transition-[background-color,border-color,color,transform] duration-[var(--duration-fast)] ease-[var(--ease-standard)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] active:scale-[0.99]"
          >
            <Search className="h-3.5 w-3.5 shrink-0" />
            {!sidebarCollapsed && (
              <>
                <span className="flex-1 text-left">Commands</span>
                <kbd className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                  ⌘K
                </kbd>
              </>
            )}
          </button>
          <button
            type="button"
            onClick={openQuickCapture}
            aria-label="Quick Capture"
            title={sidebarCollapsed ? "Quick Capture (⌘N)" : undefined}
            className="flex w-full items-center justify-center gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] shadow-[var(--shadow-xs)] transition-[background-color,border-color,transform] duration-[var(--duration-fast)] ease-[var(--ease-standard)] hover:bg-[var(--bg-hover)] hover:border-[var(--border-strong)] active:scale-[0.99]"
          >
            <Plus className="h-3.5 w-3.5 shrink-0 text-[var(--accent)]" />
            {!sidebarCollapsed && (
              <>
                <span className="flex-1 text-left">Quick Capture</span>
                <kbd className="rounded bg-[var(--bg-muted)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                  ⌘N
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
                  <p className="mb-1.5 px-2.5 text-[11px] font-medium uppercase tracking-wider text-[var(--text-muted)]">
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
                          className={`flex w-full items-center gap-2.5 rounded-[var(--radius-md)] px-2.5 py-1.5 text-left text-sm transition-[background-color,color,transform] duration-[var(--duration-fast)] ease-[var(--ease-standard)] active:scale-[0.99] ${
                            isActive
                              ? "bg-[var(--accent)] font-medium text-[var(--accent-foreground)] shadow-[var(--shadow-xs)]"
                              : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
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
        <UpdateAvailableBanner />
        <main className="flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8">
          <div key={activeRoute} className="morrow-route-enter">
            {children}
          </div>
        </main>
      </div>
      <CommandPalette />
      <QuickCaptureModal />
      <SwitchTimerModal />
      <TaskTimeLogsDrawer />
      <RecurringSeriesFormModal />
      <RecurringEditScopeModal />
    </div>
  );
}

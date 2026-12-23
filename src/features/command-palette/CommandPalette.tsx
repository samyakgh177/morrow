import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  BookOpen,
  CalendarPlus,
  CheckCircle2,
  Compass,
  FilePlus2,
  FolderPlus,
  PanelLeft,
  Plus,
  Repeat,
  Search,
  Sparkles,
  Square,
  Target,
  Timer,
  X,
} from "lucide-react";
import { NAV_ITEMS, type NavRouteId } from "../../app/navigation/nav-items";
import { useLogicalTodayQuery } from "../../features/tasks/task-queries";
import {
  useActiveTimerQuery,
  useStopActiveTimerMutation,
} from "../../features/timer/timer-queries";
import { useUiStore } from "../../stores/ui-store";

export type CommandGroup = "Navigation" | "Actions";

export interface PaletteCommand {
  id: string;
  group: CommandGroup;
  label: string;
  description: string;
  keywords: string[];
  shortcut?: string;
  icon: ReactNode;
  modalRoute?: NavRouteId;
  run: () => void;
}

function getLocalIsoDate(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

function matchesCommand(cmd: PaletteCommand, query: string): boolean {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed) return true;
  const tokens = trimmed.split(/\s+/);
  const haystack = `${cmd.label} ${cmd.description} ${cmd.keywords.join(" ")}`.toLowerCase();
  return tokens.every((token) => haystack.includes(token));
}

function HighlightMatch({ text, query }: { text: string; query: string }) {
  const trimmed = query.trim();
  if (!trimmed) return <>{text}</>;
  const firstToken = trimmed.split(/\s+/)[0];
  if (!firstToken) return <>{text}</>;
  const idx = text.toLowerCase().indexOf(firstToken.toLowerCase());
  if (idx === -1) return <>{text}</>;

  const before = text.slice(0, idx);
  const match = text.slice(idx, idx + firstToken.length);
  const after = text.slice(idx + firstToken.length);
  return (
    <>
      {before}
      <mark className="rounded-xs bg-[var(--accent-subtle)] px-0.5 text-[var(--text-primary)]">
        {match}
      </mark>
      {after}
    </>
  );
}

export function CommandPalette() {
  const isOpen = useUiStore((s) => s.commandPaletteOpen);
  const closeCommandPalette = useUiStore((s) => s.closeCommandPalette);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const openQuickCapture = useUiStore((s) => s.openQuickCapture);
  const requestCreateNote = useUiStore((s) => s.requestCreateNote);
  const openHabitModal = useUiStore((s) => s.openHabitModal);
  const openCalendarEventModal = useUiStore((s) => s.openCalendarEventModal);
  const openRecurringModal = useUiStore((s) => s.openRecurringModal);
  const openGoalModal = useUiStore((s) => s.openGoalModal);
  const openProjectModal = useUiStore((s) => s.openProjectModal);
  const openAreaModal = useUiStore((s) => s.openAreaModal);
  const openPlanModal = useUiStore((s) => s.openPlanModal);

  const { data: activeTimer } = useActiveTimerQuery();
  const stopTimerMutation = useStopActiveTimerMutation();
  const { data: logicalToday } = useLogicalTodayQuery();

  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const optionRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const wasOpenRef = useRef(false);

  useEffect(() => {
    if (isOpen && !wasOpenRef.current) {
      previousFocusRef.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
      setQuery("");
      setSelectedIndex(0);
      queueMicrotask(() => {
        inputRef.current?.focus();
      });
    } else if (!isOpen && wasOpenRef.current) {
      const prev = previousFocusRef.current;
      previousFocusRef.current = null;
      if (prev && prev.isConnected) {
        queueMicrotask(() => prev.focus());
      }
    }
    wasOpenRef.current = isOpen;
  }, [isOpen]);

  const commandsList = useMemo<PaletteCommand[]>(() => {
    const defaultDate = logicalToday ?? getLocalIsoDate();
    const navShortcutMap: Partial<Record<string, string>> = {
      today: "⌘1",
      upcoming: "⌘2",
      calendar: "⌘3",
      settings: "⌘,",
    };

    const navCommands: PaletteCommand[] = NAV_ITEMS.map((item) => {
      const Icon = item.icon;
      return {
        id: `nav-${item.id}`,
        group: "Navigation",
        label: item.label,
        description: item.description,
        keywords: [item.id, item.section, item.milestoneLabel],
        shortcut: navShortcutMap[item.id],
        icon: <Icon className="h-4 w-4 text-[var(--text-secondary)]" />,
        run: () => setActiveRoute(item.id),
      };
    });

    const actionCommands: PaletteCommand[] = [
      {
        id: "action-quick-capture",
        group: "Actions",
        label: "Open Quick Capture",
        description: "Capture a task, idea, note, or reminder into Inbox",
        keywords: ["capture", "inbox", "add", "quick"],
        shortcut: "⌘N",
        icon: <Sparkles className="h-4 w-4 text-[var(--accent)]" />,
        run: () => openQuickCapture(),
      },
      {
        id: "action-create-task",
        group: "Actions",
        label: "Create Task",
        description: "Create a new task via Quick Capture",
        keywords: ["new task", "todo", "add task"],
        shortcut: "⌘N",
        icon: <Plus className="h-4 w-4 text-[var(--accent)]" />,
        run: () => openQuickCapture(),
      },
      {
        id: "action-create-note",
        group: "Actions",
        label: "Create Note",
        description: "Open Notes and start a new Markdown note",
        keywords: ["new note", "markdown", "write"],
        shortcut: "⌘⇧N",
        icon: <FilePlus2 className="h-4 w-4 text-[var(--accent)]" />,
        run: () => requestCreateNote(),
      },
      {
        id: "action-create-habit",
        group: "Actions",
        label: "Create Habit",
        description: "Add a new daily or scheduled habit",
        keywords: ["new habit", "streak", "routine"],
        icon: <CheckCircle2 className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "habits",
        run: () => openHabitModal({ mode: "create" }),
      },
      {
        id: "action-create-event",
        group: "Actions",
        label: "Create Calendar Event",
        description: "Schedule a new standalone calendar event",
        keywords: ["new event", "meeting", "schedule", "calendar"],
        icon: <CalendarPlus className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "calendar",
        run: () => openCalendarEventModal({ mode: "create", defaultDate }),
      },
      {
        id: "action-create-recurring",
        group: "Actions",
        label: "Create Recurring Task",
        description: "Define a repeating task series",
        keywords: ["repeat", "recurring", "series"],
        icon: <Repeat className="h-4 w-4 text-[var(--accent)]" />,
        run: () => openRecurringModal({ mode: "create" }),
      },
      {
        id: "action-create-goal",
        group: "Actions",
        label: "Create Goal",
        description: "Define a new outcome with milestones",
        keywords: ["new goal", "objective", "target"],
        icon: <Target className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "goals",
        run: () => openGoalModal({ mode: "create" }),
      },
      {
        id: "action-create-project",
        group: "Actions",
        label: "Create Project",
        description: "Create a new project container",
        keywords: ["new project", "folder"],
        icon: <FolderPlus className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "projects",
        run: () => openProjectModal({ mode: "create" }),
      },
      {
        id: "action-create-area",
        group: "Actions",
        label: "Create Area",
        description: "Create a new life or work domain",
        keywords: ["new area", "domain"],
        icon: <Compass className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "areas",
        run: () => openAreaModal({ mode: "create" }),
      },
      {
        id: "action-create-plan",
        group: "Actions",
        label: "Create Learning Plan",
        description: "Start a structured multi-day learning plan",
        keywords: ["new plan", "curriculum", "study"],
        icon: <BookOpen className="h-4 w-4 text-[var(--accent)]" />,
        modalRoute: "plans",
        run: () => openPlanModal({ mode: "create" }),
      },
      ...(activeTimer
        ? [
            {
              id: "action-stop-timer",
              group: "Actions" as const,
              label: "Stop Active Timer",
              description: `Stop focus timer for "${activeTimer.taskTitle}"`,
              keywords: ["timer", "focus", "stop", "time tracking", "pause"],
              icon: <Square className="h-4 w-4 text-[var(--danger-text)]" />,
              run: () => stopTimerMutation.mutate(null),
            },
          ]
        : [
            {
              id: "action-time-tracking",
              group: "Actions" as const,
              label: "Go to Time Tracking (Today)",
              description: "Open Today to start a focus timer on any task",
              keywords: ["timer", "focus", "time tracking", "start"],
              icon: <Timer className="h-4 w-4 text-[var(--text-secondary)]" />,
              run: () => setActiveRoute("today"),
            },
          ]),
      {
        id: "action-toggle-sidebar",
        group: "Actions",
        label: "Toggle Sidebar",
        description: "Expand or collapse the navigation sidebar",
        keywords: ["sidebar", "collapse", "expand", "layout"],
        icon: <PanelLeft className="h-4 w-4 text-[var(--text-secondary)]" />,
        run: () => toggleSidebar(),
      },
    ];

    return [...navCommands, ...actionCommands];
  }, [
    activeTimer,
    logicalToday,
    openAreaModal,
    openCalendarEventModal,
    openGoalModal,
    openHabitModal,
    openPlanModal,
    openProjectModal,
    openQuickCapture,
    openRecurringModal,
    requestCreateNote,
    setActiveRoute,
    stopTimerMutation,
    toggleSidebar,
  ]);

  const filteredCommands = useMemo(
    () => commandsList.filter((cmd) => matchesCommand(cmd, query)),
    [commandsList, query],
  );

  const navResults = useMemo(
    () => filteredCommands.filter((c) => c.group === "Navigation"),
    [filteredCommands],
  );
  const actionResults = useMemo(
    () => filteredCommands.filter((c) => c.group === "Actions"),
    [filteredCommands],
  );
  const orderedResults = useMemo(
    () => [...navResults, ...actionResults],
    [navResults, actionResults],
  );

  useEffect(() => {
    if (selectedIndex >= orderedResults.length) {
      setSelectedIndex(0);
    }
  }, [orderedResults.length, selectedIndex]);

  useEffect(() => {
    const activeEl = optionRefs.current[selectedIndex];
    if (activeEl && typeof activeEl.scrollIntoView === "function") {
      activeEl.scrollIntoView({ block: "nearest" });
    }
  }, [selectedIndex]);

  if (!isOpen) return null;

  const activeCommand = orderedResults[selectedIndex];
  const activeOptionId = activeCommand ? `cmd-option-${activeCommand.id}` : undefined;

  const executeCommand = (cmd: PaletteCommand) => {
    closeCommandPalette();
    if (cmd.modalRoute) setActiveRoute(cmd.modalRoute);
    cmd.run();
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeCommandPalette();
      return;
    }

    if ((e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      e.stopPropagation();
      closeCommandPalette();
      return;
    }

    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (orderedResults.length > 0) {
        setSelectedIndex((prev) => (prev + 1) % orderedResults.length);
      }
      return;
    }

    if (e.key === "ArrowUp") {
      e.preventDefault();
      if (orderedResults.length > 0) {
        setSelectedIndex((prev) => (prev - 1 + orderedResults.length) % orderedResults.length);
      }
      return;
    }

    if (e.key === "Enter" && activeCommand) {
      e.preventDefault();
      executeCommand(activeCommand);
    }
  };

  const renderGroup = (title: CommandGroup, items: PaletteCommand[], startOffset: number) => {
    if (items.length === 0) return null;
    return (
      <div className="py-1.5">
        <div className="px-3 py-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {title}
        </div>
        {items.map((cmd, i) => {
          const flatIndex = startOffset + i;
          const isSelected = flatIndex === selectedIndex;
          return (
            <button
              key={cmd.id}
              ref={(el) => {
                optionRefs.current[flatIndex] = el;
              }}
              id={`cmd-option-${cmd.id}`}
              type="button"
              role="option"
              aria-selected={isSelected}
              onMouseEnter={() => setSelectedIndex(flatIndex)}
              onClick={() => executeCommand(cmd)}
              className={`flex w-full items-center gap-3 rounded-[var(--radius-md)] px-3 py-2 text-left text-sm transition-colors duration-[var(--duration-fast)] ${
                isSelected
                  ? "bg-[var(--accent-subtle)] text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              <span className="shrink-0">{cmd.icon}</span>
              <span className="min-w-0 flex-1">
                <span className="block truncate font-medium text-[var(--text-primary)]">
                  <HighlightMatch text={cmd.label} query={query} />
                </span>
                <span className="block truncate text-xs text-[var(--text-secondary)]">
                  {cmd.description}
                </span>
              </span>
              {cmd.shortcut && (
                <kbd className="shrink-0 rounded bg-[var(--bg-muted)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                  {cmd.shortcut}
                </kbd>
              )}
            </button>
          );
        })}
      </div>
    );
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
      onKeyDown={handleKeyDown}
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          closeCommandPalette();
        }
      }}
      className="morrow-fade-in fixed inset-0 z-50 flex items-start justify-center bg-[var(--bg-overlay)] p-4 pt-20"
    >
      <div className="morrow-dialog-enter w-full max-w-xl overflow-hidden rounded-[var(--radius-xl)] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] shadow-[var(--shadow-lg)]">
        <div className="flex items-center gap-2.5 border-b border-[var(--border-subtle)] px-3.5 py-3">
          <Search className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
          <input
            ref={inputRef}
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="command-palette-listbox"
            aria-activedescendant={activeOptionId}
            aria-label="Search commands"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            placeholder="Type a command or jump to a view…"
            className="min-w-0 flex-1 bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <button
            type="button"
            onClick={closeCommandPalette}
            aria-label="Close command palette"
            className="rounded-[var(--radius-sm)] p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div aria-live="polite" className="sr-only">
          {orderedResults.length === 0
            ? "No matching commands"
            : `${orderedResults.length} command${orderedResults.length === 1 ? "" : "s"} available`}
        </div>

        <div
          id="command-palette-listbox"
          role="listbox"
          aria-label="Commands"
          className="max-h-80 overflow-y-auto px-2 py-1"
        >
          {orderedResults.length === 0 ? (
            <div className="px-4 py-8 text-center text-sm text-[var(--text-secondary)]">
              <p className="font-medium text-[var(--text-primary)]">
                No commands matching &ldquo;{query}&rdquo;
              </p>
              <p className="mt-1 text-xs text-[var(--text-muted)]">
                Try searching for a page like Today, Notes, or an action like Create Habit.
              </p>
            </div>
          ) : (
            <>
              {renderGroup("Navigation", navResults, 0)}
              {renderGroup("Actions", actionResults, navResults.length)}
            </>
          )}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2 text-[11px] text-[var(--text-muted)]">
          <span>↑↓ Navigate · ↵ Run · Esc Close</span>
          <span>⌘K Toggle · ⌘N Quick Capture</span>
        </div>
      </div>
    </div>
  );
}

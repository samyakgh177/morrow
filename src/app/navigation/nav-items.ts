import {
  BookOpen,
  Calendar,
  CalendarClock,
  CheckCircle2,
  Compass,
  FileText,
  FolderKanban,
  History,
  Inbox,
  NotebookPen,
  Repeat,
  Settings,
  Sun,
  Target,
  type LucideIcon,
} from "lucide-react";

export type NavRouteId =
  | "today"
  | "upcoming"
  | "recurring"
  | "calendar"
  | "inbox"
  | "notes"
  | "habits"
  | "goals"
  | "projects"
  | "areas"
  | "plans"
  | "history"
  | "journal"
  | "settings";

export type NavSection = "Daily" | "Organize" | "Review" | "System";

export interface NavItem {
  id: NavRouteId;
  label: string;
  section: NavSection;
  icon: LucideIcon;
  milestoneLabel: string;
  description: string;
}

export const NAV_ITEMS: readonly NavItem[] = [
  {
    id: "today",
    label: "Today",
    section: "Daily",
    icon: Sun,
    milestoneLabel: "Milestone 2",
    description: "Daily execution dashboard with timeline, rollover, recurring tasks, habits, and focus timer.",
  },
  {
    id: "upcoming",
    label: "Upcoming",
    section: "Daily",
    icon: CalendarClock,
    milestoneLabel: "Milestone 2",
    description: "Forward-looking schedule of manual tasks, upcoming recurrences, and calendar events.",
  },
  {
    id: "recurring",
    label: "Recurring",
    section: "Daily",
    icon: Repeat,
    milestoneLabel: "Milestone 4",
    description: "Manage recurring task series, frequencies, missed policies, and pause/resume controls.",
  },
  {
    id: "calendar",
    label: "Calendar",
    section: "Daily",
    icon: Calendar,
    milestoneLabel: "Milestone 5",
    description: "Day, Week, and Month views uniting scheduled tasks, events, and habit indicators.",
  },
  {
    id: "inbox",
    label: "Inbox",
    section: "Daily",
    icon: Inbox,
    milestoneLabel: "Milestone 2",
    description: "Frictionless Quick Capture triage and conversion into tasks, notes, projects, goals, or events.",
  },
  {
    id: "notes",
    label: "Notes",
    section: "Daily",
    icon: FileText,
    milestoneLabel: "Milestone 2",
    description: "Lightweight Markdown notes linked across Inbox, Areas, Projects, and Goals.",
  },
  {
    id: "habits",
    label: "Habits",
    section: "Daily",
    icon: CheckCircle2,
    milestoneLabel: "Milestone 6",
    description: "Boolean, numeric, and duration habits with rest days and frequency-aware streaks.",
  },
  {
    id: "goals",
    label: "Goals",
    section: "Organize",
    icon: Target,
    milestoneLabel: "Milestone 7",
    description: "Long-term outcomes with milestones and derived progress tracking.",
  },
  {
    id: "projects",
    label: "Projects",
    section: "Organize",
    icon: FolderKanban,
    milestoneLabel: "Milestone 7",
    description: "Defined collections of related work linked to areas and goals.",
  },
  {
    id: "areas",
    label: "Areas",
    section: "Organize",
    icon: Compass,
    milestoneLabel: "Milestone 7",
    description: "Ongoing life domains organizing goals, projects, habits, and notes.",
  },
  {
    id: "plans",
    label: "Plans",
    section: "Organize",
    icon: BookOpen,
    milestoneLabel: "Milestone 8",
    description: "Structured multi-day learning plans with independent sessions and historical snapshots.",
  },
  {
    id: "history",
    label: "History",
    section: "Review",
    icon: History,
    milestoneLabel: "Milestone 9",
    description: "Immutable cross-domain operational archive by logical date.",
  },
  {
    id: "journal",
    label: "Journal",
    section: "Review",
    icon: NotebookPen,
    milestoneLabel: "Milestone 9",
    description: "Daily reflection reviews and linked Markdown notes.",
  },
  {
    id: "settings",
    label: "Settings",
    section: "System",
    icon: Settings,
    milestoneLabel: "Milestone 1",
    description: "Configure appearance, logical-day boundary, defaults, and database behaviour.",
  },
];

export const NAV_SECTIONS: readonly NavSection[] = ["Daily", "Organize", "Review", "System"];

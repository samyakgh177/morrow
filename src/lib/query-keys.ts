import type { DataDomain } from "./bindings";

export const queryKeys = {
  settings: ["settings"] as const,
  logicalToday: ["logicalToday"] as const,
  tasks: ["tasks"] as const,
  pendingRollover: ["tasks", "pendingRollover"] as const,
  recurrence: ["recurrence"] as const,
  pendingMissedPrompts: ["recurrence", "pendingMissed"] as const,
  timer: ["timer"] as const,
  activeTimer: ["timer", "active"] as const,
  taskTimeSummary: (taskId: string) => ["timer", "task", taskId] as const,
  inbox: ["inbox"] as const,
  inboxActivity: (id: string) => ["inbox", "activity", id] as const,
  notes: ["notes"] as const,
  noteActivity: (id: string) => ["notes", "activity", id] as const,
  calendar: ["calendar"] as const,
  calendarRange: (startDate: string, endDate: string, includeDeleted = false) =>
    ["calendar", "range", startDate, endDate, includeDeleted] as const,
  calendarActivity: (id: string) => ["calendar", "activity", id] as const,
  habits: ["habits"] as const,
  habitsWithProgress: ["habits", "withProgress"] as const,
  habitsForDate: (date: string) => ["habits", "forDate", date] as const,
  habitProgress: (habitId: string) => ["habits", "progress", habitId] as const,
  habitLogs: (
    habitId: string,
    dateFrom?: string,
    dateTo?: string,
    includeDeleted = false,
  ) => ["habits", "logs", habitId, dateFrom ?? "", dateTo ?? "", includeDeleted] as const,
  habitActivity: (habitId: string) => ["habits", "activity", habitId] as const,
  areas: ["areas"] as const,
  goals: ["goals"] as const,
  goalDetail: (goalId: string) => ["goals", "detail", goalId] as const,
  milestones: ["milestones"] as const,
  milestonesForGoal: (goalId: string) => ["milestones", "goal", goalId] as const,
  projects: ["projects"] as const,
  projectDetail: (projectId: string) => ["projects", "detail", projectId] as const,
  organizationActivityRoot: (entityType: string) =>
    ["organizationActivity", entityType] as const,
  organizationActivity: (entityType: string, entityId: string) =>
    ["organizationActivity", entityType, entityId] as const,
  plans: ["plans"] as const,
  planCurriculum: (planId: string, includeDeleted = false) =>
    ["plans", "curriculum", planId, includeDeleted] as const,
  planActivity: (planId: string) => ["plans", "activity", planId] as const,
  activePlanSessions: ["plans", "activeSessions"] as const,
  planEnrollments: (planId: string | null) =>
    ["plans", "enrollments", planId ?? "all"] as const,
  enrollmentSessions: (enrollmentId: string) =>
    ["plans", "enrollmentSessions", enrollmentId] as const,
  planSessionDetail: (sessionId: string) => ["plans", "sessionDetail", sessionId] as const,
  backups: ["backups"] as const,
  journal: ["journal"] as const,
  journalReview: (date: string) => ["journal", "review", date] as const,
  journalRecent: ["journal", "recent"] as const,
  journalReviewNotes: (reviewId: string) => ["journal", "notes", reviewId] as const,
  history: ["history"] as const,
};

export function queryRootsForDomain(domain: DataDomain): readonly (readonly string[])[] {
  switch (domain) {
    case "settings":
      return [queryKeys.settings, queryKeys.logicalToday];
    case "tasks":
      return [queryKeys.tasks];
    case "inbox":
      return [queryKeys.inbox];
    case "notes":
      return [queryKeys.notes];
    case "recurrence":
      return [queryKeys.recurrence];
    case "timer":
      return [queryKeys.timer];
    case "calendar":
      return [queryKeys.calendar];
    case "habits":
      return [queryKeys.habits];
    case "areas":
      return [queryKeys.areas, queryKeys.organizationActivityRoot("area")];
    case "goals":
      return [queryKeys.goals, queryKeys.organizationActivityRoot("goal")];
    case "milestones":
      return [
        queryKeys.milestones,
        queryKeys.goals,
        queryKeys.organizationActivityRoot("milestone"),
      ];
    case "projects":
      return [queryKeys.projects, queryKeys.organizationActivityRoot("project")];
    case "plans":
      return [queryKeys.plans];
    case "journal":
      return [queryKeys.journal, queryKeys.notes];
    case "history":
      return [queryKeys.history];
    default:
      return [[domain]];
  }
}

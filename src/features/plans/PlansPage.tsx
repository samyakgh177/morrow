import { useState } from "react";
import {
  Archive,
  ArchiveRestore,
  BookOpen,
  CheckCircle2,
  Download,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  Trash2,
  Upload,
} from "lucide-react";
import {
  AlertBanner,
  Button,
  Card,
  EmptyState,
  Input,
  LoadingState,
  PageHeader,
  SegmentedControl,
} from "../../components/ui";
import type { PlanStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import {
  useAreasQuery,
  useGoalsQuery,
  useProjectsQuery,
} from "../organization/organization-queries";
import { PlanDetailDrawer } from "./PlanDetailDrawer";
import { PlanEditorView } from "./PlanEditorView";
import { PlanFormModal } from "./PlanFormModal";
import { PlanImportModal } from "./PlanImportModal";
import { PlanSessionDrawer } from "./PlanSessionDrawer";
import {
  useDeletePlanMutation,
  useExportPlanCsvMutation,
  useExportPlanJsonMutation,
  usePlanEnrollmentsQuery,
  usePlansQuery,
  useRestorePlanMutation,
  useUpdatePlanMutation,
} from "./plan-queries";

function downloadPlanFile(filename: string, content: string, mimeType: string) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
}

function toSafeFilenameSlug(title: string): string {
  const slug = title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "learning-plan";
}

const STATUS_TABS: { value: PlanStatus | "all"; label: string }[] = [
  { value: "all", label: "All" },
  { value: "draft", label: "Draft" },
  { value: "ready", label: "Ready" },
  { value: "archived", label: "Archived" },
];

export function PlansPage() {
  const openPlanModal = useUiStore((s) => s.openPlanModal);
  const openPlanEditor = useUiStore((s) => s.openPlanEditor);
  const openPlanDetail = useUiStore((s) => s.openPlanDetail);
  const editingPlanId = useUiStore((s) => s.editingPlanId);

  const [statusFilter, setStatusFilter] = useState<PlanStatus | "all">("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [importModalOpen, setImportModalOpen] = useState(false);

  const {
    data: plans = [],
    isLoading,
    error,
    refetch,
  } = usePlansQuery({
    status: statusFilter === "all" ? undefined : statusFilter,
    includeDeleted,
  });

  const { data: areas = [] } = useAreasQuery({ includeDeleted: true });
  const { data: projects = [] } = useProjectsQuery({ includeDeleted: true });
  const { data: goals = [] } = useGoalsQuery({ includeDeleted: true });
  const { data: enrollments = [] } = usePlanEnrollmentsQuery(null);

  const areaById = new Map(areas.map((a) => [a.id, a.name]));
  const projectById = new Map(projects.map((p) => [p.project.id, p.project.name]));
  const goalById = new Map(goals.map((g) => [g.goal.id, g.goal.title]));
  const liveEnrollmentByPlanId = new Map(
    enrollments
      .filter((e) => e.enrollment.status === "active" || e.enrollment.status === "paused")
      .map((e) => [e.enrollment.planId, e]),
  );

  const updateMutation = useUpdatePlanMutation();
  const deleteMutation = useDeletePlanMutation();
  const restoreMutation = useRestorePlanMutation();
  const exportJsonMutation = useExportPlanJsonMutation();
  const exportCsvMutation = useExportPlanCsvMutation();

  if (editingPlanId) {
    return (
      <>
        <PlanEditorView planId={editingPlanId} />
        <PlanFormModal />
        <PlanDetailDrawer />
        <PlanSessionDrawer />
      </>
    );
  }

  const normalizedSearch = searchQuery.trim().toLowerCase();
  const filteredPlans = normalizedSearch
    ? plans.filter(
        (p) =>
          p.title.toLowerCase().includes(normalizedSearch) ||
          (p.description ?? "").toLowerCase().includes(normalizedSearch),
      )
    : plans;

  const handleAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Plan action failed."));
    }
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl">
        <LoadingState label="Loading Learning Plans…" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="mx-auto max-w-4xl">
        <AlertBanner tone="danger" onRetry={() => void refetch()}>
          {getErrorMessage(error, "Failed to load learning plans.")}
        </AlertBanner>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-4xl space-y-6">
      <PageHeader
        title="Learning Plans"
        description="Design structured multi-day curricula with phases, tasks, and learning resources."
        actions={
          <>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setImportModalOpen(true)}
            >
              <Upload className="h-3.5 w-3.5" />
              Import Plan
            </Button>
            <Button
              variant="primary"
              size="sm"
              onClick={() => openPlanModal({ mode: "create" })}
            >
              <Plus className="h-3.5 w-3.5" />
              New Plan
            </Button>
          </>
        }
      />

      <Card padding="sm" className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2.5">
          <SegmentedControl
            label="Plan status filter"
            value={statusFilter}
            options={STATUS_TABS}
            onChange={setStatusFilter}
          />

          <Input
            type="search"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search plans…"
            aria-label="Search plans"
            className="min-w-44 flex-1"
          />
        </div>

        <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={includeDeleted}
            onChange={(e) => setIncludeDeleted(e.target.checked)}
            className="accent-[var(--accent)]"
          />
          Show deleted
        </label>
      </Card>

      {statusMessage && <AlertBanner tone="success">{statusMessage}</AlertBanner>}

      {actionError && <AlertBanner tone="danger">{actionError}</AlertBanner>}

      {filteredPlans.length === 0 ? (
        <EmptyState
          icon={<BookOpen className="h-4 w-4" />}
          title="No plans match this view"
          description="Create a learning plan to organize phases, days, tasks, and resources."
        />
      ) : (
        <ul className="space-y-2.5">
          {filteredPlans.map((plan) => {
            const isDeleted = Boolean(plan.deletedAt);
            const areaName = plan.areaId ? areaById.get(plan.areaId) : undefined;
            const projectName = plan.projectId ? projectById.get(plan.projectId) : undefined;
            const goalName = plan.goalId ? goalById.get(plan.goalId) : undefined;
            const liveEnrollment = liveEnrollmentByPlanId.get(plan.id);

            return (
              <li
                key={plan.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                <button
                  type="button"
                  onClick={() => openPlanEditor(plan.id)}
                  className="min-w-0 flex-1 text-left"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium text-[var(--text-primary)]">{plan.title}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[11px] font-medium capitalize ${
                        isDeleted
                          ? "bg-red-500/15 text-red-700 dark:text-red-300"
                          : plan.status === "ready"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : plan.status === "archived"
                              ? "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                      }`}
                    >
                      {isDeleted ? "deleted" : plan.status}
                    </span>
                    {liveEnrollment && (
                      <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[11px] font-medium text-sky-700 dark:text-sky-300">
                        {liveEnrollment.enrollment.status === "paused" ? "Paused" : "Enrolled"} ·
                        Day {Math.min(liveEnrollment.enrollment.currentDayNumber, Math.max(liveEnrollment.totalDays, 1))} of {liveEnrollment.totalDays}
                      </span>
                    )}
                    {areaName && (
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        {areaName}
                      </span>
                    )}
                    {projectName && (
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        {projectName}
                      </span>
                    )}
                    {goalName && (
                      <span className="rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                        {goalName}
                      </span>
                    )}
                  </div>
                  {plan.description && (
                    <p className="mt-1 line-clamp-1 text-xs text-[var(--text-secondary)]">
                      {plan.description}
                    </p>
                  )}
                  <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                    Updated {plan.updatedAt.slice(0, 10)}
                  </p>
                </button>

                <div className="flex items-center gap-1.5">
                  {!isDeleted ? (
                    <>
                      <button
                        type="button"
                        onClick={() => openPlanDetail(plan.id)}
                        aria-label={`Manage ${plan.title}`}
                        className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Play className="h-3 w-3" />
                        {liveEnrollment ? "Sessions" : "Study"}
                      </button>
                      <button
                        type="button"
                        disabled={exportJsonMutation.isPending}
                        onClick={() =>
                          handleAction(async () => {
                            const json = await exportJsonMutation.mutateAsync(plan.id);
                            downloadPlanFile(
                              `${toSafeFilenameSlug(plan.title)}.json`,
                              json,
                              "application/json",
                            );
                            setStatusMessage(`Exported "${plan.title}" as JSON.`);
                          })
                        }
                        aria-label={`Export ${plan.title} JSON`}
                        className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
                      >
                        <Download className="h-3 w-3" />
                        JSON
                      </button>
                      <button
                        type="button"
                        disabled={exportCsvMutation.isPending}
                        onClick={() =>
                          handleAction(async () => {
                            const csv = await exportCsvMutation.mutateAsync(plan.id);
                            downloadPlanFile(
                              `${toSafeFilenameSlug(plan.title)}.csv`,
                              csv,
                              "text/csv",
                            );
                            setStatusMessage(`Exported "${plan.title}" as CSV.`);
                          })
                        }
                        aria-label={`Export ${plan.title} CSV`}
                        className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
                      >
                        <Download className="h-3 w-3" />
                        CSV
                      </button>
                      {plan.status === "draft" && (
                        <button
                          type="button"
                          onClick={() =>
                            handleAction(() =>
                              updateMutation.mutateAsync({
                                id: plan.id,
                                expectedVersion: plan.version,
                                status: "ready",
                              }),
                            )
                          }
                          aria-label={`Mark ${plan.title} ready`}
                          title="Mark Ready"
                          className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <CheckCircle2 className="h-4 w-4" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() =>
                          handleAction(() =>
                            updateMutation.mutateAsync({
                              id: plan.id,
                              expectedVersion: plan.version,
                              status: plan.status === "archived" ? "draft" : "archived",
                            }),
                          )
                        }
                        aria-label={
                          plan.status === "archived"
                            ? `Unarchive ${plan.title}`
                            : `Archive ${plan.title}`
                        }
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        {plan.status === "archived" ? (
                          <ArchiveRestore className="h-4 w-4" />
                        ) : (
                          <Archive className="h-4 w-4" />
                        )}
                      </button>
                      <button
                        type="button"
                        onClick={() => openPlanModal({ mode: "edit", plan })}
                        aria-label={`Edit ${plan.title}`}
                        className="rounded-md p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pencil className="h-4 w-4" />
                      </button>
                      {confirmDeleteId === plan.id ? (
                        <div className="flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/10 px-2 py-1">
                          <span className="text-xs text-red-700 dark:text-red-300">
                            Delete &ldquo;{plan.title}&rdquo;?
                          </span>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() =>
                              handleAction(async () => {
                                await deleteMutation.mutateAsync({
                                  id: plan.id,
                                  expectedVersion: plan.version,
                                });
                                setConfirmDeleteId(null);
                              })
                            }
                            aria-label={`Confirm delete ${plan.title}`}
                            className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
                          >
                            Confirm
                          </button>
                          <button
                            type="button"
                            disabled={deleteMutation.isPending}
                            onClick={() => setConfirmDeleteId(null)}
                            aria-label={`Cancel delete ${plan.title}`}
                            className="text-xs text-[var(--text-secondary)] hover:underline disabled:opacity-50"
                          >
                            Cancel
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setConfirmDeleteId(plan.id)}
                          aria-label={`Delete ${plan.title}`}
                          className="rounded-md p-1.5 text-red-600 hover:bg-red-500/10 dark:text-red-400"
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      )}
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        handleAction(() =>
                          restoreMutation.mutateAsync({
                            id: plan.id,
                            expectedVersion: plan.version,
                          }),
                        )
                      }
                      aria-label={`Restore ${plan.title}`}
                      className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Restore
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <PlanFormModal />
      <PlanDetailDrawer />
      <PlanSessionDrawer />
      <PlanImportModal
        isOpen={importModalOpen}
        onClose={() => setImportModalOpen(false)}
        onImported={(title) =>
          setStatusMessage(`Imported "${title}" as draft.`)
        }
      />
    </div>
  );
}

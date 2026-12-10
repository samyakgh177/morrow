import { useState } from "react";
import {
  Archive,
  CheckCircle2,
  Flame,
  History,
  Pause,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import {
  AlertBanner,
  Badge,
  Button,
  EmptyState,
  LoadingState,
  PageHeader,
  SegmentedControl,
} from "../../components/ui";
import type { HabitPeriodState, HabitStatus } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { useUiStore } from "../../stores/ui-store";
import { useLogicalTodayQuery } from "../tasks/task-queries";
import {
  useArchiveHabitMutation,
  useDeleteHabitMutation,
  useHabitsWithProgressQuery,
  usePauseHabitMutation,
  useRestoreHabitMutation,
  useResumeHabitMutation,
} from "./habit-queries";
import { HabitDetailDrawer } from "./HabitDetailDrawer";
import { HabitFormModal } from "./HabitFormModal";
import { HabitLogModal } from "./HabitLogModal";

const PERIOD_STATE_STYLES: Record<HabitPeriodState, string> = {
  completed: "bg-[var(--success-bg)] text-[var(--success-text)]",
  rest: "bg-[var(--info-bg)] text-[var(--info-text)]",
  skipped: "bg-[var(--warning-bg)] text-[var(--warning-text)]",
  incomplete: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
};

export function HabitsPage() {
  const openHabitModal = useUiStore((s) => s.openHabitModal);
  const openHabitLogModal = useUiStore((s) => s.openHabitLogModal);
  const openHabitDetail = useUiStore((s) => s.openHabitDetail);

  const [statusFilter, setStatusFilter] = useState<HabitStatus | "all">("all");
  const [includeDeleted, setIncludeDeleted] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const { data: logicalToday } = useLogicalTodayQuery();
  const {
    data: items = [],
    isLoading,
    error,
  } = useHabitsWithProgressQuery({
    status: statusFilter === "all" ? undefined : statusFilter,
    includeDeleted,
  });

  const pauseMutation = usePauseHabitMutation();
  const resumeMutation = useResumeHabitMutation();
  const archiveMutation = useArchiveHabitMutation();
  const deleteMutation = useDeleteHabitMutation();
  const restoreMutation = useRestoreHabitMutation();

  const handleAction = async (fn: () => Promise<unknown>) => {
    setActionError(null);
    try {
      await fn();
    } catch (err) {
      setActionError(getErrorMessage(err, "Habit action failed."));
    }
  };

  if (isLoading) {
    return (
      <div className="mx-auto max-w-4xl">
        <LoadingState label="Loading Habits…" />
      </div>
    );
  }

  if (error) {
    return (
      <div className="mx-auto max-w-4xl">
        <AlertBanner tone="danger">
          {getErrorMessage(error, "Failed to load habits.")}
        </AlertBanner>
      </div>
    );
  }

  const defaultLogDate = logicalToday ?? "2026-12-10";

  return (
    <section className="mx-auto max-w-4xl space-y-6">
      <PageHeader
        title="Habits"
        description="Manage boolean, numeric, and duration habits and record daily entries."
        actions={
          <Button
            variant="primary"
            size="sm"
            onClick={() => openHabitModal({ mode: "create" })}
          >
            <Plus className="h-3.5 w-3.5" />
            New Habit
          </Button>
        }
      />

      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedControl
          label="Habit status filter"
          value={statusFilter}
          options={[
            { value: "all", label: "All" },
            { value: "active", label: "Active" },
            { value: "paused", label: "Paused" },
            { value: "archived", label: "Archived" },
          ]}
          onChange={setStatusFilter}
        />

        <label className="inline-flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={includeDeleted}
            onChange={(e) => setIncludeDeleted(e.target.checked)}
            className="accent-[var(--accent)]"
          />
          <span>Show deleted habits</span>
        </label>
      </div>

      {actionError && <AlertBanner tone="danger">{actionError}</AlertBanner>}

      {items.length === 0 ? (
        <EmptyState
          icon={<Flame className="h-4 w-4" />}
          title="No habits found for this filter"
          description="Create a habit or adjust your status filter."
        />
      ) : (
        <ul className="space-y-2.5">
          {items.map(({ habit, progress }) => {
            const isDeleted = habit.deletedAt !== null;
            return (
              <li
                key={habit.id}
                className={`flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 shadow-[var(--shadow-xs)] ${
                  isDeleted ? "opacity-60" : ""
                }`}
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-medium text-[var(--text-primary)]">
                      {habit.name}
                    </span>
                    <Badge tone="neutral" className="capitalize">
                      {habit.trackingType}
                    </Badge>
                    <Badge tone="neutral" className="capitalize">
                      {habit.frequency}
                    </Badge>
                    <Badge
                      tone={
                        isDeleted
                          ? "danger"
                          : habit.status === "active"
                            ? "accent"
                            : habit.status === "paused"
                              ? "warning"
                              : "neutral"
                      }
                      className="capitalize"
                    >
                      {isDeleted ? "deleted" : habit.status}
                    </Badge>
                  </div>

                  {habit.description && (
                    <p className="text-xs text-[var(--text-secondary)]">{habit.description}</p>
                  )}

                  <div className="flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-secondary)]">
                    <span>Starts: {habit.startDate}</span>
                    {habit.targetValue !== null && (
                      <span>
                        Target: {habit.targetValue}
                        {habit.unit ? ` ${habit.unit}` : ""}
                      </span>
                    )}
                    {habit.minThreshold !== null && (
                      <span>
                        Min: {habit.minThreshold}
                        {habit.unit ? ` ${habit.unit}` : ""}
                      </span>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 pt-0.5 text-[11px]">
                    <span className="font-medium text-[var(--text-primary)]">
                      Current streak: {progress.currentStreak}
                    </span>
                    <span className="text-[var(--text-secondary)]">
                      Best: {progress.bestStreak}
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 font-medium capitalize ${PERIOD_STATE_STYLES[progress.currentPeriod.state]}`}
                    >
                      {progress.currentPeriod.state}
                    </span>
                    <span className="text-[var(--text-secondary)]">
                      {progress.currentPeriod.completedCount}/{progress.currentPeriod.targetCount}{" "}
                      this period
                    </span>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    aria-label={`History ${habit.name}`}
                    onClick={() => openHabitDetail(habit.id)}
                    className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                  >
                    <History className="h-3.5 w-3.5" />
                    History
                  </button>
                  {isDeleted ? (
                    <button
                      type="button"
                      aria-label={`Restore ${habit.name}`}
                      onClick={() =>
                        void handleAction(() =>
                          restoreMutation.mutateAsync({
                            id: habit.id,
                            expectedVersion: habit.version,
                          }),
                        )
                      }
                      className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Restore
                    </button>
                  ) : (
                    <>
                      {habit.status !== "archived" && (
                        <button
                          type="button"
                          aria-label={`Log ${habit.name}`}
                          onClick={() =>
                            openHabitLogModal({ habit, defaultDate: defaultLogDate })
                          }
                          className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)]/15 px-2.5 py-1 text-xs font-medium text-[var(--accent)] hover:bg-[var(--accent)]/25"
                        >
                          <CheckCircle2 className="h-3.5 w-3.5" />
                          Log
                        </button>
                      )}

                      {habit.status === "active" && (
                        <button
                          type="button"
                          aria-label={`Pause ${habit.name}`}
                          onClick={() =>
                            void handleAction(() =>
                              pauseMutation.mutateAsync({
                                id: habit.id,
                                expectedVersion: habit.version,
                              }),
                            )
                          }
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Pause className="h-3.5 w-3.5" />
                          Pause
                        </button>
                      )}

                      {(habit.status === "paused" || habit.status === "archived") && (
                        <button
                          type="button"
                          aria-label={`Resume ${habit.name}`}
                          onClick={() =>
                            void handleAction(() =>
                              resumeMutation.mutateAsync({
                                id: habit.id,
                                expectedVersion: habit.version,
                              }),
                            )
                          }
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Play className="h-3.5 w-3.5" />
                          Resume
                        </button>
                      )}

                      {habit.status !== "archived" && (
                        <button
                          type="button"
                          aria-label={`Archive ${habit.name}`}
                          onClick={() =>
                            void handleAction(() =>
                              archiveMutation.mutateAsync({
                                id: habit.id,
                                expectedVersion: habit.version,
                              }),
                            )
                          }
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                        >
                          <Archive className="h-3.5 w-3.5" />
                          Archive
                        </button>
                      )}

                      <button
                        type="button"
                        aria-label={`Edit ${habit.name}`}
                        onClick={() => openHabitModal({ mode: "edit", habit })}
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                        Edit
                      </button>

                      <button
                        type="button"
                        aria-label={`Delete ${habit.name}`}
                        onClick={() =>
                          void handleAction(() =>
                            deleteMutation.mutateAsync({
                              id: habit.id,
                              expectedVersion: habit.version,
                            }),
                          )
                        }
                        className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2 py-1 text-xs text-red-700 hover:bg-red-500/10 dark:text-red-300"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Delete
                      </button>
                    </>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <HabitFormModal />
      <HabitLogModal />
      <HabitDetailDrawer habits={items.map((item) => item.habit)} />
    </section>
  );
}

import { useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { Plus } from "lucide-react";
import { z } from "zod";
import type { Priority, RolloverPolicy } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { RelationshipPickers } from "../organization/RelationshipPickers";
import { useCreateTaskMutation } from "./task-queries";

const taskCreateSchema = z.object({
  title: z.string().trim().min(1, "Task title is required"),
  scheduledDate: z.string().optional(),
  plannedStart: z
    .string()
    .regex(/^$|^([01]\d|2[0-3]):[0-5]\d$/, "Start time must use HH:MM")
    .optional(),
  plannedEnd: z
    .string()
    .regex(/^$|^([01]\d|2[0-3]):[0-5]\d$/, "End time must use HH:MM")
    .optional(),
  priority: z.enum(["low", "medium", "high", "urgent"]),
  rolloverPolicy: z.enum(["carry_forward", "ask", "never"]),
});

type TaskCreateFormValues = z.infer<typeof taskCreateSchema>;

interface TaskCreateFormProps {
  defaultScheduledDate?: string;
  defaultPriority?: Priority;
  defaultRolloverPolicy?: RolloverPolicy;
  placeholder?: string;
}

export function TaskCreateForm({
  defaultScheduledDate = "",
  defaultPriority = "medium",
  defaultRolloverPolicy = "carry_forward",
  placeholder = "Add a manual task…",
}: TaskCreateFormProps) {
  const createTask = useCreateTaskMutation();
  const [areaId, setAreaId] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [goalId, setGoalId] = useState<string | null>(null);

  const {
    register,
    handleSubmit,
    reset,
    formState: { errors },
  } = useForm<TaskCreateFormValues>({
    resolver: zodResolver(taskCreateSchema),
    defaultValues: {
      title: "",
      scheduledDate: defaultScheduledDate,
      plannedStart: "",
      plannedEnd: "",
      priority: defaultPriority,
      rolloverPolicy: defaultRolloverPolicy,
    },
  });

  useEffect(() => {
    reset({
      title: "",
      scheduledDate: defaultScheduledDate,
      plannedStart: "",
      plannedEnd: "",
      priority: defaultPriority,
      rolloverPolicy: defaultRolloverPolicy,
    });
  }, [defaultScheduledDate, defaultPriority, defaultRolloverPolicy, reset]);

  const onSubmit = async (values: TaskCreateFormValues) => {
    const trimmedDate = values.scheduledDate?.trim() ?? "";
    const trimmedStart = values.plannedStart?.trim() ?? "";
    const trimmedEnd = values.plannedEnd?.trim() ?? "";

    try {
      await createTask.mutateAsync({
        title: values.title,
        scheduledDate: trimmedDate.length > 0 ? trimmedDate : null,
        plannedStart: trimmedStart.length > 0 ? trimmedStart : null,
        plannedEnd: trimmedEnd.length > 0 ? trimmedEnd : null,
        priority: values.priority,
        rolloverPolicy: values.rolloverPolicy,
        areaId,
        projectId,
        goalId,
      });

      setAreaId(null);
      setProjectId(null);
      setGoalId(null);
      reset({
        title: "",
        scheduledDate: defaultScheduledDate,
        plannedStart: "",
        plannedEnd: "",
        priority: defaultPriority,
        rolloverPolicy: defaultRolloverPolicy,
      });
    } catch {
      // Error is displayed via createTask.error while preserving form state.
    }
  };

  return (
    <form
      onSubmit={handleSubmit(onSubmit)}
      className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
    >
      <div className="flex flex-col gap-2 sm:flex-row">
        <input
          type="text"
          aria-label="New task title"
          placeholder={placeholder}
          {...register("title")}
          className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
        />
        <button
          type="submit"
          disabled={createTask.isPending}
          className="inline-flex items-center justify-center gap-1.5 rounded-lg bg-[var(--accent)] px-4 py-2 text-sm font-medium text-[var(--accent-foreground)] disabled:opacity-50"
        >
          <Plus className="h-4 w-4" />
          {createTask.isPending ? "Adding…" : "Add Task"}
        </button>
      </div>

      <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
        <label className="flex flex-col gap-1 text-xs">
          <span className="text-[var(--text-secondary)]">Date</span>
          <input
            type="date"
            aria-label="New task date"
            {...register("scheduledDate")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="text-[var(--text-secondary)]">Start</span>
          <input
            type="text"
            aria-label="New task start time"
            placeholder="HH:MM"
            {...register("plannedStart")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="text-[var(--text-secondary)]">End</span>
          <input
            type="text"
            aria-label="New task end time"
            placeholder="HH:MM"
            {...register("plannedEnd")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="text-[var(--text-secondary)]">Priority</span>
          <select
            aria-label="New task priority"
            {...register("priority")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          >
            <option value="low">Low</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
            <option value="urgent">Urgent</option>
          </select>
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="text-[var(--text-secondary)]">Rollover</span>
          <select
            aria-label="New task rollover policy"
            {...register("rolloverPolicy")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
          >
            <option value="carry_forward">Carry forward</option>
            <option value="ask">Ask</option>
            <option value="never">Never</option>
          </select>
        </label>
      </div>

      <RelationshipPickers
        compact
        idPrefix="task-create"
        areaId={areaId}
        projectId={projectId}
        goalId={goalId}
        onAreaChange={setAreaId}
        onProjectChange={setProjectId}
        onGoalChange={setGoalId}
      />

      {(errors.title || errors.plannedStart || errors.plannedEnd || createTask.error) && (
        <p role="alert" className="text-xs text-red-600 dark:text-red-400">
          {errors.title?.message ??
            errors.plannedStart?.message ??
            errors.plannedEnd?.message ??
            getErrorMessage(createTask.error, "Failed to create task.")}
        </p>
      )}
    </form>
  );
}

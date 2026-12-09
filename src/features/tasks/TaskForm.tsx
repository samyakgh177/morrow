import { useEffect } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import type {
  Priority,
  RolloverPolicy,
  TaskExecution_Serialize,
} from "../../lib/bindings";

const dateRegex = /^\d{4}-\d{2}-\d{2}$/;
const timeRegex = /^([01]\d|2[0-3]):[0-5]\d$/;

const taskFormSchema = z
  .object({
    title: z.string().trim().min(1, "Task title is required"),
    description: z.string(),
    scheduledDate: z
      .string()
      .refine((v) => v === "" || dateRegex.test(v), "Date must use YYYY-MM-DD"),
    plannedStart: z
      .string()
      .refine((v) => v === "" || timeRegex.test(v), "Start time must use HH:MM"),
    plannedEnd: z
      .string()
      .refine((v) => v === "" || timeRegex.test(v), "End time must use HH:MM"),
    estimatedMinutes: z
      .string()
      .refine(
        (v) => v === "" || (/^\d+$/.test(v) && Number.parseInt(v, 10) > 0),
        "Estimate must be a positive whole number of minutes",
      ),
    priority: z.enum(["low", "medium", "high", "urgent"]),
    rolloverPolicy: z.enum(["carry_forward", "ask", "never"]),
    notes: z.string(),
  })
  .refine(
    (vals) =>
      vals.plannedStart === "" ||
      vals.plannedEnd === "" ||
      vals.plannedEnd >= vals.plannedStart,
    {
      message: "End time cannot be earlier than start time",
      path: ["plannedEnd"],
    },
  );

export type TaskFormSubmitValues = {
  title: string;
  description: string | null;
  scheduledDate: string | null;
  plannedStart: string | null;
  plannedEnd: string | null;
  estimatedMinutes: number | null;
  priority: Priority;
  rolloverPolicy: RolloverPolicy;
  notes: string | null;
};

type TaskFormRawValues = z.infer<typeof taskFormSchema>;

interface TaskFormProps {
  mode: "create" | "edit";
  initialTask?: TaskExecution_Serialize;
  defaultScheduledDate?: string | null;
  defaultPriority: Priority;
  defaultRolloverPolicy: RolloverPolicy;
  isSubmitting: boolean;
  errorMessage: string | null;
  onCancel: () => void;
  onSubmit: (values: TaskFormSubmitValues) => void | Promise<void>;
}

function getDefaults(props: TaskFormProps): TaskFormRawValues {
  if (props.initialTask) {
    return {
      title: props.initialTask.title,
      description: props.initialTask.description ?? "",
      scheduledDate: props.initialTask.scheduledDate ?? "",
      plannedStart: props.initialTask.plannedStart ?? "",
      plannedEnd: props.initialTask.plannedEnd ?? "",
      estimatedMinutes:
        props.initialTask.estimatedMinutes !== null
          ? String(props.initialTask.estimatedMinutes)
          : "",
      priority: props.initialTask.priority,
      rolloverPolicy: props.initialTask.rolloverPolicy,
      notes: props.initialTask.notes ?? "",
    };
  }
  return {
    title: "",
    description: "",
    scheduledDate: props.defaultScheduledDate ?? "",
    plannedStart: "",
    plannedEnd: "",
    estimatedMinutes: "",
    priority: props.defaultPriority,
    rolloverPolicy: props.defaultRolloverPolicy,
    notes: "",
  };
}

export function TaskForm(props: TaskFormProps) {
  const {
    register,
    handleSubmit,
    reset,
    formState: { errors },
  } = useForm<TaskFormRawValues>({
    resolver: zodResolver(taskFormSchema),
    defaultValues: getDefaults(props),
  });

  useEffect(() => {
    reset(getDefaults(props));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.initialTask?.id, props.mode, props.defaultScheduledDate, reset]);

  const submitForm = (raw: TaskFormRawValues) => {
    const normalizeText = (s: string) => (s.trim().length > 0 ? s.trim() : null);
    void props.onSubmit({
      title: raw.title.trim(),
      description: normalizeText(raw.description),
      scheduledDate: raw.scheduledDate === "" ? null : raw.scheduledDate,
      plannedStart: raw.plannedStart === "" ? null : raw.plannedStart,
      plannedEnd: raw.plannedEnd === "" ? null : raw.plannedEnd,
      estimatedMinutes:
        raw.estimatedMinutes === "" ? null : Number.parseInt(raw.estimatedMinutes, 10),
      priority: raw.priority,
      rolloverPolicy: raw.rolloverPolicy,
      notes: normalizeText(raw.notes),
    });
  };

  return (
    <form
      onSubmit={handleSubmit(submitForm)}
      className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xs"
    >
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold">
          {props.mode === "create" ? "New Manual Task" : "Edit Manual Task"}
        </h2>
        <button
          type="button"
          onClick={props.onCancel}
          className="text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
        >
          Cancel
        </button>
      </div>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label className="flex flex-col gap-1 text-xs sm:col-span-2">
          <span className="font-medium">Title</span>
          <input
            type="text"
            {...register("title")}
            placeholder="What needs to get done?"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
          />
          {errors.title && (
            <span className="text-xs text-red-600 dark:text-red-400">{errors.title.message}</span>
          )}
        </label>

        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium">Scheduled Date</span>
          <input
            type="date"
            {...register("scheduledDate")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
          />
          {errors.scheduledDate && (
            <span className="text-xs text-red-600 dark:text-red-400">
              {errors.scheduledDate.message}
            </span>
          )}
        </label>

        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium">Priority</span>
            <select
              {...register("priority")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm"
            >
              <option value="low">Low</option>
              <option value="medium">Medium</option>
              <option value="high">High</option>
              <option value="urgent">Urgent</option>
            </select>
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium">Rollover Policy</span>
            <select
              {...register("rolloverPolicy")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm"
            >
              <option value="carry_forward">Carry Forward</option>
              <option value="ask">Ask</option>
              <option value="never">Never</option>
            </select>
          </label>
        </div>

        <label className="flex flex-col gap-1 text-xs">
          <span className="font-medium">Planned Start</span>
          <input
            type="time"
            {...register("plannedStart")}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
          />
          {errors.plannedStart && (
            <span className="text-xs text-red-600 dark:text-red-400">
              {errors.plannedStart.message}
            </span>
          )}
        </label>

        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium">Planned End</span>
            <input
              type="time"
              {...register("plannedEnd")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm"
            />
            {errors.plannedEnd && (
              <span className="text-xs text-red-600 dark:text-red-400">
                {errors.plannedEnd.message}
              </span>
            )}
          </label>

          <label className="flex flex-col gap-1 text-xs">
            <span className="font-medium">Estimate (min)</span>
            <input
              type="number"
              min={1}
              {...register("estimatedMinutes")}
              placeholder="30"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm"
            />
            {errors.estimatedMinutes && (
              <span className="text-xs text-red-600 dark:text-red-400">
                {errors.estimatedMinutes.message}
              </span>
            )}
          </label>
        </div>

        <label className="flex flex-col gap-1 text-xs sm:col-span-2">
          <span className="font-medium">Description</span>
          <textarea
            rows={2}
            {...register("description")}
            placeholder="Optional context or steps"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs sm:col-span-2">
          <span className="font-medium">Notes</span>
          <input
            type="text"
            {...register("notes")}
            placeholder="Optional quick note"
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
          />
        </label>
      </div>

      {props.errorMessage && (
        <div
          role="alert"
          className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {props.errorMessage}
        </div>
      )}

      <div className="flex justify-end gap-2">
        <button
          type="button"
          onClick={props.onCancel}
          className="rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
        >
          Cancel
        </button>
        <button
          type="submit"
          disabled={props.isSubmitting}
          className="rounded-lg bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-foreground)] disabled:opacity-50"
        >
          {props.isSubmitting
            ? "Saving…"
            : props.mode === "create"
              ? "Add Task"
              : "Save Task"}
        </button>
      </div>
    </form>
  );
}

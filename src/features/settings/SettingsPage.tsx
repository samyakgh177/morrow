import { useEffect } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { z } from "zod";
import { commands, type AppSettings, type ErrorPayload } from "../../lib/bindings";
import { queryKeys } from "../../lib/query-keys";

const settingsFormSchema = z.object({
  theme: z.enum(["dark", "light", "system"]),
  timeFormat: z.enum(["12h", "24h"]),
  weekStartsOn: z.enum(["monday", "sunday", "saturday"]),
  timezone: z.string().trim().min(1, "Timezone is required"),
  dayStartTime: z
    .string()
    .regex(/^([01]\d|2[0-3]):[0-5]\d$/, "Day start time must use HH:MM (00:00–23:59)"),
  todayLayout: z.enum(["timeline", "grouped_by_plan"]),
});

type SettingsFormValues = z.infer<typeof settingsFormSchema>;

function isErrorPayload(err: unknown): err is ErrorPayload {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    typeof (err as ErrorPayload).message === "string"
  );
}

function toFormValues(settings: AppSettings): SettingsFormValues {
  return {
    theme: settings.theme,
    timeFormat: settings.timeFormat,
    weekStartsOn: settings.weekStartsOn,
    timezone: settings.timezone,
    dayStartTime: settings.dayStartTime,
    todayLayout: settings.todayLayout,
  };
}

export function SettingsPage() {
  const queryClient = useQueryClient();

  const {
    data: settings,
    isLoading,
    error: loadError,
  } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  const {
    register,
    handleSubmit,
    reset,
    formState: { errors, isDirty },
  } = useForm<SettingsFormValues>({
    resolver: zodResolver(settingsFormSchema),
    defaultValues: {
      theme: "system",
      timeFormat: "24h",
      weekStartsOn: "monday",
      timezone: "UTC",
      dayStartTime: "04:00",
      todayLayout: "timeline",
    },
  });

  useEffect(() => {
    if (settings) {
      reset(toFormValues(settings));
    }
  }, [settings, reset]);

  const mutation = useMutation({
    mutationFn: (values: SettingsFormValues) => commands.updateSettings(values),
    onSuccess: (updated) => {
      queryClient.setQueryData(queryKeys.settings, updated);
      reset(toFormValues(updated));
    },
  });

  if (isLoading) {
    return (
      <div className="mx-auto max-w-2xl rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-sm text-[var(--text-secondary)]">
        Loading settings…
      </div>
    );
  }

  if (loadError) {
    const message = isErrorPayload(loadError) ? loadError.message : "Failed to load settings.";
    return (
      <div
        role="alert"
        className="mx-auto max-w-2xl rounded-xl border border-red-400/50 bg-red-500/10 p-6 text-sm text-red-700 dark:text-red-300"
      >
        {message}
      </div>
    );
  }

  const mutationErrorMessage = mutation.error
    ? isErrorPayload(mutation.error)
      ? mutation.error.message
      : "Failed to save settings."
    : null;

  return (
    <section className="mx-auto max-w-2xl space-y-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">Settings</h1>
        <p className="mt-1 text-sm text-[var(--text-secondary)]">
          Persisted in local SQLite via Rust application services and typed IPC bindings.
        </p>
      </header>

      <form
        onSubmit={handleSubmit((values) => mutation.mutate(values))}
        className="space-y-5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 shadow-xs"
      >
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Theme</span>
            <select
              {...register("theme")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            >
              <option value="system">System</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Time Format</span>
            <select
              {...register("timeFormat")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            >
              <option value="24h">24-hour</option>
              <option value="12h">12-hour</option>
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Week Starts On</span>
            <select
              {...register("weekStartsOn")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            >
              <option value="monday">Monday</option>
              <option value="sunday">Sunday</option>
              <option value="saturday">Saturday</option>
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Today Layout</span>
            <select
              {...register("todayLayout")}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            >
              <option value="timeline">Timeline</option>
              <option value="grouped_by_plan">Grouped by plan</option>
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Timezone (IANA)</span>
            <input
              type="text"
              {...register("timezone")}
              placeholder="e.g. America/Los_Angeles"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            />
            {errors.timezone && (
              <span className="text-xs text-red-600 dark:text-red-400">{errors.timezone.message}</span>
            )}
          </label>

          <label className="flex flex-col gap-1.5 text-sm">
            <span className="font-medium">Logical Day Start (HH:MM)</span>
            <input
              type="text"
              {...register("dayStartTime")}
              placeholder="04:00"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-sm"
            />
            {errors.dayStartTime && (
              <span className="text-xs text-red-600 dark:text-red-400">
                {errors.dayStartTime.message}
              </span>
            )}
          </label>
        </div>

        {mutationErrorMessage && (
          <div
            role="alert"
            className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
          >
            {mutationErrorMessage}
          </div>
        )}

        {mutation.isSuccess && !isDirty && (
          <p role="status" className="text-xs text-[var(--accent)]">
            Settings saved.
          </p>
        )}

        <div className="flex items-center justify-between border-t border-[var(--border-subtle)] pt-4">
          <div className="text-xs text-[var(--text-secondary)]">
            <span>Version {settings?.version ?? 1}</span>
            {settings?.deviceId && <span className="ml-3">Device {settings.deviceId.slice(0, 8)}…</span>}
          </div>
          <button
            type="submit"
            disabled={mutation.isPending || !isDirty}
            className="rounded-lg bg-[var(--accent)] px-4 py-2 text-sm font-medium text-[var(--accent-foreground)] disabled:cursor-not-allowed disabled:opacity-50"
          >
            {mutation.isPending ? "Saving…" : "Save Settings"}
          </button>
        </div>
      </form>
    </section>
  );
}

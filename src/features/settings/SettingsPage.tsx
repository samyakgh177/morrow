import config from "../../../src-tauri/tauri.conf.json";
import { useEffect } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { z } from "zod";
import { commands, type AppSettings } from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import { BackupSection } from "./BackupSection";
import { UpdatesSection } from "./UpdatesSection";
import {
  AlertBanner,
  Button,
  Card,
  Input,
  PageHeader,
  SectionHeading,
  Select,
} from "../../components/ui";

const FALLBACK_TIMEZONES = [
  "UTC",
  "Asia/Kolkata",
  "America/New_York",
  "America/Chicago",
  "America/Denver",
  "America/Los_Angeles",
  "Europe/London",
  "Europe/Berlin",
  "Asia/Tokyo",
  "Asia/Singapore",
  "Australia/Sydney",
];

function getSupportedTimezones(): string[] {
  const intlAny = Intl as unknown as { supportedValuesOf?: (key: string) => string[] };
  const supported = intlAny.supportedValuesOf?.("timeZone");
  if (supported && supported.length > 0) {
    return supported;
  }
  return FALLBACK_TIMEZONES;
}

const settingsFormSchema = z.object({
  theme: z.enum(["dark", "light", "system"]),
  timeFormat: z.enum(["12h", "24h"]),
  weekStartsOn: z.enum(["monday", "sunday", "saturday"]),
  timezone: z.string().trim().min(1, "Timezone is required"),
  dayStartTime: z
    .string()
    .regex(/^([01]\d|2[0-3]):[0-5]\d$/, "Day start time must use HH:MM (00:00–23:59)"),
  todayLayout: z.enum(["timeline", "grouped_by_plan"]),
  defaultPriority: z.enum(["low", "medium", "high", "urgent"]),
  defaultRolloverPolicy: z.enum(["carry_forward", "ask", "never"]),
  autoRolloverEnabled: z.boolean(),
  askBeforeCarryForward: z.boolean(),
  showCompletedTasks: z.boolean(),
  showCancelledTasks: z.boolean(),
  autoBackupEnabled: z.boolean(),
  backupRetentionCount: z.number().int().min(1, "Retention count must be at least 1").max(365),
});

type SettingsFormValues = z.infer<typeof settingsFormSchema>;

function toFormValues(settings: AppSettings): SettingsFormValues {
  return {
    theme: settings.theme,
    timeFormat: settings.timeFormat,
    weekStartsOn: settings.weekStartsOn,
    timezone: settings.timezone,
    dayStartTime: settings.dayStartTime,
    todayLayout: settings.todayLayout,
    defaultPriority: settings.defaultPriority,
    defaultRolloverPolicy: settings.defaultRolloverPolicy,
    autoRolloverEnabled: settings.autoRolloverEnabled,
    askBeforeCarryForward: settings.askBeforeCarryForward,
    showCompletedTasks: settings.showCompletedTasks,
    showCancelledTasks: settings.showCancelledTasks,
    autoBackupEnabled: settings.autoBackupEnabled,
    backupRetentionCount: settings.backupRetentionCount,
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
    setValue,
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
      defaultPriority: "medium",
      defaultRolloverPolicy: "carry_forward",
      autoRolloverEnabled: true,
      askBeforeCarryForward: false,
      showCompletedTasks: true,
      showCancelledTasks: false,
      autoBackupEnabled: true,
      backupRetentionCount: 10,
    },
  });

  useEffect(() => {
    if (settings) {
      reset(toFormValues(settings));
    }
  }, [settings, reset]);

  const mutation = useMutation({
    mutationFn: (values: SettingsFormValues) => commands.updateSettings(values),
    onSuccess: async (updated) => {
      queryClient.setQueryData(queryKeys.settings, updated);
      reset(toFormValues(updated));
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.logicalToday] });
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
    return (
      <div className="mx-auto max-w-3xl">
        <AlertBanner tone="danger">
          {getErrorMessage(loadError, "Failed to load settings.")}
        </AlertBanner>
      </div>
    );
  }

  const mutationErrorMessage = mutation.error
    ? getErrorMessage(mutation.error, "Failed to save settings.")
    : null;

  return (
    <section className="mx-auto max-w-3xl space-y-6">
      <PageHeader
        title="Settings"
        description="Persisted in local SQLite via Rust application services and typed IPC bindings."
      />

      <Card padding="lg">
        <form
          onSubmit={handleSubmit((values) => mutation.mutate(values))}
          className="space-y-6"
        >
          <div className="space-y-3">
            <SectionHeading title="General & Logical Day" />
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Theme</span>
                <Select {...register("theme")}>
                  <option value="system">System</option>
                  <option value="light">Light</option>
                  <option value="dark">Dark</option>
                </Select>
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Time Format</span>
                <Select {...register("timeFormat")}>
                  <option value="24h">24-hour</option>
                  <option value="12h">12-hour</option>
                </Select>
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Week Starts On</span>
                <Select {...register("weekStartsOn")}>
                  <option value="monday">Monday</option>
                  <option value="sunday">Sunday</option>
                  <option value="saturday">Saturday</option>
                </Select>
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Today Layout</span>
                <Select {...register("todayLayout")}>
                  <option value="timeline">Timeline</option>
                  <option value="grouped_by_plan">Grouped by plan</option>
                </Select>
              </label>

              <div className="flex flex-col gap-1.5 text-sm">
                <div className="flex items-center justify-between gap-2">
                  <label htmlFor="settings-timezone" className="font-medium text-[var(--text-primary)]">
                    Timezone (IANA)
                  </label>
                  <button
                    type="button"
                    onClick={() => {
                      const detected = Intl.DateTimeFormat().resolvedOptions().timeZone;
                      if (detected) {
                        setValue("timezone", detected, {
                          shouldDirty: true,
                          shouldValidate: true,
                        });
                      }
                    }}
                    className="text-xs font-medium text-[var(--accent)] hover:underline"
                  >
                    Use System
                  </button>
                </div>
                <Input
                  id="settings-timezone"
                  type="text"
                  list="iana-timezone-list"
                  {...register("timezone")}
                  placeholder="e.g. Asia/Kolkata"
                />
                <datalist id="iana-timezone-list">
                  {getSupportedTimezones().map((tz) => (
                    <option key={tz} value={tz} />
                  ))}
                </datalist>
                {errors.timezone && (
                  <span className="text-xs text-[var(--danger-text)]">
                    {errors.timezone.message}
                  </span>
                )}
              </div>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Logical Day Start (HH:MM)</span>
                <Input
                  type="text"
                  {...register("dayStartTime")}
                  placeholder="04:00"
                  className="tabular-nums"
                />
                {errors.dayStartTime && (
                  <span className="text-xs text-[var(--danger-text)]">
                    {errors.dayStartTime.message}
                  </span>
                )}
              </label>
            </div>
          </div>

          <div className="space-y-4 border-t border-[var(--border-subtle)] pt-5">
            <SectionHeading title="Tasks & Rollover" />

            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Default Task Priority</span>
                <Select {...register("defaultPriority")}>
                  <option value="low">Low</option>
                  <option value="medium">Medium</option>
                  <option value="high">High</option>
                  <option value="urgent">Urgent</option>
                </Select>
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Default Rollover Policy</span>
                <Select {...register("defaultRolloverPolicy")}>
                  <option value="carry_forward">Carry forward</option>
                  <option value="ask">Ask before carrying forward</option>
                  <option value="never">Never roll over</option>
                </Select>
              </label>
            </div>

            <div className="space-y-3">
              <label className="flex items-start gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
                <input
                  type="checkbox"
                  {...register("autoRolloverEnabled")}
                  className="mt-1 h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
                />
                <span>
                  <span className="block font-medium text-[var(--text-primary)]">Automatic rollover enabled</span>
                  <span className="block text-xs text-[var(--text-secondary)]">
                    Automatically moves overdue manual tasks with policy &ldquo;carry_forward&rdquo;
                    to logical Today. When disabled, tasks are not moved silently, while tasks set to
                    &ldquo;ask&rdquo; still surface for your decision.
                  </span>
                </span>
              </label>

              <label className="flex items-start gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
                <input
                  type="checkbox"
                  {...register("askBeforeCarryForward")}
                  className="mt-1 h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
                />
                <span>
                  <span className="block font-medium text-[var(--text-primary)]">Ask before carrying forward</span>
                  <span className="block text-xs text-[var(--text-secondary)]">
                    Prompts for confirmation on &ldquo;carry_forward&rdquo; tasks too instead of
                    moving them automatically. Tasks whose own policy is &ldquo;ask&rdquo; always
                    prompt regardless of this toggle.
                  </span>
                </span>
              </label>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="flex items-center gap-2.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
                  <input
                    type="checkbox"
                    {...register("showCompletedTasks")}
                    className="h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
                  />
                  <span className="font-medium text-[var(--text-primary)]">Show completed tasks</span>
                </label>

                <label className="flex items-center gap-2.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
                  <input
                    type="checkbox"
                    {...register("showCancelledTasks")}
                    className="h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
                  />
                  <span className="font-medium text-[var(--text-primary)]">Show cancelled tasks</span>
                </label>
              </div>
            </div>
          </div>

          <div className="space-y-4 border-t border-[var(--border-subtle)] pt-5">
            <SectionHeading title="Automatic Backups" />

            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label className="flex items-start gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
                <input
                  type="checkbox"
                  {...register("autoBackupEnabled")}
                  className="mt-1 h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
                />
                <span>
                  <span className="block font-medium text-[var(--text-primary)]">Automatic daily backup</span>
                  <span className="block text-xs text-[var(--text-secondary)]">
                    Runs once per logical day when Morrow launches.
                  </span>
                </span>
              </label>

              <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-[var(--text-primary)]">Scheduled Backup Retention Count</span>
                <Input
                  type="number"
                  min={1}
                  max={365}
                  {...register("backupRetentionCount", { valueAsNumber: true })}
                  className="tabular-nums"
                />
                {errors.backupRetentionCount && (
                  <span className="text-xs text-[var(--danger-text)]">
                    {errors.backupRetentionCount.message}
                  </span>
                )}
              </label>
            </div>
          </div>

          {mutationErrorMessage && (
            <AlertBanner tone="danger">{mutationErrorMessage}</AlertBanner>
          )}

          {mutation.isSuccess && !isDirty && (
            <AlertBanner tone="success">Settings saved.</AlertBanner>
          )}

          <div className="flex items-center justify-between border-t border-[var(--border-subtle)] pt-4">
            <div className="text-xs text-[var(--text-secondary)] tabular-nums">
              <span>Version {settings?.version ?? 1}</span>
              {settings?.deviceId && (
                <span className="ml-3">Device {settings.deviceId.slice(0, 8)}…</span>
              )}
            </div>
            <Button
              type="submit"
              variant="primary"
              disabled={mutation.isPending || !isDirty}
            >
              {mutation.isPending ? "Saving…" : "Save Settings"}
            </Button>
          </div>
        </form>
      </Card>

      <BackupSection />

      {config.bundle.createUpdaterArtifacts && <UpdatesSection />}
    </section>
  );
}

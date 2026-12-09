import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { SettingsPage } from "./SettingsPage";
import { commands, type AppSettings } from "../../lib/bindings";

const baseSettings: AppSettings = {
  deviceId: "01900000-0000-7000-8000-000000000001",
  theme: "system",
  timeFormat: "24h",
  weekStartsOn: "monday",
  timezone: "UTC",
  dayStartTime: "04:00",
  defaultPriority: "medium",
  defaultRolloverPolicy: "carry_forward",
  autoRolloverEnabled: true,
  askBeforeCarryForward: false,
  showCompletedTasks: true,
  showCancelledTasks: false,
  showMissedInHistory: true,
  todayLayout: "timeline",
  defaultMissedPolicy: "keep_as_missed",
  recurrenceHorizonDays: 30,
  defaultCalendarView: "week",
  defaultEventDurationMinutes: 60,
  autoBackupEnabled: true,
  backupRetentionCount: 10,
  createdAt: "2026-12-09T00:00:00.000Z",
  updatedAt: "2026-12-09T00:00:00.000Z",
  version: 1,
};

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    updateSettings: vi.fn(),
    listBackups: vi.fn(async () => []),
    createManualBackup: vi.fn(),
    verifyBackup: vi.fn(),
    getRestorePreflight: vi.fn(),
    restoreBackup: vi.fn(),
    runRollover: vi.fn(async () => ({
      logicalToday: "2026-05-10",
      autoRolloverEnabled: true,
      carriedOver: [],
      pendingAsks: [],
    })),
  },
  events: {
    dataChanged: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("SettingsPage roundtrip", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.updateSettings).mockImplementation(async (input) => ({
      ...baseSettings,
      theme: input.theme ?? baseSettings.theme,
      dayStartTime: input.dayStartTime ?? baseSettings.dayStartTime,
      defaultPriority: input.defaultPriority ?? baseSettings.defaultPriority,
      defaultRolloverPolicy: input.defaultRolloverPolicy ?? baseSettings.defaultRolloverPolicy,
      autoRolloverEnabled: input.autoRolloverEnabled ?? baseSettings.autoRolloverEnabled,
      askBeforeCarryForward: input.askBeforeCarryForward ?? baseSettings.askBeforeCarryForward,
      showCompletedTasks: input.showCompletedTasks ?? baseSettings.showCompletedTasks,
      showCancelledTasks: input.showCancelledTasks ?? baseSettings.showCancelledTasks,
      version: 2,
    }));
  });

  it("loads settings, validates dayStartTime, and saves task & general updates through typed bindings", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <SettingsPage />
      </AppProviders>,
    );

    const dayStartInput = await screen.findByLabelText("Logical Day Start (HH:MM)");
    expect(dayStartInput).toHaveValue("04:00");
    expect(screen.getByText("Version 1")).toBeInTheDocument();

    // Invalid HH:MM triggers Zod validation without calling backend
    await user.clear(dayStartInput);
    await user.type(dayStartInput, "99:99");
    await user.click(screen.getByRole("button", { name: "Save Settings" }));
    expect(await screen.findByText(/Day start time must use HH:MM/i)).toBeInTheDocument();
    expect(commands.updateSettings).not.toHaveBeenCalled();

    // Valid update including task & rollover settings invokes updateSettings
    await user.clear(dayStartInput);
    await user.type(dayStartInput, "05:30");
    await user.selectOptions(screen.getByLabelText("Theme"), "dark");
    await user.selectOptions(screen.getByLabelText("Default Task Priority"), "high");
    await user.selectOptions(screen.getByLabelText("Default Rollover Policy"), "ask");
    await user.click(screen.getByLabelText(/Automatic rollover enabled/i));
    await user.click(screen.getByLabelText(/Ask before carrying forward/i));
    await user.click(screen.getByRole("button", { name: "Save Settings" }));

    await waitFor(() => {
      expect(commands.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          theme: "dark",
          dayStartTime: "05:30",
          defaultPriority: "high",
          defaultRolloverPolicy: "ask",
          autoRolloverEnabled: false,
          askBeforeCarryForward: true,
        }),
      );
    });

    expect(await screen.findByText("Settings saved.")).toBeInTheDocument();
    expect(screen.getByText("Version 2")).toBeInTheDocument();
  });

  it("supports manual backup creation, active-timer restore warning, and full cache invalidation", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    const sampleBackup = {
      id: "manual-20261210T040000000Z.sqlite",
      filename: "manual-20261210T040000000Z.sqlite",
      category: "manual" as const,
      createdAt: "2026-12-10T04:00:00.000Z",
      sizeBytes: 65536,
      schemaVersion: 11,
      integrityStatus: "valid" as const,
      integrityMessage: null,
    };

    vi.mocked(commands.listBackups)
      .mockResolvedValueOnce([])
      .mockResolvedValue([sampleBackup]);
    vi.mocked(commands.createManualBackup).mockResolvedValue(sampleBackup);
    vi.mocked(commands.getRestorePreflight).mockResolvedValue({
      backup: sampleBackup,
      hasActiveTimer: true,
      activeTimerTaskTitle: "Deep Work Session",
      inProgressTaskCount: 2,
    });
    vi.mocked(commands.restoreBackup).mockResolvedValue({
      restoredBackupId: sampleBackup.id,
      preRestoreBackupId: "pre-restore-20261210T040500000Z.sqlite",
      schemaVersion: 11,
    });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <SettingsPage />
      </AppProviders>,
    );

    expect(
      await screen.findByText(/No backups found yet/i),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Create Backup" }));
    expect(
      await screen.findByText(/Created verified backup: manual-20261210T040000000Z.sqlite/i),
    ).toBeInTheDocument();
    expect(await screen.findByText("manual-20261210T040000000Z.sqlite")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Restore" }));
    expect(await screen.findByText("Confirm Backup Restore")).toBeInTheDocument();
    expect(screen.getByText(/Active timer running:/i)).toBeInTheDocument();
    expect(screen.getByText(/Deep Work Session/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Confirm Restore" }));
    await waitFor(() => {
      expect(commands.restoreBackup).toHaveBeenCalledWith(sampleBackup.id);
    });
    expect(
      await screen.findByText(/Pre-restore safety backup saved as pre-restore-20261210T040500000Z.sqlite/i),
    ).toBeInTheDocument();
    expect(invalidateSpy).toHaveBeenCalledWith();
  });
});

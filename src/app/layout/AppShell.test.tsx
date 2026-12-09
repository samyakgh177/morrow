import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../../App";
import { useUiStore } from "../../stores/ui-store";
import type { AppSettings } from "../../lib/bindings";

const mockSettings: AppSettings = {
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
    getSettings: vi.fn(async () => mockSettings),
    getLogicalToday: vi.fn(async () => "2026-12-09"),
    updateSettings: vi.fn(async () => mockSettings),
    listTasks: vi.fn(async () => []),
    listPendingRolloverTasks: vi.fn(async () => []),
    runRollover: vi.fn(async () => ({
      logicalToday: "2026-12-09",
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
  tauriEvents: {
    windowFocus: {
      listen: vi.fn(async () => () => {}),
    },
  },
}));

describe("AppShell navigation", () => {
  beforeEach(() => {
    useUiStore.setState({ activeRoute: "today", sidebarCollapsed: false });
  });

  it("renders Today placeholder initially and switches to Settings via sidebar", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole("heading", { name: "Today" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("heading", { name: "Settings" })).toBeInTheDocument();
  });
});

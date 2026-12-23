import { fireEvent, render, screen } from "@testing-library/react";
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
    getLogicalToday: vi.fn(async () => "2026-05-10"),
    updateSettings: vi.fn(async () => mockSettings),
    listTasks: vi.fn(async () => []),
    listPendingRolloverTasks: vi.fn(async () => []),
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

describe("AppShell navigation", () => {
  beforeEach(() => {
    useUiStore.setState({ activeRoute: "today", sidebarCollapsed: false });
  });

  it("opens the native picker when the task date field is clicked", async () => {
    const user = userEvent.setup();
    render(<App />);
    const date = await screen.findByLabelText("New task date");
    const showPicker = vi.fn();
    Object.defineProperty(date, "showPicker", { value: showPicker });

    await user.click(date);
    expect(showPicker).toHaveBeenCalledOnce();
  });

  it("keeps date entry usable when a webview rejects the picker", async () => {
    const user = userEvent.setup();
    render(<App />);
    const date = await screen.findByLabelText("New task date");
    Object.defineProperty(date, "showPicker", {
      value: () => { throw new DOMException("Picker unavailable", "NotAllowedError"); },
    });

    await user.click(date);
    fireEvent.change(date, { target: { value: "2026-12-25" } });
    expect(date).toHaveValue("2026-12-25");
  });

  it("renders Today initially and switches to Settings via sidebar", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("heading", { name: "Today" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("heading", { name: "Settings" })).toBeInTheDocument();
  });
});

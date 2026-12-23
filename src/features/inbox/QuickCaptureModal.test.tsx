import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { useGlobalShortcuts } from "../../app/shortcuts/shortcuts";
import { QuickCaptureModal } from "./QuickCaptureModal";
import { useUiStore } from "../../stores/ui-store";
import { commands, type AppSettings, type InboxItem_Serialize } from "../../lib/bindings";

function QuickCaptureShortcutHarness() {
  useGlobalShortcuts();
  return (
    <>
      <input aria-label="Outside text input" />
      <QuickCaptureModal />
    </>
  );
}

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
  createdAt: "2026-05-01T00:00:00.000Z",
  updatedAt: "2026-05-01T00:00:00.000Z",
  version: 1,
};

const capturedSample: InboxItem_Serialize = {
  id: "inb-1",
  itemType: "idea",
  title: "Write release checklist",
  body: "Verify backups",
  status: "inbox",
  scheduledDate: "2026-05-15",
  priority: "high",
  convertedEntityType: null,
  convertedEntityId: null,
  createdAt: "2026-05-10T10:00:00.000Z",
  updatedAt: "2026-05-10T10:00:00.000Z",
  deletedAt: null,
  version: 1,
};

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    captureInboxItem: vi.fn(),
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

describe("QuickCaptureModal", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({ quickCaptureOpen: false });
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.captureInboxItem).mockResolvedValue(capturedSample);
  });

  it("opens on Cmd/Ctrl+N outside text inputs, ignores shortcut inside inputs, and closes on Escape", async () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <QuickCaptureShortcutHarness />
      </AppProviders>,
    );

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    // Pressing Ctrl+N while focused in an input does NOT hijack typing
    const outsideInput = screen.getByLabelText("Outside text input");
    outsideInput.focus();
    fireEvent.keyDown(outsideInput, { key: "n", ctrlKey: true });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    // Pressing Meta+N outside inputs opens Quick Capture and focuses Title
    outsideInput.blur();
    fireEvent.keyDown(window, { key: "n", metaKey: true });
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent("Esc to close");
    expect(dialog).not.toHaveTextContent("⌘K");
    await waitFor(() => {
      expect(screen.getByLabelText("Title")).toHaveFocus();
    });

    // Escape closes it cleanly
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  it("validates empty title, preserves input on recoverable errors, and saves through captureInboxItem", async () => {
    const user = userEvent.setup();
    useUiStore.setState({ quickCaptureOpen: true });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <QuickCaptureModal />
      </AppProviders>,
    );

    // Empty title validation blocks IPC
    await user.click(screen.getByRole("button", { name: "Save to Inbox" }));
    expect(await screen.findByText("Capture title is required")).toBeInTheDocument();
    expect(commands.captureInboxItem).not.toHaveBeenCalled();

    // Backend failure preserves typed input
    vi.mocked(commands.captureInboxItem).mockRejectedValueOnce({
      code: "DB_ERROR",
      message: "Temporary write failure.",
    });

    await user.type(screen.getByLabelText("Title"), "Write release checklist");
    await user.type(screen.getByLabelText("Details / Markdown"), "Verify backups");
    await user.selectOptions(screen.getByLabelText("Type"), "idea");
    await user.selectOptions(screen.getByLabelText("Priority"), "high");
    await user.click(screen.getByRole("button", { name: "Save to Inbox" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Temporary write failure.");
    expect(screen.getByLabelText("Title")).toHaveValue("Write release checklist");
    expect(screen.getByLabelText("Details / Markdown")).toHaveValue("Verify backups");

    // Retry succeeds, invalidates inbox queries, and closes modal
    vi.mocked(commands.captureInboxItem).mockResolvedValueOnce(capturedSample);
    await user.click(screen.getByRole("button", { name: "Save to Inbox" }));

    await waitFor(() => {
      expect(commands.captureInboxItem).toHaveBeenLastCalledWith({
        itemType: "idea",
        title: "Write release checklist",
        body: "Verify backups",
        scheduledDate: null,
        priority: "high",
      });
    });

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: ["inbox"] });
  });

  it("traps Tab and Shift+Tab focus, blocks background focus, restores invoking focus on close, and handles repeated open/close", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    function TestHarness() {
      const openQuickCapture = useUiStore((s) => s.openQuickCapture);
      return (
        <>
          <button type="button" onClick={openQuickCapture}>
            Open Quick Capture Trigger
          </button>
          <button type="button">Background Control</button>
          <QuickCaptureModal />
        </>
      );
    }

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <TestHarness />
      </AppProviders>,
    );

    const trigger = screen.getByRole("button", { name: "Open Quick Capture Trigger" });
    const backgroundBtn = screen.getByRole("button", { name: "Background Control" });

    // 1. Open from invoking button -> focuses Title input inside dialog
    trigger.focus();
    await user.click(trigger);
    await screen.findByRole("dialog");
    await waitFor(() => {
      expect(screen.getByLabelText("Title")).toHaveFocus();
    });

    const closeBtn = screen.getByRole("button", { name: "Close Quick Capture" });
    const saveBtn = screen.getByRole("button", { name: "Save to Inbox" });

    // 2. Tab from last focusable wraps to first focusable
    saveBtn.focus();
    expect(saveBtn).toHaveFocus();
    fireEvent.keyDown(saveBtn, { key: "Tab" });
    expect(closeBtn).toHaveFocus();

    // 3. Shift+Tab from first focusable wraps to last focusable
    fireEvent.keyDown(closeBtn, { key: "Tab", shiftKey: true });
    expect(saveBtn).toHaveFocus();

    // 4. Focus cannot escape to background controls while modal is open
    backgroundBtn.focus();
    expect(backgroundBtn).not.toHaveFocus();
    expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement);

    // 5. Closing via Escape restores focus to the invoking trigger button
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    expect(trigger).toHaveFocus();

    // 6. Reopening and closing repeatedly does not leak listeners or break focus restoration
    await user.click(trigger);
    await screen.findByRole("dialog");
    await waitFor(() => {
      expect(screen.getByLabelText("Title")).toHaveFocus();
    });
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    expect(trigger).toHaveFocus();
  });
});

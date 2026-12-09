import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { commands, type DailyReview_Serialize, type Note_Serialize } from "../../lib/bindings";
import { useUiStore } from "../../stores/ui-store";
import { JournalPage } from "./JournalPage";

const savedReview: DailyReview_Serialize = {
  id: "rev-1",
  reviewDate: "2026-12-10",
  wentWell: "Finished Phase 2",
  toImprove: "Earlier break",
  notes: "Calm progress",
  createdAt: "2026-12-10T10:00:00.000Z",
  updatedAt: "2026-12-10T10:00:00.000Z",
  deletedAt: null,
  version: 1,
};

const linkedNote: Note_Serialize = {
  id: "note-1",
  title: "Session Notes",
  body: "# Summary\n\n- Clean architecture",
  status: "active",
  isPinned: false,
  areaId: null,
  projectId: null,
  goalId: null,
  inboxItemId: null,
  dailyReviewId: "rev-1",
  createdAt: "2026-12-10T10:00:00.000Z",
  updatedAt: "2026-12-10T10:00:00.000Z",
  deletedAt: null,
  version: 1,
};

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(async () => ({
      deviceId: "dev-1",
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
      createdAt: "2026-12-01T00:00:00.000Z",
      updatedAt: "2026-12-01T00:00:00.000Z",
      version: 1,
    })),
    getLogicalToday: vi.fn(async () => "2026-12-10"),
    getDailyReview: vi.fn(),
    listDailyReviews: vi.fn(async () => [savedReview]),
    upsertDailyReview: vi.fn(),
    deleteDailyReview: vi.fn(async () => {}),
    listReviewNotes: vi.fn(async () => []),
    listNotes: vi.fn(async () => []),
    createReviewNote: vi.fn(),
    linkNoteToReview: vi.fn(),
    unlinkNoteFromReview: vi.fn(),
    updateNote: vi.fn(),
    runRollover: vi.fn(async () => ({
      logicalToday: "2026-12-10",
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

describe("JournalPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUiStore.setState({
      activeRoute: "journal",
      journalSelectedDate: "",
      journalReflectionDraftsByDate: {},
      journalNoteDraftsById: {},
      journalEditingNoteId: null,
    });
    vi.mocked(commands.getDailyReview).mockImplementation(async (date) =>
      date === "2026-12-10" ? savedReview : null,
    );
    vi.mocked(commands.listReviewNotes).mockResolvedValue([linkedNote]);
  });

  it("loads logicalToday review, navigates dates, saves updates, and handles concurrency conflict", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.upsertDailyReview)
      .mockResolvedValueOnce({
        ...savedReview,
        wentWell: "Finished Phase 2 and Phase 3",
        version: 2,
      })
      .mockRejectedValueOnce({
        code: "VALIDATION",
        message: "Daily review was modified concurrently. Reload and try again.",
      });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <JournalPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Reflection for 2026-12-10")).toBeInTheDocument();
    const wentWellBox = screen.getByLabelText("What went well?");
    expect(wentWellBox).toHaveValue("Finished Phase 2");

    await user.clear(wentWellBox);
    await user.type(wentWellBox, "Finished Phase 2 and Phase 3");
    await user.click(screen.getByRole("button", { name: "Save Reflection" }));

    expect(await screen.findByText("Saved daily reflection (v2).")).toBeInTheDocument();

    // Trigger optimistic concurrency conflict
    await user.clear(wentWellBox);
    await user.type(wentWellBox, "Conflicting edit");
    await user.click(screen.getByRole("button", { name: "Save Reflection" }));
    expect(await screen.findByText(/modified concurrently/i)).toBeInTheDocument();

    // Navigate to previous day -> shows Unsaved draft
    await user.click(screen.getByRole("button", { name: "Previous day" }));
    expect(await screen.findByText("Reflection for 2026-12-09")).toBeInTheDocument();
    expect(screen.getByText("Unsaved draft")).toBeInTheDocument();
  });

  it("creates, edits/previews, and unlinks Markdown notes on a daily review", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.createReviewNote).mockResolvedValue({
      ...linkedNote,
      id: "note-2",
      title: "Evening Thought",
      body: "# Evening",
    });
    vi.mocked(commands.unlinkNoteFromReview).mockResolvedValue({
      ...linkedNote,
      dailyReviewId: null,
      version: 2,
    });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <JournalPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Session Notes")).toBeInTheDocument();

    await user.type(screen.getByLabelText("New linked note title"), "Evening Thought");
    await user.type(screen.getByLabelText("New linked note body"), "# Evening");
    await user.click(screen.getByRole("button", { name: "Create Linked Note" }));

    await waitFor(() => {
      expect(commands.createReviewNote).toHaveBeenCalledWith({
        reviewId: "rev-1",
        title: "Evening Thought",
        body: "# Evening",
      });
    });

    await user.click(screen.getByRole("button", { name: "Unlink Session Notes" }));
    await waitFor(() => {
      expect(commands.unlinkNoteFromReview).toHaveBeenCalledWith("note-1", 1);
    });
  });

  it("preserves dirty reflection draft across date switches and concurrent in-flight save", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    let resolveSave!: (value: DailyReview_Serialize) => void;
    vi.mocked(commands.upsertDailyReview).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveSave = resolve;
        }),
    );

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <JournalPage />
      </AppProviders>,
    );

    const wentWellBox = await screen.findByLabelText("What went well?");
    await user.clear(wentWellBox);
    await user.type(wentWellBox, "Unsaved reflection draft");

    // 1. Switch to previous day and back -> dirty draft must be preserved
    await user.click(screen.getByRole("button", { name: "Previous day" }));
    expect(await screen.findByText("Reflection for 2026-12-09")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Next day" }));
    expect(await screen.findByText("Reflection for 2026-12-10")).toBeInTheDocument();
    expect(screen.getByLabelText("What went well?")).toHaveValue("Unsaved reflection draft");

    // 2. Start deferred save, edit reflection while pending, then resolve save
    await user.click(screen.getByRole("button", { name: "Save Reflection" }));
    await user.type(screen.getByLabelText("What went well?"), " + newer edit");

    resolveSave({
      ...savedReview,
      wentWell: "Unsaved reflection draft",
      version: 2,
    });

    expect(await screen.findByText("Saved daily reflection (v2).")).toBeInTheDocument();
    // Newer edit must NOT be overwritten by the resolved save snapshot
    expect(screen.getByLabelText("What went well?")).toHaveValue(
      "Unsaved reflection draft + newer edit",
    );
  });

  it("preserves newer linked-note edits made while note save is pending", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    let resolveNoteSave!: (value: Note_Serialize) => void;
    vi.mocked(commands.updateNote).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveNoteSave = resolve;
        }),
    );

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <JournalPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Session Notes")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit" }));

    const bodyBox = screen.getByLabelText("Edit linked note Markdown");
    await user.clear(bodyBox);
    await user.type(bodyBox, "Submitted note body");
    await user.click(screen.getByRole("button", { name: "Save Note" }));

    // Edit while save is pending
    await user.type(bodyBox, " + newer note edit");

    resolveNoteSave({
      ...linkedNote,
      body: "Submitted note body",
      version: 2,
    });

    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledTimes(1);
    });
    // Editor stays open and preserves newer text
    expect(screen.getByLabelText("Edit linked note Markdown")).toHaveValue(
      "Submitted note body + newer note edit",
    );
  });

  it("preserves reflection and linked-note drafts across real route unmounts and isolates dates", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    function RouteHarness() {
      const route = useUiStore((s) => s.activeRoute);
      if (route === "journal") return <JournalPage />;
      return <div>Other Route View</div>;
    }

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <RouteHarness />
      </AppProviders>,
    );

    // 1. Edit reflection on 2026-12-10 without saving
    const wentWellBox = await screen.findByLabelText("What went well?");
    await user.clear(wentWellBox);
    await user.type(wentWellBox, "Draft for Dec 10");

    // Switch to 2026-12-09 and enter a separate draft (dates must not mix)
    await user.click(screen.getByRole("button", { name: "Previous day" }));
    expect(await screen.findByText("Reflection for 2026-12-09")).toBeInTheDocument();
    await user.type(screen.getByLabelText("What went well?"), "Draft for Dec 09");

    // Switch back to 2026-12-10 and open linked note editor with unsaved note draft
    await user.click(screen.getByRole("button", { name: "Next day" }));
    expect(await screen.findByText("Reflection for 2026-12-10")).toBeInTheDocument();
    expect(screen.getByLabelText("What went well?")).toHaveValue("Draft for Dec 10");

    await user.click(screen.getByRole("button", { name: "Edit" }));
    const noteBodyBox = screen.getByLabelText("Edit linked note Markdown");
    await user.clear(noteBodyBox);
    await user.type(noteBodyBox, "Unsaved linked note draft");

    // 2. Navigate away -> JournalPage unmounts completely
    useUiStore.getState().setActiveRoute("settings");
    expect(await screen.findByText("Other Route View")).toBeInTheDocument();
    expect(screen.queryByText("Reflection for 2026-12-10")).not.toBeInTheDocument();

    // 3. Navigate back -> JournalPage remounts with both reflection and linked-note drafts intact
    useUiStore.getState().setActiveRoute("journal");
    expect(await screen.findByText("Reflection for 2026-12-10")).toBeInTheDocument();
    expect(screen.getByLabelText("What went well?")).toHaveValue("Draft for Dec 10");
    expect(screen.getByLabelText("Edit linked note Markdown")).toHaveValue(
      "Unsaved linked note draft",
    );

    // Dec 09 draft is also still isolated and intact
    await user.click(screen.getByRole("button", { name: "Previous day" }));
    expect(await screen.findByText("Reflection for 2026-12-09")).toBeInTheDocument();
    expect(screen.getByLabelText("What went well?")).toHaveValue("Draft for Dec 09");
  });
});

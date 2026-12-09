import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { NotesPage } from "./NotesPage";
import {
  commands,
  type ActivityEvent_Serialize,
  type AppSettings,
  type Note_Serialize,
} from "../../lib/bindings";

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

function makeNote(overrides: Partial<Note_Serialize> = {}): Note_Serialize {
  return {
    id: "note-1",
    title: "Architecture Notes",
    body: "# Heading\n\n- Bullet item\n\n```ts\nconst x = 1;\n```\n\n<script>alert('xss')</script>",
    status: "active",
    isPinned: false,
    areaId: null,
    projectId: null,
    goalId: null,
    inboxItemId: null,
    dailyReviewId: null,
    createdAt: "2026-05-10T09:00:00.000Z",
    updatedAt: "2026-05-10T09:00:00.000Z",
    deletedAt: null,
    version: 1,
    ...overrides,
  };
}

const sampleActivity: ActivityEvent_Serialize[] = [
  {
    id: "act-1",
    entityType: "note",
    entityId: "note-1",
    eventType: "created",
    oldValue: null,
    newValue: null,
    occurredAt: "2026-05-10T09:00:00.000Z",
    deviceId: "dev-1",
  },
];

vi.mock("../../lib/bindings", () => ({
  commands: {
    getSettings: vi.fn(),
    listNotes: vi.fn(),
    listNoteActivity: vi.fn(),
    createNote: vi.fn(),
    updateNote: vi.fn(),
    setNotePinned: vi.fn(),
    archiveNote: vi.fn(),
    unarchiveNote: vi.fn(),
    deleteNote: vi.fn(),
    restoreNote: vi.fn(),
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

describe("NotesPage", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.getSettings).mockResolvedValue(baseSettings);
    vi.mocked(commands.listNotes).mockResolvedValue([]);
    vi.mocked(commands.listNoteActivity).mockResolvedValue(sampleActivity);
  });

  it("renders loading, empty, and error states", async () => {
    vi.mocked(commands.listNotes).mockRejectedValueOnce({
      code: "DB_ERROR",
      message: "Notes query failed.",
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { unmount } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    expect(screen.getByText("Loading Notes…")).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("Notes query failed.");
    unmount();

    vi.mocked(commands.listNotes).mockResolvedValueOnce([]);
    const client2 = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client2} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );
    expect(await screen.findByText("No notes found.")).toBeInTheDocument();
  });

  it("renders Markdown safely without executing raw HTML and preserves raw source across edit/preview", async () => {
    const user = userEvent.setup();
    const note = makeNote();
    vi.mocked(commands.listNotes).mockResolvedValue([note]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const { container } = render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    const textarea = await screen.findByLabelText("Edit note Markdown source");
    expect(textarea).toHaveValue(note.body);

    // Switch to Preview: renders Markdown elements safely without <script> DOM tag
    await user.click(screen.getByRole("button", { name: "Preview" }));
    expect(await screen.findByRole("heading", { name: "Heading" })).toBeInTheDocument();
    expect(screen.getByText("Bullet item")).toBeInTheDocument();
    expect(screen.getByText("const x = 1;")).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();

    // Switch back to Edit: raw Markdown source is preserved verbatim
    await user.click(screen.getByRole("button", { name: "Edit" }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue(note.body);
  });

  it("supports creating, searching, editing, pinning, archiving, deleting, restoring, and activity history", async () => {
    const user = userEvent.setup();
    const note = makeNote({ body: "# Initial" });
    vi.mocked(commands.listNotes).mockResolvedValue([note]);
    vi.mocked(commands.createNote).mockResolvedValue(
      makeNote({ id: "note-2", title: "Fresh Note", body: "Hello" }),
    );
    vi.mocked(commands.updateNote).mockResolvedValue({
      ...note,
      body: "# Updated",
      version: 2,
    });
    vi.mocked(commands.setNotePinned).mockResolvedValue({
      ...note,
      isPinned: true,
      version: 3,
    });
    vi.mocked(commands.archiveNote).mockResolvedValue({
      ...note,
      status: "archived",
      version: 4,
    });
    vi.mocked(commands.deleteNote).mockResolvedValue(null);
    vi.mocked(commands.restoreNote).mockResolvedValue({
      ...note,
      deletedAt: null,
      version: 5,
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const invalidateSpy = vi.spyOn(client, "invalidateQueries");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    expect(await screen.findByText("Created")).toBeInTheDocument();

    // Create new note
    await user.click(screen.getByRole("button", { name: "New Note" }));
    await user.type(screen.getByLabelText("New note title"), "Fresh Note");
    await user.type(screen.getByLabelText("New note Markdown body"), "Hello");
    await user.click(screen.getByRole("button", { name: "Create Note" }));
    await waitFor(() => {
      expect(commands.createNote).toHaveBeenCalledWith({
        title: "Fresh Note",
        body: "Hello",
        isPinned: false,
      });
    });

    // Backend search passes search query to listNotes
    await user.type(screen.getByLabelText("Search notes"), "Architecture");
    await waitFor(() => {
      expect(commands.listNotes).toHaveBeenLastCalledWith(
        expect.objectContaining({ search: "Architecture" }),
      );
    });

    // Pin & archive note
    await user.click(screen.getByRole("button", { name: "Pin" }));
    await waitFor(() => {
      expect(commands.setNotePinned).toHaveBeenCalledWith("note-1", true);
    });

    await user.click(screen.getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(commands.archiveNote).toHaveBeenCalledWith("note-1");
    });

    // Edit note source
    const bodyBox = screen.getByLabelText("Edit note Markdown source");
    await user.clear(bodyBox);
    await user.type(bodyBox, "# Updated");
    await user.click(screen.getByRole("button", { name: "Save Note" }));
    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({ id: "note-1", body: "# Updated" }),
      );
    });
    expect(invalidateSpy).toHaveBeenCalledWith({ queryKey: ["notes"] });

    // Soft-deleted restoration
    vi.mocked(commands.listNotes).mockResolvedValue([
      { ...note, deletedAt: "2026-05-10T10:00:00.000Z" },
    ]);
    await user.click(screen.getByLabelText("Show deleted"));
    await user.click(await screen.findByRole("button", { name: "Restore Deleted" }));
    await waitFor(() => {
      expect(commands.restoreNote).toHaveBeenCalledWith("note-1");
    });
  });

  it("preserves unsaved Markdown drafts across pin and query refetch while updating on note switch and save", async () => {
    const user = userEvent.setup();
    const note1 = makeNote({
      id: "note-1",
      title: "First Note",
      body: "# Persisted first body",
      isPinned: false,
    });
    const note2 = makeNote({
      id: "note-2",
      title: "Second Note",
      body: "# Persisted second body",
      isPinned: false,
    });

    let serverNotes = [note1, note2];
    vi.mocked(commands.listNotes).mockImplementation(async () =>
      serverNotes.map((n) => ({ ...n })),
    );
    vi.mocked(commands.setNotePinned).mockImplementation(async (id, isPinned) => {
      serverNotes = serverNotes.map((n) =>
        n.id === id ? { ...n, isPinned, version: n.version + 1 } : n,
      );
      return serverNotes.find((n) => n.id === id)!;
    });
    vi.mocked(commands.updateNote).mockImplementation(async (input) => {
      serverNotes = serverNotes.map((n) =>
        n.id === input.id
          ? {
              ...n,
              title: input.title ?? n.title,
              body: input.body ?? n.body,
              version: n.version + 1,
            }
          : n,
      );
      return serverNotes.find((n) => n.id === input.id)!;
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    const bodyBox = await screen.findByLabelText("Edit note Markdown source");
    expect(bodyBox).toHaveValue("# Persisted first body");

    // 1. Edit Markdown without saving
    await user.clear(bodyBox);
    await user.type(bodyBox, "# Unsaved local draft");
    expect(bodyBox).toHaveValue("# Unsaved local draft");

    // 2. Pin note -> invalidates and refetches listNotes with server's persisted old body
    await user.click(screen.getByRole("button", { name: "Pin" }));

    // 3. Pin state updates to Unpin AND unsaved Markdown draft is NOT overwritten
    expect(await screen.findByRole("button", { name: "Unpin" })).toBeInTheDocument();
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Unsaved local draft");

    // 4. Selecting a different note initializes the second note's content
    await user.click(screen.getByRole("button", { name: /Second Note/i }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue(
      "# Persisted second body",
    );

    // 5. Editing and saving updates the baseline cleanly
    const secondBodyBox = screen.getByLabelText("Edit note Markdown source");
    await user.clear(secondBodyBox);
    await user.type(secondBodyBox, "# Saved second body");
    await user.click(screen.getByRole("button", { name: "Save Note" }));

    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({ id: "note-2", body: "# Saved second body" }),
      );
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Saved second body");
  });

  it("Test A: preserves unsaved draft when archiving under Active filter and switching to Archived", async () => {
    const user = userEvent.setup();
    let serverNotes: Note_Serialize[] = [
      makeNote({ id: "note-a", title: "Note A", body: "# Original A", status: "active" }),
      makeNote({ id: "note-b", title: "Note B", body: "# Original B", status: "active" }),
    ];

    vi.mocked(commands.listNotes).mockImplementation(async (filter) =>
      serverNotes
        .filter((n) => (filter.includeDeleted ? true : n.deletedAt === null))
        .filter((n) => (filter.status ? n.status === filter.status : true))
        .map((n) => ({ ...n })),
    );
    vi.mocked(commands.archiveNote).mockImplementation(async (id) => {
      serverNotes = serverNotes.map((n) =>
        n.id === id ? { ...n, status: "archived", version: n.version + 1 } : n,
      );
      return serverNotes.find((n) => n.id === id)!;
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    const bodyBox = await screen.findByLabelText("Edit note Markdown source");
    await user.clear(bodyBox);
    await user.type(bodyBox, "# Unsaved A draft before archive");

    // Archive Note A -> disappears from Active filter
    await user.click(screen.getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: /Note A/i })).not.toBeInTheDocument();
    });
    // Editor now displays Note B's own persisted body, not Note A's draft
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Original B");

    // Switch to Archived filter and select Note A -> unsaved draft is restored
    await user.click(screen.getByRole("tab", { name: "archived" }));
    await user.click(await screen.findByRole("button", { name: /Note A/i }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue(
      "# Unsaved A draft before archive",
    );
  });

  it("Tests B, C & D: keeps independent per-note drafts across switches and clears only saved note baseline", async () => {
    const user = userEvent.setup();
    let serverNotes: Note_Serialize[] = [
      makeNote({ id: "note-a", title: "Note A", body: "# Persisted A" }),
      makeNote({ id: "note-b", title: "Note B", body: "# Persisted B" }),
    ];

    vi.mocked(commands.listNotes).mockImplementation(async () =>
      serverNotes.map((n) => ({ ...n })),
    );
    vi.mocked(commands.updateNote).mockImplementation(async (input) => {
      serverNotes = serverNotes.map((n) =>
        n.id === input.id
          ? {
              ...n,
              title: input.title ?? n.title,
              body: input.body ?? n.body,
              version: n.version + 1,
            }
          : n,
      );
      return serverNotes.find((n) => n.id === input.id)!;
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    // Edit Note A title & body
    const titleBox = await screen.findByLabelText("Edit note title");
    const bodyBox = screen.getByLabelText("Edit note Markdown source");
    await user.clear(titleBox);
    await user.type(titleBox, "Draft Title A");
    await user.clear(bodyBox);
    await user.type(bodyBox, "# Draft Body A");

    // Switch to Note B -> shows B's persisted content, then edit B
    await user.click(screen.getByRole("button", { name: /Note B/i }));
    expect(await screen.findByLabelText("Edit note title")).toHaveValue("Note B");
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Persisted B");

    await user.clear(screen.getByLabelText("Edit note Markdown source"));
    await user.type(screen.getByLabelText("Edit note Markdown source"), "# Draft Body B");

    // Return to Note A -> both unsaved title and body preserved
    await user.click(screen.getByRole("button", { name: /Note A/i }));
    expect(await screen.findByLabelText("Edit note title")).toHaveValue("Draft Title A");
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Draft Body A");

    // Return to Note B -> B's draft preserved, then save B
    await user.click(screen.getByRole("button", { name: /Note B/i }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue("# Draft Body B");
    await user.click(screen.getByRole("button", { name: "Save Note" }));

    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({ id: "note-b", body: "# Draft Body B" }),
      );
    });

    // Trigger refetch of notes -> B keeps saved content, no stale dirty draft
    await client.invalidateQueries({ queryKey: ["notes"] });
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue("# Draft Body B");

    // Saving B did not affect A's unsaved draft
    await user.click(screen.getByRole("button", { name: /Note A/i }));
    expect(await screen.findByLabelText("Edit note title")).toHaveValue("Draft Title A");
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Draft Body A");
  });

  it("Test E: synchronizes clean editor when server content updates on refetch", async () => {
    let serverBody = "# Initial server body";
    vi.mocked(commands.listNotes).mockImplementation(async () => [
      makeNote({ id: "note-1", title: "Sync Note", body: serverBody }),
    ]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue(
      "# Initial server body",
    );

    // Server updates while editor is clean
    serverBody = "# Updated server body";
    await client.invalidateQueries({ queryKey: ["notes"] });

    await waitFor(() => {
      expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue(
        "# Updated server body",
      );
    });
  });

  it("Test F: preserves draft when note disappears from search filter and restores when visible again", async () => {
    const user = userEvent.setup();
    const noteA = makeNote({ id: "note-a", title: "Alpha Spec", body: "# Original Alpha" });
    const noteB = makeNote({ id: "note-b", title: "Beta Spec", body: "# Original Beta" });

    vi.mocked(commands.listNotes).mockImplementation(async (filter) => {
      const q = (filter.search ?? "").trim().toLowerCase();
      return [noteA, noteB]
        .filter((n) => !q || n.title.toLowerCase().includes(q) || n.body.toLowerCase().includes(q))
        .map((n) => ({ ...n }));
    });

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    const bodyBox = await screen.findByLabelText("Edit note Markdown source");
    await user.clear(bodyBox);
    await user.type(bodyBox, "# Unsaved Alpha draft");

    // Filter to Beta -> Alpha disappears, Beta shows its own persisted content (never Alpha's draft)
    const searchInput = screen.getByLabelText("Search notes");
    await user.type(searchInput, "Beta");
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: /Alpha Spec/i })).not.toBeInTheDocument();
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("# Original Beta");

    // Clear search -> Alpha becomes visible again and its unsaved draft is restored
    await user.clear(searchInput);
    await user.click(await screen.findByRole("button", { name: /Alpha Spec/i }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue(
      "# Unsaved Alpha draft",
    );
  });

  it("Save Tests A & B: preserves newer edits typed while save is in flight and persists them on next save", async () => {
    const user = userEvent.setup();
    let serverNote = makeNote({
      id: "note-1",
      title: "Draft Note",
      body: "Original",
    });

    let resolveFirstSave!: (note: Note_Serialize) => void;
    const firstSavePromise = new Promise<Note_Serialize>((resolve) => {
      resolveFirstSave = resolve;
    });

    let resolveSecondSave!: (note: Note_Serialize) => void;
    const secondSavePromise = new Promise<Note_Serialize>((resolve) => {
      resolveSecondSave = resolve;
    });

    vi.mocked(commands.listNotes).mockImplementation(async () => [{ ...serverNote }]);
    vi.mocked(commands.updateNote)
      .mockImplementationOnce(() => firstSavePromise)
      .mockImplementationOnce(() => secondSavePromise);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    const bodyBox = await screen.findByLabelText("Edit note Markdown source");
    expect(bodyBox).toHaveValue("Original");

    // 1. Enter First draft and click Save Note (keep promise pending)
    await user.clear(bodyBox);
    await user.type(bodyBox, "First draft");
    await user.click(screen.getByRole("button", { name: "Save Note" }));

    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({ id: "note-1", body: "First draft" }),
      );
    });

    // 2. Editor stays enabled; user enters Second draft while save is in flight
    expect(bodyBox).toBeEnabled();
    await user.clear(bodyBox);
    await user.type(bodyBox, "Second draft");
    expect(bodyBox).toHaveValue("Second draft");

    // 3. Resolve first save with First draft -> editor MUST still show Second draft
    serverNote = { ...serverNote, body: "First draft", version: 2 };
    resolveFirstSave(serverNote);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Save Note" })).toBeEnabled();
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("Second draft");

    // 4. Trigger a query refetch -> Second draft remains visible (not overwritten by First draft)
    await client.invalidateQueries({ queryKey: ["notes"] });
    await waitFor(() => {
      expect(vi.mocked(commands.listNotes).mock.calls.length).toBeGreaterThanOrEqual(2);
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("Second draft");

    // 5. Save again -> submits Second draft, resolves, and survives subsequent refetch cleanly
    await user.click(screen.getByRole("button", { name: "Save Note" }));
    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenLastCalledWith(
        expect.objectContaining({ id: "note-1", body: "Second draft" }),
      );
    });

    serverNote = { ...serverNote, body: "Second draft", version: 3 };
    resolveSecondSave(serverNote);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Save Note" })).toBeEnabled();
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("Second draft");

    await client.invalidateQueries({ queryKey: ["notes"] });
    await waitFor(() => {
      expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("Second draft");
    });
  });

  it("Save Tests C & D: clears clean draft when no edits occur during save and isolates other notes", async () => {
    const user = userEvent.setup();
    let serverNotes: Note_Serialize[] = [
      makeNote({ id: "note-a", title: "Note A", body: "Original A" }),
      makeNote({ id: "note-b", title: "Note B", body: "Original B" }),
    ];

    let resolveSaveA!: (note: Note_Serialize) => void;
    const saveAPromise = new Promise<Note_Serialize>((resolve) => {
      resolveSaveA = resolve;
    });

    vi.mocked(commands.listNotes).mockImplementation(async () =>
      serverNotes.map((n) => ({ ...n })),
    );
    vi.mocked(commands.updateNote).mockImplementationOnce(() => saveAPromise);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <NotesPage />
      </AppProviders>,
    );

    // Create unsaved draft for B first
    await user.click(await screen.findByRole("button", { name: /Note B/i }));
    const bodyBoxB = await screen.findByLabelText("Edit note Markdown source");
    await user.clear(bodyBoxB);
    await user.type(bodyBoxB, "Unsaved draft B");

    // Switch to A, edit A, click Save A without further edits while pending
    await user.click(screen.getByRole("button", { name: /Note A/i }));
    const bodyBoxA = await screen.findByLabelText("Edit note Markdown source");
    await user.clear(bodyBoxA);
    await user.type(bodyBoxA, "Saved body A");
    await user.click(screen.getByRole("button", { name: "Save Note" }));

    await waitFor(() => {
      expect(commands.updateNote).toHaveBeenCalledWith(
        expect.objectContaining({ id: "note-a", body: "Saved body A" }),
      );
    });

    serverNotes = serverNotes.map((n) =>
      n.id === "note-a" ? { ...n, body: "Saved body A", version: 2 } : n,
    );
    resolveSaveA(serverNotes[0]);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Save Note" })).toBeEnabled();
    });
    expect(screen.getByLabelText("Edit note Markdown source")).toHaveValue("Saved body A");

    // Verify B's unsaved draft remained completely untouched
    await user.click(screen.getByRole("button", { name: /Note B/i }));
    expect(await screen.findByLabelText("Edit note Markdown source")).toHaveValue("Unsaved draft B");
  });
});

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
});

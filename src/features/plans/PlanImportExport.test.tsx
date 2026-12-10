import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppProviders } from "../../app/providers/AppProviders";
import { commands, type Plan_Serialize } from "../../lib/bindings";
import { PlansPage } from "./PlansPage";

const samplePlan: Plan_Serialize = {
  id: "plan-1",
  title: "Backend Engineering",
  description: "Systems track",
  areaId: null,
  projectId: null,
  goalId: null,
  status: "ready",
  createdAt: "2026-12-01T00:00:00.000Z",
  updatedAt: "2026-12-01T00:00:00.000Z",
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
    listPlans: vi.fn(),
    listAreas: vi.fn(async () => []),
    listProjects: vi.fn(async () => []),
    listGoals: vi.fn(async () => []),
    listPlanEnrollments: vi.fn(async () => []),
    previewPlanImport: vi.fn(),
    importPlan: vi.fn(),
    exportPlanJson: vi.fn(),
    exportPlanCsv: vi.fn(),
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

describe("Plans Import & Export UI", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(commands.listPlans).mockResolvedValue([samplePlan]);
    if (!URL.createObjectURL) {
      URL.createObjectURL = vi.fn(() => "blob:mock");
    } else {
      vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:mock");
    }
    if (!URL.revokeObjectURL) {
      URL.revokeObjectURL = vi.fn();
    } else {
      vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
    }
  });

  it("shows validation errors, resolves duplicate titles, and confirms import as draft", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.previewPlanImport)
      .mockResolvedValueOnce({
        isValid: false,
        errors: [
          {
            location: "Line 2",
            field: "estimated_minutes",
            message: "estimated_minutes must be a positive integer.",
          },
        ],
        plan: null,
        duplicatePlanId: null,
        duplicatePlanTitle: null,
        suggestedTitle: null,
        totalPhases: 0,
        totalDays: 0,
        totalTasks: 0,
        totalResources: 0,
      })
      .mockResolvedValueOnce({
        isValid: true,
        errors: [],
        plan: {
          title: "Backend Engineering",
          description: "Systems track",
          days: [
            {
              dayNumber: 1,
              title: "Intro",
              description: null,
              phaseTitle: "Foundations",
              phaseOrder: 0,
              tasks: [
                {
                  title: "Study HTTP",
                  description: null,
                  priority: "medium",
                  estimatedMinutes: 30,
                  notes: null,
                  resources: [],
                },
              ],
            },
          ],
        },
        duplicatePlanId: "plan-1",
        duplicatePlanTitle: "Backend Engineering",
        suggestedTitle: "Backend Engineering (Copy)",
        totalPhases: 1,
        totalDays: 1,
        totalTasks: 1,
        totalResources: 0,
      });

    vi.mocked(commands.importPlan).mockResolvedValue({
      plan: {
        ...samplePlan,
        id: "plan-2",
        title: "Backend Engineering (Copy)",
        status: "draft",
      },
      days: [],
    });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PlansPage />
      </AppProviders>,
    );

    await screen.findByText("Backend Engineering");
    await user.click(screen.getByRole("button", { name: "Import Plan" }));
    expect(await screen.findByText("Import Learning Plan")).toBeInTheDocument();

    const fileInput = screen.getByLabelText("Select plan file");
    const badCsv = new File(["bad,csv"], "bad.csv", { type: "text/csv" });
    await user.upload(fileInput, badCsv);

    expect(await screen.findByText(/Validation failed/i)).toBeInTheDocument();
    expect(screen.getByText(/estimated_minutes must be a positive integer/i)).toBeInTheDocument();

    const goodJson = new File(['{"schemaVersion":1}'], "good.json", {
      type: "application/json",
    });
    await user.upload(fileInput, goodJson);

    expect(await screen.findByText(/Will import as draft/i)).toBeInTheDocument();
    expect(screen.getByText(/A plan titled/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Imported Plan Title/i)).toHaveValue(
      "Backend Engineering (Copy)",
    );

    await user.click(screen.getByRole("button", { name: "Confirm Import" }));

    await waitFor(() => {
      expect(commands.importPlan).toHaveBeenCalledWith({
        format: "json",
        content: '{"schemaVersion":1}',
        overrideTitle: "Backend Engineering (Copy)",
        allowDuplicateCopy: false,
      });
    });

    expect(
      await screen.findByText(/Imported "Backend Engineering \(Copy\)" as draft\./i),
    ).toBeInTheDocument();
  });

  it("exports plan as JSON and CSV", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.exportPlanJson).mockResolvedValue('{"schemaVersion":1}');
    vi.mocked(commands.exportPlanCsv).mockResolvedValue("plan_title,...");

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PlansPage />
      </AppProviders>,
    );

    await screen.findByText("Backend Engineering");
    await user.click(screen.getByRole("button", { name: "Export Backend Engineering JSON" }));
    expect(await screen.findByText(/Exported "Backend Engineering" as JSON\./i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Export Backend Engineering CSV" }));
    expect(await screen.findByText(/Exported "Backend Engineering" as CSV\./i)).toBeInTheDocument();
  });

  it("supports pasting CSV/JSON content directly and drag-and-dropping plan files", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    vi.mocked(commands.previewPlanImport).mockResolvedValue({
      isValid: true,
      errors: [],
      plan: {
        title: "Rust Bootcamp",
        description: null,
        days: [
          {
            dayNumber: 1,
            title: "Ownership",
            description: null,
            phaseTitle: "Core",
            phaseOrder: 0,
            tasks: [],
          },
        ],
      },
      duplicatePlanId: null,
      duplicatePlanTitle: null,
      suggestedTitle: null,
      totalPhases: 1,
      totalDays: 1,
      totalTasks: 0,
      totalResources: 0,
    });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PlansPage />
      </AppProviders>,
    );

    await screen.findByText("Backend Engineering");
    await user.click(screen.getByRole("button", { name: "Import Plan" }));

    // Paste CSV directly into textarea
    const pasteBox = screen.getByLabelText("Paste plan JSON or CSV");
    await user.click(pasteBox);
    await user.paste("plan_title,day_number,day_title\nRust Bootcamp,1,Ownership");

    await waitFor(() => {
      expect(commands.previewPlanImport).toHaveBeenCalledWith(
        "csv",
        "plan_title,day_number,day_title\nRust Bootcamp,1,Ownership",
        null,
      );
    });
    expect(await screen.findByText("Rust Bootcamp")).toBeInTheDocument();

    // Unsupported dropped file shows clear error
    const dropzone = screen.getByTestId("plan-dropzone");
    const badFile = new File(["hello"], "notes.txt", { type: "text/plain" });
    fireEvent.drop(dropzone, { dataTransfer: { files: [badFile] } });
    expect(await screen.findByText(/Unsupported file type/i)).toBeInTheDocument();

    // Dropping a valid .json file previews it
    const jsonFile = new File(['{"schemaVersion":1}'], "bootcamp.json", {
      type: "application/json",
    });
    fireEvent.drop(dropzone, { dataTransfer: { files: [jsonFile] } });

    await waitFor(() => {
      expect(commands.previewPlanImport).toHaveBeenLastCalledWith(
        "json",
        '{"schemaVersion":1}',
        null,
      );
    });
    expect(await screen.findByText(/bootcamp\.json/i)).toBeInTheDocument();
  });

  it("provides copyable and viewable JSON and CSV conversion prompts", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PlansPage />
      </AppProviders>,
    );

    await screen.findByText("Backend Engineering");
    await user.click(screen.getByRole("button", { name: "Import Plan" }));

    const writeTextSpy = vi.spyOn(navigator.clipboard, "writeText");

    await user.click(screen.getByRole("button", { name: "Copy JSON Prompt" }));
    expect(writeTextSpy).toHaveBeenCalledWith(
      expect.stringContaining('"schemaVersion": 1'),
    );
    expect(await screen.findByRole("button", { name: "Copied JSON Prompt" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Copy CSV Prompt" }));
    expect(writeTextSpy).toHaveBeenCalledWith(
      expect.stringContaining("plan_title,plan_description,day_number"),
    );
    expect(await screen.findByRole("button", { name: "Copied CSV Prompt" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "View Prompt" }));
    expect(screen.getByTestId("conversion-prompt-preview")).toBeInTheDocument();
  });

  it("manages focus, Escape close, and accessible description on PlanImportModal", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    render(
      <AppProviders queryClient={client} enableRolloverLifecycle={false}>
        <PlansPage />
      </AppProviders>,
    );

    const importBtn = await screen.findByRole("button", { name: "Import Plan" });
    importBtn.focus();
    await user.click(importBtn);

    const dialog = await screen.findByRole("dialog", { name: "Import Learning Plan" });
    expect(dialog).toHaveAttribute("aria-describedby", "plan-import-title-description");

    await waitFor(() => {
      expect(dialog.contains(document.activeElement)).toBe(true);
    });

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Import Learning Plan" })).not.toBeInTheDocument();
    });
    await waitFor(() => {
      expect(importBtn).toHaveFocus();
    });
  });
});

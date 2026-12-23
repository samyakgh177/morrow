import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { resetUpdaterStoreForTests, useUpdaterStore } from "../updates/updater-store";
import { UpdatesSection } from "./UpdatesSection";

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: vi.fn(async () => "0.1.0"),
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: vi.fn(async () => {}),
}));

function makeMockUpdate(overrides: Partial<Update> = {}): Update {
  return {
    rid: 1,
    available: true,
    currentVersion: "0.1.0",
    version: "0.1.1",
    date: "2026-12-15T10:00:00Z",
    body: "- Faster Today view\n- Bug fixes",
    rawJson: {},
    download: vi.fn(async () => {}),
    install: vi.fn(async () => {}),
    downloadAndInstall: vi.fn(async () => {}),
    close: vi.fn(async () => {}),
    ...overrides,
  } as unknown as Update;
}

describe("UpdatesSection and updater store", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
    resetUpdaterStoreForTests();
    vi.mocked(getVersion).mockResolvedValue("0.1.0");
  });

  it("displays installed version and transitions to Up to date when no update is available", async () => {
    const user = userEvent.setup();
    vi.mocked(check).mockResolvedValue(null);

    await useUpdaterStore.getState().initializeInstalledVersion();
    render(<UpdatesSection />);

    expect(screen.getByText("v0.1.0")).toBeInTheDocument();
    expect(screen.getByText("Idle")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Check for Updates" }));

    expect(await screen.findByText("Up to date")).toBeInTheDocument();
    expect(screen.getByText("Morrow v0.1.0 is up to date.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Download Update" })).not.toBeInTheDocument();
  });

  it("displays available version and release notes when an update exists", async () => {
    const user = userEvent.setup();
    const mockUpdate = makeMockUpdate({
      currentVersion: "0.1.0",
      version: "0.1.1",
      body: "Added keyboard shortcuts and stability improvements.",
    });
    vi.mocked(check).mockResolvedValue(mockUpdate);

    render(<UpdatesSection />);
    await user.click(screen.getByRole("button", { name: "Check for Updates" }));

    expect(await screen.findByText("Update available")).toBeInTheDocument();
    expect(screen.getByText("v0.1.1")).toBeInTheDocument();
    expect(
      screen.getByText("Added keyboard shortcuts and stability improvements."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Download Update" })).toBeInTheDocument();
  });

  it("handles failed update checks and network disconnection gracefully", async () => {
    const user = userEvent.setup();
    vi.mocked(check).mockRejectedValueOnce(new Error("Network error: DNS lookup failed"));

    render(<UpdatesSection />);
    await user.click(screen.getByRole("button", { name: "Check for Updates" }));

    expect(await screen.findByText("Error")).toBeInTheDocument();
    expect(screen.getByText("Network error: DNS lookup failed")).toBeInTheDocument();

    // Automatic startup check with network disconnection stays calm (does not surface error state)
    resetUpdaterStoreForTests();
    vi.mocked(check).mockRejectedValueOnce(new Error("Offline"));
    await act(async () => {
      await useUpdaterStore.getState().runStartupUpdateCheck();
    });
    expect(useUpdaterStore.getState().status).toBe("idle");
  });

  it("tracks download progress and requires explicit user confirmation before restart", async () => {
    const user = userEvent.setup();
    let resolveDownload!: () => void;
    const downloadDeferred = new Promise<void>((resolve) => {
      resolveDownload = resolve;
    });

    const installSpy = vi.fn(async () => {});
    const downloadSpy = vi.fn(async (onEvent?: (e: DownloadEvent) => void) => {
      onEvent?.({ event: "Started", data: { contentLength: 1000 } });
      onEvent?.({ event: "Progress", data: { chunkLength: 400 } });
      await downloadDeferred;
      onEvent?.({ event: "Progress", data: { chunkLength: 600 } });
      onEvent?.({ event: "Finished" });
    });

    const mockUpdate = makeMockUpdate({
      download: downloadSpy,
      install: installSpy,
    });
    vi.mocked(check).mockResolvedValue(mockUpdate);

    render(<UpdatesSection />);
    await user.click(screen.getByRole("button", { name: "Check for Updates" }));
    await user.click(await screen.findByRole("button", { name: "Download Update" }));

    expect(await screen.findByText("Downloading…")).toBeInTheDocument();
    expect(screen.getByText(/40%/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeDisabled();

    await act(async () => {
      resolveDownload();
    });

    expect(await screen.findByText("Ready to install")).toBeInTheDocument();
    expect(installSpy).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();

    // Clicking Install and Restart opens confirmation dialog instead of restarting immediately
    await user.click(screen.getByRole("button", { name: "Install and Restart" }));
    expect(await screen.findByText("Install Update and Restart")).toBeInTheDocument();
    expect(screen.getByText(/Morrow must restart to complete the installation/i)).toBeInTheDocument();
    expect(installSpy).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();

    // Cancelling keeps app running without installing
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(installSpy).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();

    // Confirming installs and relaunches
    await user.click(screen.getByRole("button", { name: "Install and Restart" }));
    await user.click(await screen.findByRole("button", { name: "Confirm Install & Restart" }));

    await waitFor(() => {
      expect(installSpy).toHaveBeenCalledTimes(1);
      expect(relaunch).toHaveBeenCalledTimes(1);
    });
  });

  it("handles failed downloads without crashing or restarting", async () => {
    const user = userEvent.setup();
    const mockUpdate = makeMockUpdate({
      download: vi.fn(async () => {
        throw new Error("Signature verification failed");
      }),
    });
    vi.mocked(check).mockResolvedValue(mockUpdate);

    render(<UpdatesSection />);
    await user.click(screen.getByRole("button", { name: "Check for Updates" }));
    await user.click(await screen.findByRole("button", { name: "Download Update" }));

    expect(await screen.findByText("Error")).toBeInTheDocument();
    expect(screen.getByText("Signature verification failed")).toBeInTheDocument();
    expect(relaunch).not.toHaveBeenCalled();
  });

  it("persists automatic-check preference and respects it on startup", async () => {
    const user = userEvent.setup();
    vi.mocked(check).mockResolvedValue(null);

    render(<UpdatesSection />);
    const toggle = screen.getByLabelText(/Automatically check for updates/i);
    expect(toggle).toBeChecked();

    await user.click(toggle);
    expect(toggle).not.toBeChecked();
    expect(window.localStorage.getItem("morrow.updater.autoCheckEnabled")).toBe("false");

    resetUpdaterStoreForTests();
    expect(useUpdaterStore.getState().autoCheckEnabled).toBe(false);
    await act(async () => {
      await useUpdaterStore.getState().runStartupUpdateCheck();
    });
    expect(check).not.toHaveBeenCalled();
  });

  it("prevents concurrent update checks and repeated automatic checks in the same session", async () => {
    let resolveCheck!: (value: Update | null) => void;
    vi.mocked(check).mockImplementation(
      () =>
        new Promise<Update | null>((resolve) => {
          resolveCheck = resolve;
        }),
    );

    const p1 = useUpdaterStore.getState().checkForUpdates();
    const p2 = useUpdaterStore.getState().checkForUpdates();
    expect(check).toHaveBeenCalledTimes(1);

    resolveCheck(null);
    await Promise.all([p1, p2]);

    // First automatic startup check runs once, second in the same session is a no-op
    vi.mocked(check).mockResolvedValue(null);
    await useUpdaterStore.getState().runStartupUpdateCheck();
    await useUpdaterStore.getState().runStartupUpdateCheck();
    expect(check).toHaveBeenCalledTimes(2);
  });
});

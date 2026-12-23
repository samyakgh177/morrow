import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { create } from "zustand";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "up_to_date"
  | "update_available"
  | "downloading"
  | "ready_to_install"
  | "installing"
  | "error";

export interface DownloadProgress {
  downloadedBytes: number;
  totalBytes: number | null;
  percentage: number | null;
}

const AUTO_CHECK_STORAGE_KEY = "morrow.updater.autoCheckEnabled";
const LAST_CHECK_STORAGE_KEY = "morrow.updater.lastSuccessfulCheckAt";
const FALLBACK_APP_VERSION = "0.1.0";

function readAutoCheckPreference(): boolean {
  try {
    const raw = window.localStorage.getItem(AUTO_CHECK_STORAGE_KEY);
    if (raw === null) return true;
    return raw !== "false";
  } catch {
    return true;
  }
}

function writeAutoCheckPreference(enabled: boolean): void {
  try {
    window.localStorage.setItem(AUTO_CHECK_STORAGE_KEY, enabled ? "true" : "false");
  } catch {
    // Ignore storage failures in restricted environments.
  }
}

function readLastSuccessfulCheckAt(): string | null {
  try {
    const raw = window.localStorage.getItem(LAST_CHECK_STORAGE_KEY);
    return raw && raw.trim().length > 0 ? raw : null;
  } catch {
    return null;
  }
}

function writeLastSuccessfulCheckAt(timestampIso: string): void {
  try {
    window.localStorage.setItem(LAST_CHECK_STORAGE_KEY, timestampIso);
  } catch {
    // Ignore storage failures in restricted environments.
  }
}

function formatUpdaterError(err: unknown, fallback: string): string {
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  if (typeof err === "string" && err.trim().length > 0) {
    return err;
  }
  return fallback;
}

export interface UpdaterState {
  status: UpdateStatus;
  installedVersion: string;
  availableVersion: string | null;
  releaseNotes: string | null;
  releaseDate: string | null;
  lastSuccessfulCheckAt: string | null;
  autoCheckEnabled: boolean;
  downloadProgress: DownloadProgress | null;
  errorMessage: string | null;
  pendingUpdate: Update | null;
  hasAttemptedStartupCheck: boolean;
  bannerDismissed: boolean;

  initializeInstalledVersion: () => Promise<void>;
  setAutoCheckEnabled: (enabled: boolean) => void;
  checkForUpdates: (options?: { silentOnError?: boolean }) => Promise<void>;
  runStartupUpdateCheck: () => Promise<void>;
  downloadUpdate: () => Promise<void>;
  installAndRestart: () => Promise<void>;
  dismissBanner: () => void;
}

let inFlightCheck: Promise<void> | null = null;

export const useUpdaterStore = create<UpdaterState>((set, get) => ({
  status: "idle",
  installedVersion: FALLBACK_APP_VERSION,
  availableVersion: null,
  releaseNotes: null,
  releaseDate: null,
  lastSuccessfulCheckAt: readLastSuccessfulCheckAt(),
  autoCheckEnabled: readAutoCheckPreference(),
  downloadProgress: null,
  errorMessage: null,
  pendingUpdate: null,
  hasAttemptedStartupCheck: false,
  bannerDismissed: false,

  initializeInstalledVersion: async () => {
    try {
      const version = await getVersion();
      if (version && version.trim().length > 0) {
        set({ installedVersion: version });
      }
    } catch {
      // Non-Tauri browser/test environments keep the fallback version.
    }
  },

  setAutoCheckEnabled: (enabled) => {
    writeAutoCheckPreference(enabled);
    set({ autoCheckEnabled: enabled });
  },

  checkForUpdates: async (options) => {
    if (inFlightCheck) {
      return inFlightCheck;
    }

    const currentStatus = get().status;
    if (currentStatus === "downloading" || currentStatus === "installing") {
      return;
    }

    const silentOnError = options?.silentOnError ?? false;

    const run = (async () => {
      set({
        status: "checking",
        errorMessage: null,
        downloadProgress: null,
      });

      try {
        const update = await check();
        const checkedAt = new Date().toISOString();
        writeLastSuccessfulCheckAt(checkedAt);

        const previous = get().pendingUpdate;
        if (previous && previous !== update) {
          await previous.close().catch(() => {});
        }

        if (update) {
          set({
            status: "update_available",
            installedVersion: update.currentVersion || get().installedVersion,
            availableVersion: update.version,
            releaseNotes: update.body ?? null,
            releaseDate: update.date ?? null,
            lastSuccessfulCheckAt: checkedAt,
            pendingUpdate: update,
            bannerDismissed: false,
            errorMessage: null,
          });
        } else {
          set({
            status: "up_to_date",
            availableVersion: get().installedVersion,
            releaseNotes: null,
            releaseDate: null,
            lastSuccessfulCheckAt: checkedAt,
            pendingUpdate: null,
            errorMessage: null,
          });
        }
      } catch (err) {
        if (silentOnError) {
          set({ status: "idle" });
          return;
        }
        set({
          status: "error",
          errorMessage: formatUpdaterError(
            err,
            "Unable to check for updates. Verify your network connection and try again.",
          ),
        });
      } finally {
        inFlightCheck = null;
      }
    })();

    inFlightCheck = run;
    return run;
  },

  runStartupUpdateCheck: async () => {
    const { autoCheckEnabled, hasAttemptedStartupCheck } = get();
    if (!autoCheckEnabled || hasAttemptedStartupCheck) {
      return;
    }
    set({ hasAttemptedStartupCheck: true });
    await get().checkForUpdates({ silentOnError: true });
  },

  downloadUpdate: async () => {
    const { pendingUpdate, status } = get();
    if (!pendingUpdate || status !== "update_available") {
      return;
    }

    let downloadedBytes = 0;
    let totalBytes: number | null = null;

    set({
      status: "downloading",
      errorMessage: null,
      downloadProgress: {
        downloadedBytes: 0,
        totalBytes: null,
        percentage: null,
      },
    });

    try {
      await pendingUpdate.download((event: DownloadEvent) => {
        if (event.event === "Started") {
          totalBytes = event.data.contentLength ?? null;
          downloadedBytes = 0;
          set({
            downloadProgress: {
              downloadedBytes: 0,
              totalBytes,
              percentage: totalBytes && totalBytes > 0 ? 0 : null,
            },
          });
        } else if (event.event === "Progress") {
          downloadedBytes += event.data.chunkLength;
          const percentage =
            totalBytes && totalBytes > 0
              ? Math.min(100, Math.round((downloadedBytes / totalBytes) * 100))
              : null;
          set({
            downloadProgress: {
              downloadedBytes,
              totalBytes,
              percentage,
            },
          });
        } else if (event.event === "Finished") {
          set({
            downloadProgress: {
              downloadedBytes,
              totalBytes,
              percentage: totalBytes && totalBytes > 0 ? 100 : null,
            },
          });
        }
      });

      set({ status: "ready_to_install" });
    } catch (err) {
      set({
        status: "error",
        errorMessage: formatUpdaterError(
          err,
          "Failed to download or verify the update package.",
        ),
      });
    }
  },

  installAndRestart: async () => {
    const { pendingUpdate, status } = get();
    if (!pendingUpdate || status !== "ready_to_install") {
      return;
    }

    set({
      status: "installing",
      errorMessage: null,
    });

    try {
      await pendingUpdate.install();
      await relaunch();
    } catch (err) {
      set({
        status: "error",
        errorMessage: formatUpdaterError(
          err,
          "Failed to install the update. Your existing data has not been modified.",
        ),
      });
    }
  },

  dismissBanner: () => set({ bannerDismissed: true }),
}));

export function resetUpdaterStoreForTests(): void {
  inFlightCheck = null;
  useUpdaterStore.setState({
    status: "idle",
    installedVersion: FALLBACK_APP_VERSION,
    availableVersion: null,
    releaseNotes: null,
    releaseDate: null,
    lastSuccessfulCheckAt: readLastSuccessfulCheckAt(),
    autoCheckEnabled: readAutoCheckPreference(),
    downloadProgress: null,
    errorMessage: null,
    pendingUpdate: null,
    hasAttemptedStartupCheck: false,
    bannerDismissed: false,
  });
}

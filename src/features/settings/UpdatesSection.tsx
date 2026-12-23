import { useState } from "react";
import { Download, RefreshCw, RotateCcw } from "lucide-react";
import {
  AlertBanner,
  Badge,
  Button,
  Card,
  Dialog,
  SectionHeading,
} from "../../components/ui";
import { useUpdaterStore, type UpdateStatus } from "../updates/updater-store";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatCheckTimestamp(iso: string | null): string {
  if (!iso) return "Never";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso;
  return parsed.toLocaleString();
}

function statusBadgeMeta(status: UpdateStatus): {
  label: string;
  tone: "neutral" | "accent" | "success" | "warning" | "danger";
} {
  switch (status) {
    case "idle":
      return { label: "Idle", tone: "neutral" };
    case "checking":
      return { label: "Checking…", tone: "accent" };
    case "up_to_date":
      return { label: "Up to date", tone: "success" };
    case "update_available":
      return { label: "Update available", tone: "accent" };
    case "downloading":
      return { label: "Downloading…", tone: "accent" };
    case "ready_to_install":
      return { label: "Ready to install", tone: "success" };
    case "installing":
      return { label: "Installing…", tone: "warning" };
    case "error":
      return { label: "Error", tone: "danger" };
  }
}

export function UpdatesSection() {
  const [confirmInstallOpen, setConfirmInstallOpen] = useState(false);

  const status = useUpdaterStore((s) => s.status);
  const installedVersion = useUpdaterStore((s) => s.installedVersion);
  const availableVersion = useUpdaterStore((s) => s.availableVersion);
  const releaseNotes = useUpdaterStore((s) => s.releaseNotes);
  const releaseDate = useUpdaterStore((s) => s.releaseDate);
  const lastSuccessfulCheckAt = useUpdaterStore((s) => s.lastSuccessfulCheckAt);
  const autoCheckEnabled = useUpdaterStore((s) => s.autoCheckEnabled);
  const downloadProgress = useUpdaterStore((s) => s.downloadProgress);
  const errorMessage = useUpdaterStore((s) => s.errorMessage);
  const setAutoCheckEnabled = useUpdaterStore((s) => s.setAutoCheckEnabled);
  const checkForUpdates = useUpdaterStore((s) => s.checkForUpdates);
  const downloadUpdate = useUpdaterStore((s) => s.downloadUpdate);
  const installAndRestart = useUpdaterStore((s) => s.installAndRestart);

  const badge = statusBadgeMeta(status);
  const isBusy = status === "checking" || status === "downloading" || status === "installing";

  const latestVersionDisplay =
    availableVersion ?? (status === "up_to_date" ? installedVersion : "Not checked yet");

  return (
    <Card padding="lg">
      <div className="space-y-5">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <SectionHeading
            title="Application Updates"
            description="Check for signed Morrow releases via GitHub Releases. Your local SQLite database and settings are preserved across updates."
          />
          <Badge tone={badge.tone}>{badge.label}</Badge>
        </div>

        <dl className="grid grid-cols-1 gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5 text-sm sm:grid-cols-3">
          <div>
            <dt className="text-xs text-[var(--text-secondary)]">Installed version</dt>
            <dd className="mt-0.5 font-medium text-[var(--text-primary)] tabular-nums">
              v{installedVersion}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--text-secondary)]">Latest available version</dt>
            <dd className="mt-0.5 font-medium text-[var(--text-primary)] tabular-nums">
              {availableVersion ? `v${availableVersion}` : latestVersionDisplay}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--text-secondary)]">Last successful check</dt>
            <dd className="mt-0.5 font-medium text-[var(--text-primary)] tabular-nums">
              {formatCheckTimestamp(lastSuccessfulCheckAt)}
            </dd>
          </div>
        </dl>

        <label className="flex items-start gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-sm">
          <input
            type="checkbox"
            checked={autoCheckEnabled}
            onChange={(e) => setAutoCheckEnabled(e.target.checked)}
            className="mt-1 h-4 w-4 rounded border-[var(--border-subtle)] accent-[var(--accent)]"
          />
          <span>
            <span className="block font-medium text-[var(--text-primary)]">
              Automatically check for updates
            </span>
            <span className="block text-xs text-[var(--text-secondary)]">
              Performs one non-blocking check after startup. Updates are never downloaded or
              installed without your confirmation.
            </span>
          </span>
        </label>

        {status === "downloading" && downloadProgress && (
          <div className="space-y-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
            <div className="flex items-center justify-between text-xs text-[var(--text-secondary)] tabular-nums">
              <span>Downloading verified update…</span>
              <span>
                {downloadProgress.percentage !== null
                  ? `${downloadProgress.percentage}%`
                  : formatBytes(downloadProgress.downloadedBytes)}
                {downloadProgress.totalBytes !== null &&
                  ` (${formatBytes(downloadProgress.downloadedBytes)} / ${formatBytes(downloadProgress.totalBytes)})`}
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
              <div
                role="progressbar"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={downloadProgress.percentage ?? 0}
                className="h-full bg-[var(--accent)] transition-[width] duration-150"
                style={{ width: `${downloadProgress.percentage ?? 25}%` }}
              />
            </div>
          </div>
        )}

        {(status === "update_available" ||
          status === "downloading" ||
          status === "ready_to_install" ||
          status === "installing") &&
          releaseNotes && (
            <div className="space-y-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3.5">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Release Notes {availableVersion ? `— v${availableVersion}` : ""}
                </h3>
                {releaseDate && (
                  <span className="text-xs text-[var(--text-muted)] tabular-nums">
                    {formatCheckTimestamp(releaseDate)}
                  </span>
                )}
              </div>
              <p className="whitespace-pre-wrap text-sm text-[var(--text-primary)]">
                {releaseNotes}
              </p>
            </div>
          )}

        {status === "error" && errorMessage && (
          <AlertBanner tone="danger">{errorMessage}</AlertBanner>
        )}

        {status === "up_to_date" && (
          <AlertBanner tone="success">
            Morrow v{installedVersion} is up to date.
          </AlertBanner>
        )}

        <div className="flex flex-wrap items-center gap-2.5">
          <Button
            variant="secondary"
            disabled={isBusy}
            onClick={() => void checkForUpdates()}
          >
            <RefreshCw className={`h-3.5 w-3.5 ${status === "checking" ? "animate-spin" : ""}`} />
            {status === "checking" ? "Checking…" : "Check for Updates"}
          </Button>

          {status === "update_available" && (
            <Button
              variant="primary"
              disabled={isBusy}
              onClick={() => void downloadUpdate()}
            >
              <Download className="h-3.5 w-3.5" />
              Download Update
            </Button>
          )}

          {status === "ready_to_install" && (
            <Button
              variant="primary"
              disabled={isBusy}
              onClick={() => setConfirmInstallOpen(true)}
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Install and Restart
            </Button>
          )}
        </div>
      </div>

      <Dialog
        open={confirmInstallOpen}
        onClose={() => setConfirmInstallOpen(false)}
        isBusy={status === "installing"}
        titleId="confirm-update-install-title"
        title="Install Update and Restart"
        description={
          availableVersion
            ? `Morrow v${availableVersion} has been downloaded and verified.`
            : "The update has been downloaded and verified."
        }
      >
        <div className="space-y-4 text-sm text-[var(--text-secondary)]">
          <p>
            Morrow must restart to complete the installation. Your local SQLite database, settings,
            backups, tasks, habits, plans, notes, journal entries, and history will be preserved.
          </p>
          <div className="flex justify-end gap-2 pt-2">
            <Button
              variant="secondary"
              disabled={status === "installing"}
              onClick={() => setConfirmInstallOpen(false)}
            >
              Cancel
            </Button>
            <Button
              variant="primary"
              disabled={status === "installing"}
              onClick={() => {
                setConfirmInstallOpen(false);
                void installAndRestart();
              }}
            >
              Confirm Install & Restart
            </Button>
          </div>
        </div>
      </Dialog>
    </Card>
  );
}

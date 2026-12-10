import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, DatabaseBackup, RefreshCw, ShieldCheck } from "lucide-react";
import {
  commands,
  type BackupCategory,
  type BackupIntegrityStatus,
  type BackupMetadata,
  type RestorePreflight,
} from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";
import {
  AlertBanner,
  Badge,
  Button,
  Card,
  Dialog,
  EmptyState,
  LoadingState,
  SectionHeading,
} from "../../components/ui";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatCategory(category: BackupCategory): string {
  switch (category) {
    case "manual":
      return "Manual";
    case "auto":
      return "Scheduled";
    case "pre_migration":
      return "Pre-Migration";
    case "pre_import":
      return "Pre-Import";
    case "pre_restore":
      return "Pre-Restore";
  }
}

function integrityBadge(status: BackupIntegrityStatus): {
  label: string;
  tone: "success" | "warning" | "danger" | "neutral";
} {
  switch (status) {
    case "valid":
      return { label: "Valid", tone: "success" };
    case "incompatible_schema":
      return { label: "Newer Schema", tone: "warning" };
    case "invalid":
      return { label: "Invalid", tone: "danger" };
    case "unchecked":
      return { label: "Unchecked", tone: "neutral" };
  }
}

export function BackupSection() {
  const queryClient = useQueryClient();
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [pendingRestore, setPendingRestore] = useState<RestorePreflight | null>(null);

  const {
    data: backups = [],
    isLoading,
    error: listError,
    refetch,
  } = useQuery({
    queryKey: queryKeys.backups,
    queryFn: () => commands.listBackups(),
  });

  const createMutation = useMutation({
    mutationFn: () => commands.createManualBackup(),
    onSuccess: async (created) => {
      setActionError(null);
      setStatusMessage(`Created verified backup: ${created.filename}`);
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.backups] });
    },
    onError: (err) => {
      setStatusMessage(null);
      setActionError(getErrorMessage(err, "Failed to create backup."));
    },
  });

  const verifyMutation = useMutation({
    mutationFn: (backupId: string) => commands.verifyBackup(backupId),
    onSuccess: async (verified) => {
      setActionError(null);
      setStatusMessage(
        verified.integrityStatus === "valid"
          ? `Backup ${verified.filename} passed integrity verification.`
          : `Backup ${verified.filename} verification: ${verified.integrityMessage ?? verified.integrityStatus}`,
      );
      await queryClient.invalidateQueries({ queryKey: [...queryKeys.backups] });
    },
    onError: (err) => {
      setStatusMessage(null);
      setActionError(getErrorMessage(err, "Failed to verify backup."));
    },
  });

  const preflightMutation = useMutation({
    mutationFn: (backupId: string) => commands.getRestorePreflight(backupId),
    onSuccess: (preflight) => {
      setActionError(null);
      if (preflight.backup.integrityStatus !== "valid") {
        setStatusMessage(null);
        setActionError(
          preflight.backup.integrityMessage ?? "Selected backup cannot be restored.",
        );
        return;
      }
      setPendingRestore(preflight);
    },
    onError: (err) => {
      setStatusMessage(null);
      setActionError(getErrorMessage(err, "Failed to inspect backup before restore."));
    },
  });

  const restoreMutation = useMutation({
    mutationFn: (backupId: string) => commands.restoreBackup(backupId),
    onSuccess: async (res) => {
      setPendingRestore(null);
      setActionError(null);
      setStatusMessage(
        `Restored ${res.restoredBackupId}. Pre-restore safety backup saved as ${res.preRestoreBackupId}.`,
      );
      await queryClient.invalidateQueries();
    },
    onError: (err) => {
      setPendingRestore(null);
      setStatusMessage(null);
      setActionError(getErrorMessage(err, "Backup restore failed."));
    },
  });

  return (
    <Card padding="lg" aria-labelledby="backup-restore-heading" className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <SectionHeading id="backup-restore-heading" title="Backup & Restore" />
          <p className="text-sm text-[var(--text-secondary)]">
            Scheduled automatic backups run at most once per logical day when Morrow launches.
            Manual backups are never automatically deleted.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void refetch()}
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Refresh
          </Button>
          <Button
            variant="primary"
            size="sm"
            disabled={createMutation.isPending}
            onClick={() => createMutation.mutate()}
          >
            <DatabaseBackup className="h-3.5 w-3.5" />
            {createMutation.isPending ? "Creating…" : "Create Backup"}
          </Button>
        </div>
      </div>

      {statusMessage && (
        <AlertBanner tone="success">{statusMessage}</AlertBanner>
      )}

      {(actionError || listError) && (
        <AlertBanner tone="danger">
          {actionError ?? getErrorMessage(listError, "Failed to load backups.")}
        </AlertBanner>
      )}

      {isLoading ? (
        <LoadingState label="Loading backups…" />
      ) : backups.length === 0 ? (
        <EmptyState
          title="No backups found yet"
          description="Create a manual backup to snapshot your workspace."
        />
      ) : (
        <ul className="divide-y divide-[var(--border-subtle)] rounded-[var(--radius-md)] border border-[var(--border-subtle)]">
          {backups.map((backup: BackupMetadata) => {
            const badge = integrityBadge(backup.integrityStatus);
            return (
              <li
                key={backup.id}
                className="flex flex-wrap items-center justify-between gap-3 px-3.5 py-2.5 text-xs"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium text-[var(--text-primary)]">
                      {backup.filename}
                    </span>
                    <Badge tone="neutral">{formatCategory(backup.category)}</Badge>
                    <Badge tone={badge.tone}>{badge.label}</Badge>
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)] tabular-nums">
                    Created {new Date(backup.createdAt).toLocaleString()} ·{" "}
                    {formatBytes(backup.sizeBytes ?? 0)}
                    {backup.schemaVersion !== null && ` · Schema v${backup.schemaVersion}`}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={verifyMutation.isPending}
                    onClick={() => verifyMutation.mutate(backup.id)}
                  >
                    <ShieldCheck className="h-3.5 w-3.5" />
                    Verify
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={
                      backup.integrityStatus !== "valid" ||
                      preflightMutation.isPending ||
                      restoreMutation.isPending
                    }
                    onClick={() => preflightMutation.mutate(backup.id)}
                  >
                    Restore
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <Dialog
        open={Boolean(pendingRestore)}
        onClose={() => {
          if (!restoreMutation.isPending) setPendingRestore(null);
        }}
        titleId="restore-confirm-title"
        title="Confirm Backup Restore"
      >
        {pendingRestore && (
          <div className="space-y-4">
            <p className="text-xs text-[var(--text-secondary)]">
              Restoring <strong className="text-[var(--text-primary)]">{pendingRestore.backup.filename}</strong> will replace your
              current workspace data. Morrow will automatically create and verify a safety
              backup before replacing the database.
            </p>

            {(pendingRestore.hasActiveTimer || pendingRestore.inProgressTaskCount > 0) && (
              <AlertBanner tone="warning">
                <div className="flex items-start gap-2">
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                  <div className="space-y-1">
                    {pendingRestore.hasActiveTimer && (
                      <p>
                        <strong>Active timer running:</strong>{" "}
                        {pendingRestore.activeTimerTaskTitle ?? "Current task"}. Restoring will
                        replace the active timer state.
                      </p>
                    )}
                    {pendingRestore.inProgressTaskCount > 0 && (
                      <p>
                        {pendingRestore.inProgressTaskCount} in-progress task(s) exist in the
                        current workspace.
                      </p>
                    )}
                  </div>
                </div>
              </AlertBanner>
            )}

            <div className="flex justify-end gap-2 pt-2">
              <Button
                variant="secondary"
                size="sm"
                disabled={restoreMutation.isPending}
                onClick={() => setPendingRestore(null)}
              >
                Cancel
              </Button>
              <Button
                variant="danger"
                size="sm"
                disabled={restoreMutation.isPending}
                onClick={() => restoreMutation.mutate(pendingRestore.backup.id)}
              >
                {restoreMutation.isPending ? "Restoring…" : "Confirm Restore"}
              </Button>
            </div>
          </div>
        )}
      </Dialog>
    </Card>
  );
}

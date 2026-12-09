import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, DatabaseBackup, RefreshCw, ShieldCheck } from "lucide-react";
import {
  commands,
  type BackupCategory,
  type BackupIntegrityStatus,
  type BackupMetadata,
  type RestorePreflight,
} from "../../lib/bindings";
import { getErrorMessage } from "../../lib/errors";
import { queryKeys } from "../../lib/query-keys";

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

function integrityBadge(status: BackupIntegrityStatus): { label: string; className: string } {
  switch (status) {
    case "valid":
      return {
        label: "Valid",
        className: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
      };
    case "incompatible_schema":
      return {
        label: "Newer Schema",
        className: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
      };
    case "invalid":
      return {
        label: "Invalid",
        className: "bg-red-500/15 text-red-700 dark:text-red-300",
      };
    case "unchecked":
      return {
        label: "Unchecked",
        className: "bg-zinc-500/15 text-zinc-700 dark:text-zinc-300",
      };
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
    <section
      aria-labelledby="backup-restore-heading"
      className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 shadow-xs"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2
            id="backup-restore-heading"
            className="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]"
          >
            Backup & Restore
          </h2>
          <p className="mt-1 text-sm text-[var(--text-secondary)]">
            Scheduled automatic backups run at most once per logical day when Morrow launches.
            Manual backups are never automatically deleted.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void refetch()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-canvas)]"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Refresh
          </button>
          <button
            type="button"
            disabled={createMutation.isPending}
            onClick={() => createMutation.mutate()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-white hover:opacity-95 disabled:opacity-50"
          >
            <DatabaseBackup className="h-3.5 w-3.5" />
            {createMutation.isPending ? "Creating…" : "Create Backup"}
          </button>
        </div>
      </div>

      {statusMessage && (
        <div
          role="status"
          className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-700 dark:text-emerald-300"
        >
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span>{statusMessage}</span>
        </div>
      )}

      {(actionError || listError) && (
        <div
          role="alert"
          className="rounded-lg border border-red-400/50 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
        >
          {actionError ?? getErrorMessage(listError, "Failed to load backups.")}
        </div>
      )}

      {isLoading ? (
        <div className="py-4 text-xs text-[var(--text-secondary)]">Loading backups…</div>
      ) : backups.length === 0 ? (
        <div className="rounded-lg border border-dashed border-[var(--border-subtle)] p-4 text-center text-xs text-[var(--text-secondary)]">
          No backups found yet. Create a manual backup to snapshot your workspace.
        </div>
      ) : (
        <ul className="divide-y divide-[var(--border-subtle)] rounded-lg border border-[var(--border-subtle)]">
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
                    <span className="rounded-md bg-[var(--bg-canvas)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                      {formatCategory(backup.category)}
                    </span>
                    <span className={`rounded-md px-2 py-0.5 text-[11px] font-medium ${badge.className}`}>
                      {badge.label}
                    </span>
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)]">
                    Created {new Date(backup.createdAt).toLocaleString()} ·{" "}
                    {formatBytes(backup.sizeBytes ?? 0)}
                    {backup.schemaVersion !== null && ` · Schema v${backup.schemaVersion}`}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={verifyMutation.isPending}
                    onClick={() => verifyMutation.mutate(backup.id)}
                    className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] font-medium hover:bg-[var(--bg-canvas)] disabled:opacity-50"
                  >
                    <ShieldCheck className="h-3.5 w-3.5" />
                    Verify
                  </button>
                  <button
                    type="button"
                    disabled={
                      backup.integrityStatus !== "valid" ||
                      preflightMutation.isPending ||
                      restoreMutation.isPending
                    }
                    onClick={() => preflightMutation.mutate(backup.id)}
                    className="rounded-md border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] font-medium hover:bg-[var(--bg-canvas)] disabled:opacity-40"
                  >
                    Restore
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      {pendingRestore && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="restore-confirm-title"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
        >
          <div className="w-full max-w-md space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-xl">
            <h3 id="restore-confirm-title" className="text-base font-semibold">
              Confirm Backup Restore
            </h3>
            <p className="text-xs text-[var(--text-secondary)]">
              Restoring <strong>{pendingRestore.backup.filename}</strong> will replace your
              current workspace data. Morrow will automatically create and verify a safety
              backup before replacing the database.
            </p>

            {(pendingRestore.hasActiveTimer || pendingRestore.inProgressTaskCount > 0) && (
              <div
                role="alert"
                className="flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-800 dark:text-amber-200"
              >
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
            )}

            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                disabled={restoreMutation.isPending}
                onClick={() => setPendingRestore(null)}
                className="rounded-lg border border-[var(--border-subtle)] px-3.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-canvas)]"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={restoreMutation.isPending}
                onClick={() => restoreMutation.mutate(pendingRestore.backup.id)}
                className="rounded-lg bg-red-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-red-700 disabled:opacity-50"
              >
                {restoreMutation.isPending ? "Restoring…" : "Confirm Restore"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

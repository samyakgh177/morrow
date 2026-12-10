import type { ReactNode } from "react";
import { Button } from "./Button";

export type AlertTone = "info" | "success" | "warning" | "danger";

const ALERT_CLASSES: Record<AlertTone, string> = {
  info: "border-[var(--info-border)] bg-[var(--info-bg)] text-[var(--info-text)]",
  success: "border-[var(--success-border)] bg-[var(--success-bg)] text-[var(--success-text)]",
  warning: "border-[var(--warning-border)] bg-[var(--warning-bg)] text-[var(--warning-text)]",
  danger: "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[var(--danger-text)]",
};

export function AlertBanner({
  tone = "info",
  children,
  onRetry,
  retryLabel = "Retry",
}: {
  tone?: AlertTone;
  children: ReactNode;
  onRetry?: () => void;
  retryLabel?: string;
}) {
  return (
    <div
      role={tone === "danger" || tone === "warning" ? "alert" : "status"}
      className={`flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border px-3.5 py-2.5 text-xs ${ALERT_CLASSES[tone]}`}
    >
      <div className="min-w-0 flex-1">{children}</div>
      {onRetry && (
        <Button variant="secondary" size="sm" onClick={onRetry}>
          {retryLabel}
        </Button>
      )}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="rounded-[var(--radius-lg)] border border-dashed border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-10 text-center">
      {icon && (
        <div className="mx-auto mb-2.5 flex h-9 w-9 items-center justify-center rounded-[var(--radius-md)] bg-[var(--bg-muted)] text-[var(--text-secondary)]">
          {icon}
        </div>
      )}
      <p className="text-sm font-medium text-[var(--text-primary)]">{title}</p>
      {description && (
        <p className="mx-auto mt-1 max-w-md text-xs text-[var(--text-secondary)]">{description}</p>
      )}
      {action && <div className="mt-4 flex justify-center">{action}</div>}
    </div>
  );
}

export function LoadingState({ label = "Loading…" }: { label?: string }) {
  return (
    <div
      role="status"
      className="rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5 py-6 text-sm text-[var(--text-secondary)] shadow-[var(--shadow-xs)]"
    >
      {label}
    </div>
  );
}

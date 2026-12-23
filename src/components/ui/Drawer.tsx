import { useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { useModalFocusTrap } from "../../features/timer/useModalFocusTrap";
import { IconButton } from "./Button";

export function Drawer({
  open,
  onClose,
  isBusy = false,
  titleId,
  title,
  subtitle,
  headerActions,
  maxWidthClass = "max-w-lg",
  children,
}: {
  open: boolean;
  onClose: () => void;
  isBusy?: boolean;
  titleId: string;
  title: string;
  subtitle?: string;
  headerActions?: ReactNode;
  maxWidthClass?: string;
  children: ReactNode;
}) {
  const panelRef = useRef<HTMLDivElement | null>(null);
  const subtitleId = subtitle ? `${titleId}-subtitle` : undefined;

  useModalFocusTrap({
    isOpen: open,
    isBusy,
    onClose,
    containerRef: panelRef,
  });

  if (!open) return null;

  return createPortal(
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      aria-describedby={subtitleId}
      onClick={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          onClose();
        }
      }}
      className="morrow-fade-in fixed inset-0 z-50 flex justify-end bg-[var(--bg-overlay)]"
    >
      <div
        ref={panelRef}
        tabIndex={-1}
        className={`morrow-drawer-enter flex h-full w-full ${maxWidthClass} flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-elevated)] shadow-[var(--shadow-lg)] outline-none`}
      >
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="min-w-0">
            <h2 id={titleId} className="truncate text-base font-semibold text-[var(--text-primary)]">
              {title}
            </h2>
            {subtitle && (
              <p id={subtitleId} className="mt-0.5 text-xs text-[var(--text-secondary)]">
                {subtitle}
              </p>
            )}
          </div>
          <div className="flex items-center gap-1.5">
            {headerActions}
            <IconButton aria-label="Close drawer" size="sm" disabled={isBusy} onClick={onClose}>
              <X className="h-4 w-4" />
            </IconButton>
          </div>
        </div>
        <div className="flex-1 overflow-y-auto p-5">{children}</div>
      </div>
    </div>,
    document.body,
  );
}

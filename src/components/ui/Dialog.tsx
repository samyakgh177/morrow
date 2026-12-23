import { useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { useModalFocusTrap } from "../../features/timer/useModalFocusTrap";
import { IconButton } from "./Button";

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  isBusy?: boolean;
  titleId: string;
  title: string;
  description?: string;
  maxWidthClass?: string;
  children: ReactNode;
}

export function Dialog({
  open,
  onClose,
  isBusy = false,
  titleId,
  title,
  description,
  maxWidthClass = "max-w-lg",
  children,
}: DialogProps) {
  const panelRef = useRef<HTMLDivElement | null>(null);
  const descriptionId = description ? `${titleId}-description` : undefined;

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
      aria-describedby={descriptionId}
      onClick={(e) => {
        if (e.target === e.currentTarget && !isBusy) {
          onClose();
        }
      }}
      className="morrow-fade-in fixed inset-0 z-50 flex items-center justify-center bg-[var(--bg-overlay)] p-4"
    >
      <div
        ref={panelRef}
        tabIndex={-1}
        className={`morrow-dialog-enter max-h-[90vh] w-full ${maxWidthClass} overflow-y-auto rounded-[var(--radius-xl)] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-5 shadow-[var(--shadow-lg)] outline-none`}
      >
        <div className="mb-4 flex items-start justify-between gap-3">
          <div>
            <h2 id={titleId} className="text-base font-semibold text-[var(--text-primary)]">
              {title}
            </h2>
            {description && (
              <p id={descriptionId} className="mt-0.5 text-xs text-[var(--text-secondary)]">
                {description}
              </p>
            )}
          </div>
          <IconButton aria-label="Close dialog" size="sm" disabled={isBusy} onClick={onClose}>
            <X className="h-4 w-4" />
          </IconButton>
        </div>
        {children}
      </div>
    </div>,
    document.body,
  );
}

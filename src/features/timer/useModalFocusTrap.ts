import { useEffect, type RefObject } from "react";

const openPanels: HTMLElement[] = [];

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  const selector = [
    "button:not([disabled])",
    "a[href]",
    "input:not([disabled])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    '[tabindex]:not([tabindex="-1"])',
  ].join(",");

  return Array.from(container.querySelectorAll<HTMLElement>(selector)).filter(
    (el) =>
      el.getAttribute("aria-hidden") !== "true" &&
      !el.closest("[hidden]") &&
      !el.hasAttribute("disabled"),
  );
}

/**
 * Manages initial focus, Escape closing, Tab/Shift+Tab trapping, and focus restoration
 * for modal dialogs and drawers.
 */
export function useModalFocusTrap({
  isOpen,
  isBusy,
  onClose,
  containerRef,
  initialFocusRef,
}: {
  isOpen: boolean;
  isBusy: boolean;
  onClose: () => void;
  containerRef: RefObject<HTMLElement | null>;
  initialFocusRef?: RefObject<HTMLElement | null>;
}) {
  useEffect(() => {
    const panel = containerRef.current;
    if (!isOpen || !panel) return;
    const previous = document.activeElement;
    openPanels.push(panel);

    const initialFocus = window.setTimeout(() => {
      if (openPanels[openPanels.length - 1] === panel) {
        (initialFocusRef?.current ?? getFocusableElements(panel)[0] ?? panel).focus();
      }
    }, 0);

    return () => {
      window.clearTimeout(initialFocus);
      const topmost = openPanels[openPanels.length - 1] === panel;
      openPanels.splice(openPanels.indexOf(panel), 1);
      if (topmost && previous instanceof HTMLElement && previous.isConnected) {
        previous.focus();
      }
    };
  }, [isOpen, containerRef, initialFocusRef]);

  useEffect(() => {
    if (!isOpen) return undefined;

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || openPanels[openPanels.length - 1] !== containerRef.current) return;

      if (e.key === "Escape") {
        if (isBusy) return;
        e.preventDefault();
        onClose();
        return;
      }

      if (e.key === "Tab") {
        const container = containerRef.current;
        if (!container) return;

        const focusables = getFocusableElements(container);
        if (focusables.length === 0) {
          e.preventDefault();
          container.focus();
          return;
        }

        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active = document.activeElement;

        if (!(active instanceof Node) || !container.contains(active)) {
          e.preventDefault();
          (e.shiftKey ? last : first).focus();
          return;
        }

        if (e.shiftKey) {
          if (active === first || active === container) {
            e.preventDefault();
            last.focus();
          }
        } else if (active === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, isBusy, onClose, containerRef]);
}

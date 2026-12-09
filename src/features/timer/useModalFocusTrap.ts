import { useEffect, useRef, type RefObject } from "react";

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
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  useEffect(() => {
    if (isOpen && !wasOpenRef.current) {
      wasOpenRef.current = true;
      previousFocusRef.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;

      window.setTimeout(() => {
        if (initialFocusRef?.current) {
          initialFocusRef.current.focus();
          return;
        }
        const container = containerRef.current;
        if (!container) return;
        const focusables = getFocusableElements(container);
        (focusables[0] ?? container).focus();
      }, 0);
    } else if (!isOpen && wasOpenRef.current) {
      wasOpenRef.current = false;
      const previous = previousFocusRef.current;
      previousFocusRef.current = null;
      if (previous && previous.isConnected) {
        window.setTimeout(() => {
          previous.focus();
        }, 0);
      }
    }
  }, [isOpen, containerRef, initialFocusRef]);

  useEffect(() => {
    if (!isOpen) return undefined;

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;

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

import {
  forwardRef,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";

const CONTROL_BASE =
  "w-full rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] transition-[border-color,box-shadow,background-color] duration-[var(--duration-fast)] ease-[var(--ease-standard)] focus:border-[var(--border-focus)] focus:shadow-[var(--ring-focus)] focus:outline-none aria-[invalid=true]:border-[var(--danger-border)] aria-[invalid=true]:focus:shadow-none disabled:cursor-not-allowed disabled:opacity-50";

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  invalid?: boolean;
}

export const Input = forwardRef<HTMLInputElement, InputProps>(
  ({ invalid = false, className = "", ...props }, ref) => (
    <input
      ref={ref}
      aria-invalid={invalid || undefined}
      className={`${CONTROL_BASE} h-8.5 px-3 text-sm ${
        invalid ? "border-[var(--danger-border)]" : ""
      } ${className}`}
      {...props}
    />
  ),
);
Input.displayName = "Input";

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  invalid?: boolean;
}

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ invalid = false, className = "", ...props }, ref) => (
    <textarea
      ref={ref}
      aria-invalid={invalid || undefined}
      className={`${CONTROL_BASE} px-3 py-2 text-sm leading-relaxed ${
        invalid ? "border-[var(--danger-border)]" : ""
      } ${className}`}
      {...props}
    />
  ),
);
Textarea.displayName = "Textarea";

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  invalid?: boolean;
}

export const Select = forwardRef<HTMLSelectElement, SelectProps>(
  ({ invalid = false, className = "", ...props }, ref) => (
    <select
      ref={ref}
      aria-invalid={invalid || undefined}
      className={`${CONTROL_BASE} h-8.5 px-2.5 text-sm ${
        invalid ? "border-[var(--danger-border)]" : ""
      } ${className}`}
      {...props}
    />
  ),
);
Select.displayName = "Select";

export function Field({
  label,
  hint,
  error,
  children,
  className = "",
}: {
  label: string;
  hint?: string;
  error?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`flex flex-col gap-1.5 text-sm ${className}`}>
      <label className="flex flex-col gap-1.5">
        <span className="text-xs font-medium text-[var(--text-secondary)]">{label}</span>
        {children}
      </label>
      {hint && !error && <span className="text-xs text-[var(--text-muted)]">{hint}</span>}
      {error && (
        <span role="alert" className="text-xs text-[var(--danger-text)]">
          {error}
        </span>
      )}
    </div>
  );
}

import type {
  InputHTMLAttributes,
  ReactNode,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from "react";

interface FieldProps {
  id: string;
  label: string;
  hint?: string;
  error?: string;
  required?: boolean;
  children: ReactNode;
}

export function Field({
  id,
  label,
  hint,
  error,
  required = false,
  children,
}: FieldProps) {
  return (
    <div className="space-y-1.5">
      <label
        htmlFor={id}
        className="flex items-baseline justify-between gap-2 font-mono text-xs font-semibold tracking-[0.05em] uppercase"
        style={{ color: "var(--ink-secondary)" }}
      >
        <span>
          {label}
          {required ? " *" : ""}
        </span>
        {hint && !error && (
          <span
            className="font-normal tracking-normal normal-case"
            style={{ color: "var(--ink-muted)" }}
          >
            {hint}
          </span>
        )}
      </label>

      {children}

      {error && (
        <p
          id={`${id}-error`}
          role="alert"
          className="font-mono text-xs font-medium"
          style={{ color: "var(--status-danger)" }}
        >
          [ERR] {error}
        </p>
      )}
    </div>
  );
}

interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  hasError?: boolean;
}

export function Input({
  hasError = false,
  className = "",
  style,
  ...rest
}: InputProps) {
  return (
    <input
      aria-invalid={hasError || undefined}
      className={`wb-input w-full ${className}`.trim()}
      style={{
        borderColor: hasError ? "var(--status-danger)" : undefined,
        ...style,
      }}
      {...rest}
    />
  );
}

interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  hasError?: boolean;
}

export function Select({
  hasError = false,
  className = "",
  style,
  ...rest
}: SelectProps) {
  return (
    <select
      aria-invalid={hasError || undefined}
      className={`wb-input w-full ${className}`.trim()}
      style={{
        borderColor: hasError ? "var(--status-danger)" : undefined,
        ...style,
      }}
      {...rest}
    />
  );
}

interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  hasError?: boolean;
}

export function Textarea({
  hasError = false,
  className = "",
  style,
  ...rest
}: TextareaProps) {
  return (
    <textarea
      aria-invalid={hasError || undefined}
      className={`wb-input w-full ${className}`.trim()}
      style={{
        borderColor: hasError ? "var(--status-danger)" : undefined,
        ...style,
      }}
      {...rest}
    />
  );
}

interface CheckboxProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  label: string;
  description?: string;
}

export function Checkbox({
  id,
  label,
  description,
  className = "",
  checked,
  ...rest
}: CheckboxProps) {
  return (
    <label
      htmlFor={id}
      className={`inline-flex min-h-[44px] cursor-pointer items-center gap-3 select-none ${className}`}
    >
      <span
        className="relative inline-flex h-5 w-5 shrink-0 items-center justify-center border"
        style={{
          borderColor: checked
            ? "var(--accent-primary)"
            : "var(--border-default)",
          backgroundColor: checked
            ? "var(--accent-primary)"
            : "var(--surface-elevated)",
          borderRadius: "var(--radius-control)",
        }}
      >
        <input
          id={id}
          type="checkbox"
          checked={checked}
          className="peer absolute inset-0 m-0 h-full w-full cursor-pointer opacity-0"
          {...rest}
        />
        {checked && (
          <svg
            aria-hidden="true"
            width="12"
            height="12"
            viewBox="0 0 12 12"
            fill="none"
            style={{ color: "var(--accent-on-primary)" }}
          >
            <path
              d="M2 6.2L4.8 9L10 3"
              stroke="currentColor"
              strokeWidth="1.75"
              strokeLinecap="square"
              strokeLinejoin="miter"
            />
          </svg>
        )}
      </span>
      <span className="flex flex-col">
        <span
          className="text-sm font-medium"
          style={{ color: "var(--ink-primary)" }}
        >
          {label}
        </span>
        {description && (
          <span
            className="font-mono text-xs"
            style={{ color: "var(--ink-secondary)" }}
          >
            {description}
          </span>
        )}
      </span>
    </label>
  );
}

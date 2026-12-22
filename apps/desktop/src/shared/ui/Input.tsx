import type React from "react";
import { forwardRef, useId } from "react";
import { cn } from "./cn";

export type InputSize = "sm" | "md" | "lg";

const inputSizeClasses: Record<InputSize, string> = {
  sm: "h-[var(--control-h-sm)] px-[var(--space-2)] text-xs rounded-[var(--radius-sm)]",
  md: "h-[var(--control-h-md)] px-[var(--space-3)] text-sm rounded-[var(--radius-sm)]",
  lg: "h-[var(--control-h-lg)] px-[var(--space-4)] text-sm rounded-[var(--radius-md)]",
};

const baseFieldClasses =
  "w-full bg-[var(--input)] text-[var(--foreground)] placeholder:text-[var(--muted-foreground)] border border-[var(--border-strong)] transition-[border-color,box-shadow,background-color] duration-[var(--duration-fast)] ease-[var(--ease-standard)] focus:outline-none focus:border-[var(--ring)] focus:ring-2 focus:ring-[var(--accent-glow)] disabled:opacity-45 disabled:cursor-not-allowed";

export interface InputProps extends Omit<
  React.InputHTMLAttributes<HTMLInputElement>,
  "size"
> {
  size?: InputSize;
  label?: string;
  hint?: string;
  error?: string;
  containerClassName?: string;
}

/**
 * Standardized text input supporting default, focused, filled, error, and disabled states.
 */
export const Input = forwardRef<HTMLInputElement, InputProps>(function Input(
  {
    size = "md",
    label,
    hint,
    error,
    id,
    value,
    defaultValue,
    disabled,
    className,
    containerClassName,
    ...rest
  },
  ref,
) {
  const autoId = useId();
  const fieldId = id ?? autoId;
  const errorId = `${fieldId}-error`;
  const hintId = `${fieldId}-hint`;
  const isFilled =
    (typeof value === "string" && value.length > 0) ||
    (typeof value === "number" && !Number.isNaN(value)) ||
    (typeof defaultValue === "string" && defaultValue.length > 0);

  return (
    <div className={cn("grid gap-[var(--space-1)]", containerClassName)}>
      {label && (
        <label
          htmlFor={fieldId}
          className="type-label text-[var(--foreground)]"
        >
          {label}
        </label>
      )}
      <input
        ref={ref}
        id={fieldId}
        value={value}
        defaultValue={defaultValue}
        disabled={disabled}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : hint ? hintId : undefined}
        data-size={size}
        data-filled={isFilled ? "true" : "false"}
        data-error={error ? "true" : "false"}
        className={cn(
          baseFieldClasses,
          inputSizeClasses[size],
          error &&
            "border-[var(--destructive)] focus:border-[var(--destructive)] focus:ring-[var(--destructive)]/25",
          className,
        )}
        {...rest}
      />
      {error ? (
        <p
          id={errorId}
          role="alert"
          className="type-caption m-0 text-[var(--danger,#f29b9b)]"
        >
          {error}
        </p>
      ) : hint ? (
        <p
          id={hintId}
          className="type-caption m-0 text-[var(--muted-foreground)]"
        >
          {hint}
        </p>
      ) : null}
    </div>
  );
});

export interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  hint?: string;
  error?: string;
  containerClassName?: string;
}

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(
  function Textarea(
    {
      label,
      hint,
      error,
      id,
      value,
      defaultValue,
      className,
      containerClassName,
      ...rest
    },
    ref,
  ) {
    const autoId = useId();
    const fieldId = id ?? autoId;
    const errorId = `${fieldId}-error`;
    const isFilled =
      (typeof value === "string" && value.length > 0) ||
      (typeof defaultValue === "string" && defaultValue.length > 0);

    return (
      <div className={cn("grid gap-[var(--space-1)]", containerClassName)}>
        {label && (
          <label
            htmlFor={fieldId}
            className="type-label text-[var(--foreground)]"
          >
            {label}
          </label>
        )}
        <textarea
          ref={ref}
          id={fieldId}
          value={value}
          defaultValue={defaultValue}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          data-filled={isFilled ? "true" : "false"}
          data-error={error ? "true" : "false"}
          className={cn(
            baseFieldClasses,
            "min-h-[88px] rounded-[var(--radius-sm)] p-[var(--space-3)] text-sm",
            error &&
              "border-[var(--destructive)] focus:border-[var(--destructive)] focus:ring-[var(--destructive)]/25",
            className,
          )}
          {...rest}
        />
        {error ? (
          <p
            id={errorId}
            role="alert"
            className="type-caption m-0 text-[var(--danger,#f29b9b)]"
          >
            {error}
          </p>
        ) : hint ? (
          <p className="type-caption m-0 text-[var(--muted-foreground)]">
            {hint}
          </p>
        ) : null}
      </div>
    );
  },
);

export interface SelectProps extends Omit<
  React.SelectHTMLAttributes<HTMLSelectElement>,
  "size"
> {
  size?: InputSize;
  label?: string;
  error?: string;
  containerClassName?: string;
}

export const Select = forwardRef<HTMLSelectElement, SelectProps>(
  function Select(
    {
      size = "md",
      label,
      error,
      id,
      className,
      containerClassName,
      children,
      ...rest
    },
    ref,
  ) {
    const autoId = useId();
    const fieldId = id ?? autoId;

    return (
      <div className={cn("grid gap-[var(--space-1)]", containerClassName)}>
        {label && (
          <label
            htmlFor={fieldId}
            className="type-label text-[var(--foreground)]"
          >
            {label}
          </label>
        )}
        <select
          ref={ref}
          id={fieldId}
          aria-invalid={error ? true : undefined}
          data-size={size}
          className={cn(
            baseFieldClasses,
            inputSizeClasses[size],
            "cursor-pointer",
            error && "border-[var(--destructive)]",
            className,
          )}
          {...rest}
        >
          {children}
        </select>
      </div>
    );
  },
);

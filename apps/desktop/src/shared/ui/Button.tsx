import type React from "react";
import { forwardRef } from "react";
import { motion, type HTMLMotionProps } from "framer-motion";
import { Loader2 } from "lucide-react";
import { darwinSprings } from "./animation-config";
import { cn } from "./cn";

export type ButtonVariant =
  "primary" | "secondary" | "outline" | "ghost" | "destructive" | "icon";

export type ButtonSize = "sm" | "md" | "lg";

export interface ButtonProps extends Omit<
  HTMLMotionProps<"button">,
  "children" | "className"
> {
  children?: React.ReactNode;
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  leftIcon?: React.ReactNode;
  rightIcon?: React.ReactNode;
  className?: string;
}

const variantClasses: Record<ButtonVariant, string> = {
  primary:
    "bg-[var(--primary)] text-[var(--primary-foreground)] border-transparent hover:bg-[var(--primary-hover)] shadow-[var(--elevation-1)] font-semibold",
  secondary:
    "bg-[var(--secondary)] text-[var(--secondary-foreground)] border-[var(--border)] hover:border-[var(--border-strong)] hover:brightness-110 font-medium",
  outline:
    "bg-transparent text-[var(--foreground)] border-[var(--border-strong)] hover:bg-[var(--secondary)] font-medium",
  ghost:
    "bg-transparent text-[var(--muted-foreground)] border-transparent hover:bg-[var(--secondary)] hover:text-[var(--foreground)] font-medium",
  destructive:
    "bg-[var(--destructive)] text-[var(--destructive-foreground)] border-transparent hover:brightness-115 font-semibold",
  icon: "bg-transparent text-[var(--muted-foreground)] border-transparent hover:bg-[var(--secondary)] hover:text-[var(--foreground)]",
};

const sizeClasses: Record<ButtonSize, string> = {
  sm: "h-[var(--control-h-sm)] px-[var(--space-3)] text-xs gap-[var(--space-1)] rounded-[var(--radius-sm)]",
  md: "h-[var(--control-h-md)] px-[var(--space-4)] text-sm gap-[var(--space-2)] rounded-[var(--radius-md)]",
  lg: "h-[var(--control-h-lg)] px-[var(--space-5)] text-sm gap-[var(--space-2)] rounded-[var(--radius-md)]",
};

const iconSizeClasses: Record<ButtonSize, string> = {
  sm: "h-[var(--control-h-sm)] w-[var(--control-h-sm)] p-0 rounded-[var(--radius-sm)]",
  md: "h-[var(--control-h-md)] w-[var(--control-h-md)] p-0 rounded-[var(--radius-md)]",
  lg: "h-[var(--control-h-lg)] w-[var(--control-h-lg)] p-0 rounded-[var(--radius-lg)]",
};

/**
 * Standardized Ressless Button with token-bound heights, variants, loading, and focus states.
 */
export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  function Button(
    {
      children,
      variant = "secondary",
      size = "md",
      loading = false,
      disabled = false,
      leftIcon,
      rightIcon,
      className,
      type = "button",
      ...rest
    },
    ref,
  ) {
    const isDisabled = disabled || loading;

    return (
      <motion.button
        ref={ref}
        type={type}
        disabled={isDisabled}
        aria-busy={loading || undefined}
        data-variant={variant}
        data-size={size}
        whileTap={isDisabled ? undefined : { scale: 0.98 }}
        transition={darwinSprings.snappy}
        className={cn(
          "inline-flex shrink-0 items-center justify-center border cursor-pointer select-none whitespace-nowrap",
          "transition-[background-color,border-color,color,box-shadow,opacity] duration-[var(--duration-fast)] ease-[var(--ease-standard)]",
          "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ring)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--background)]",
          "disabled:opacity-45 disabled:cursor-not-allowed disabled:pointer-events-none",
          variant === "icon" ? iconSizeClasses[size] : sizeClasses[size],
          variantClasses[variant],
          className,
        )}
        {...rest}
      >
        {loading ? (
          <Loader2
            className="h-[var(--icon-sm)] w-[var(--icon-sm)] animate-spin shrink-0"
            aria-hidden="true"
          />
        ) : (
          leftIcon && <span className="inline-flex shrink-0">{leftIcon}</span>
        )}
        {children}
        {!loading && rightIcon && (
          <span className="inline-flex shrink-0">{rightIcon}</span>
        )}
      </motion.button>
    );
  },
);

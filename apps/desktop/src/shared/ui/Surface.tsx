import type React from "react";
import { useRef } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { cn } from "./cn";

export type SurfaceVariant =
  "standard" | "elevated" | "glass" | "interactive" | "popover" | "modal";

export type SurfacePadding = "none" | "sm" | "md" | "lg";

const variantClasses: Record<SurfaceVariant, string> = {
  standard: "surface-standard rounded-[var(--radius-lg)]",
  elevated: "surface-elevated rounded-[var(--radius-lg)]",
  glass: "surface-glass rounded-[var(--radius-lg)]",
  interactive: "surface-interactive rounded-[var(--radius-lg)]",
  popover: "surface-popover rounded-[var(--radius-md)]",
  modal: "surface-modal rounded-[var(--radius-xl)]",
};

const paddingClasses: Record<SurfacePadding, string> = {
  none: "p-0",
  sm: "p-[var(--space-3)]",
  md: "p-[var(--space-5)]",
  lg: "p-[var(--space-6)]",
};

export interface SurfaceProps {
  children: React.ReactNode;
  variant?: SurfaceVariant;
  padding?: SurfacePadding;
  as?: "section" | "div" | "article" | "aside";
  ariaLabel?: string;
  role?: React.AriaRole;
  className?: string;
  contentClassName?: string;
}

/**
 * Standardized Ressless Surface container.
 * Core variants (`standard`, `elevated`, `interactive`) stay solid charcoal for legibility;
 * `glass`, `popover`, and `modal` apply selective frosted translucency.
 */
export function Surface({
  children,
  variant = "standard",
  padding = "md",
  as = "section",
  ariaLabel,
  role,
  className,
  contentClassName,
}: SurfaceProps) {
  const ref = useRef<HTMLElement>(null);
  const supportsSpotlight = variant === "glass" || variant === "interactive";

  const handlePointerMove = (e: React.PointerEvent<HTMLElement>) => {
    if (!supportsSpotlight) return;
    const el = ref.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    el.style.setProperty("--mx", `${e.clientX - rect.left}px`);
    el.style.setProperty("--my", `${e.clientY - rect.top}px`);
  };

  const Component = as;

  return (
    <Component
      // @ts-expect-error polymorphic element ref is safe for section/div/article/aside
      ref={ref}
      role={role}
      aria-label={ariaLabel}
      data-surface={variant}
      onPointerMove={supportsSpotlight ? handlePointerMove : undefined}
      className={cn(
        variantClasses[variant],
        paddingClasses[padding],
        "gsap-reveal",
        className,
      )}
    >
      {supportsSpotlight && (
        <div className="spatial-spotlight" aria-hidden="true" />
      )}
      <div
        className={cn(
          "relative z-10 grid gap-[var(--space-3)]",
          contentClassName,
        )}
      >
        {children}
      </div>
    </Component>
  );
}

interface PopoverProps {
  children: React.ReactNode;
  ariaLabel?: string;
  className?: string;
}

export function Popover({ children, ariaLabel, className }: PopoverProps) {
  return (
    <Surface
      as="div"
      variant="popover"
      padding="md"
      role="dialog"
      ariaLabel={ariaLabel}
      className={cn("z-[var(--z-popover)] w-[var(--popover-width)]", className)}
    >
      {children}
    </Surface>
  );
}

interface ModalProps {
  open: boolean;
  onClose?: () => void;
  ariaLabel: string;
  children: React.ReactNode;
  size?: "sm" | "md" | "lg" | "xl";
  className?: string;
  /** Dialogs render in document.body, outside the page's theme scope. */
  scopeClassName?: string;
  testId?: string;
}

const modalWidthClasses = {
  sm: "max-w-[var(--dialog-width-sm)]",
  md: "max-w-[var(--dialog-width-md)]",
  lg: "max-w-[var(--dialog-width-lg)]",
  xl: "max-w-[1034px]",
};

/** Radix handles the focus trap, Escape, focus return and background inertness. */
export function Modal({
  open,
  onClose,
  ariaLabel,
  children,
  size = "md",
  className,
  scopeClassName,
  testId,
}: ModalProps) {
  // Radix only returns focus to its own Trigger; ours are plain buttons.
  const openerRef = useRef<HTMLElement | null>(null);

  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose?.()}>
      <Dialog.Portal>
        <Dialog.Overlay
          className={cn(
            "v2-modal-scrim fixed inset-0 z-[var(--z-modal)] flex items-center justify-center overflow-y-auto bg-[var(--scrim-bg)] p-[var(--space-4)] backdrop-blur-[var(--blur-sm)]",
            scopeClassName,
          )}
        >
          <Dialog.Content
            aria-describedby={undefined}
            onOpenAutoFocus={() => {
              openerRef.current = document.activeElement as HTMLElement | null;
            }}
            onCloseAutoFocus={(e) => {
              e.preventDefault();
              openerRef.current?.focus();
            }}
            data-testid={testId}
            className={cn(
              "v2-modal-panel m-auto w-full text-[var(--foreground)] outline-none",
              modalWidthClasses[size],
            )}
          >
            <Dialog.Title className="sr-only">{ariaLabel}</Dialog.Title>
            <Surface
              as="div"
              variant="modal"
              padding="lg"
              className={className}
            >
              {children}
            </Surface>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

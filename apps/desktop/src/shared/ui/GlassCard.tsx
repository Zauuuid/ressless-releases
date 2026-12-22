import type React from "react";
import { Surface, type SurfaceVariant } from "./Surface";

interface GlassCardProps {
  children: React.ReactNode;
  className?: string;
  variant?: "default" | "elevated" | "subtle";
  ariaLabel?: string;
}

const surfaceMap: Record<
  NonNullable<GlassCardProps["variant"]>,
  SurfaceVariant
> = {
  default: "standard",
  elevated: "elevated",
  subtle: "standard",
};

/**
 * Backward-compatible bridge to `Surface` (keeps core content surfaces solid).
 */
export function GlassCard({
  children,
  className,
  variant = "default",
  ariaLabel,
}: GlassCardProps) {
  return (
    <Surface
      variant={surfaceMap[variant]}
      padding="md"
      ariaLabel={ariaLabel}
      className={className}
    >
      {children}
    </Surface>
  );
}

export { GlassCard as SurfacePanel };

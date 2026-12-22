import type React from "react";
import type { HTMLMotionProps } from "framer-motion";
import { Button, type ButtonSize, type ButtonVariant } from "./Button";

type GlassButtonVariant = "primary" | "secondary" | "danger" | "ghost";

interface GlassButtonProps extends Omit<
  HTMLMotionProps<"button">,
  "children" | "className"
> {
  children: React.ReactNode;
  variant?: GlassButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  className?: string;
}

const variantMap: Record<GlassButtonVariant, ButtonVariant> = {
  primary: "primary",
  secondary: "secondary",
  danger: "destructive",
  ghost: "ghost",
};

/**
 * Backward-compatible alias for `Button`.
 */
export function GlassButton({
  variant = "secondary",
  size = "md",
  ...rest
}: GlassButtonProps) {
  return <Button variant={variantMap[variant]} size={size} {...rest} />;
}

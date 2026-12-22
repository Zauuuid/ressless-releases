/**
 * Restrained desktop motion presets for Ressless.
 * Respects reduced-motion preferences across the workstation.
 */
export const darwinSprings = {
  snappy: { type: "spring" as const, stiffness: 480, damping: 36, mass: 0.75 },
  smooth: { type: "spring" as const, stiffness: 320, damping: 30, mass: 0.85 },
};

export const darwinDurations = {
  fast: 0.14,
  normal: 0.2,
};

/**
 * Ressless visual identity configuration.
 * Copy/adapt this into the real app config during the UI foundation phase.
 * Never put credentials, access tokens, cookies, or other secrets here.
 */
export const brandConfig = {
  appName: "Ressless",
  tagline: "A clearer view of connected information",
  logo: {
    light: "/branding/ressless-logo-light.svg",
    dark: "/branding/ressless-logo-dark.svg",
    appIcon: "/branding/ressless-app-icon.png",
  },
  typography: {
    arabic: "Cairo",
    latin: "Inter",
    scale: "comfortable",
  },
  colors: {
    // Calm dark workstation: neutral foundation, restrained accent.
    background: "#111513",
    surface: "#191F1C",
    surfaceRaised: "#202824",
    border: "#303A35",
    text: "#EDF2EE",
    textMuted: "#A7B2AB",
    accent: "#9BB8AA",
    accentStrong: "#BCD0C5",
    success: "#75B596",
    warning: "#D9B36C",
    danger: "#D98484",
    info: "#83AFC7",
  },
  shape: {
    radiusSmall: 8,
    radiusMedium: 12,
    radiusLarge: 18,
  },
  motion: {
    enabled: true,
    respectReducedMotion: true,
    durationFastMs: 120,
    durationNormalMs: 200,
  },
} as const;

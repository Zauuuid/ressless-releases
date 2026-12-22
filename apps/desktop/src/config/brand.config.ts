/**
 * Ressless visual identity, binding TweakCN dark/light palette, and central Design System tokens.
 * Reference: https://tweakcn.com/themes/cmqcc0ezq000604l829v82n75
 * Never put credentials, access tokens, cookies, or other secrets here.
 */

export type ThemeId = "ressless-dark" | "ressless-light";

export type ColorMode = "dark" | "light";

export interface ThemePreset {
  id: ThemeId;
  mode: ColorMode;
  nameAr: string;
  nameEn: string;
  bgRgb: string;
  chromeRgb: string;
  popoverRgb: string;
  glassRgb: string;
  background: string;
  foreground: string;
  primary: string;
  primaryHover: string;
  primaryForeground: string;
  secondary: string;
  secondaryForeground: string;
  accent: string;
  accentForeground: string;
  card: string;
  cardElevated: string;
  cardForeground: string;
  popover: string;
  popoverForeground: string;
  muted: string;
  mutedForeground: string;
  border: string;
  borderStrong: string;
  input: string;
  ring: string;
  destructive: string;
  destructiveForeground: string;
  charts: readonly [string, string, string, string, string];
  sidebar: {
    background: string;
    foreground: string;
    primary: string;
    primaryForeground: string;
    accent: string;
    accentForeground: string;
    border: string;
    ring: string;
  };
  swatch: string;
}

export const themePresets: Record<ThemeId, ThemePreset> = {
  "ressless-dark": {
    id: "ressless-dark",
    mode: "dark",
    nameAr: "فحمي داكن (Ressless Dark)",
    nameEn: "Ressless Dark",
    bgRgb: "22, 22, 22",
    chromeRgb: "17, 17, 17",
    popoverRgb: "22, 22, 22",
    glassRgb: "30, 30, 30",
    background: "#161616",
    foreground: "#d1d5db",
    primary: "#4f6c56",
    primaryHover: "#5b7c63",
    primaryForeground: "#ffffff",
    secondary: "#262626",
    secondaryForeground: "#d1d5db",
    accent: "#3a453d",
    accentForeground: "#ffffff",
    card: "#1e1e1e",
    cardElevated: "#232323",
    cardForeground: "#d1d5db",
    popover: "#161616",
    popoverForeground: "#d1d5db",
    muted: "#262626",
    mutedForeground: "#8c8c8c",
    border: "#2a2a2a",
    borderStrong: "#3a3a3a",
    input: "#2a2a2a",
    ring: "#4f6c56",
    destructive: "#7f1d1d",
    destructiveForeground: "#ffffff",
    charts: ["#4f6c56", "#3e5242", "#2a372c", "#6b8771", "#8ba190"],
    sidebar: {
      background: "#111111",
      foreground: "#d1d5db",
      primary: "#4f6c56",
      primaryForeground: "#ffffff",
      accent: "#1e1e1e",
      accentForeground: "#ffffff",
      border: "#1e1e1e",
      ring: "#4f6c56",
    },
    swatch: "#4f6c56",
  },
  "ressless-light": {
    id: "ressless-light",
    mode: "light",
    nameAr: "أبيض هادئ (Quiet White)",
    nameEn: "Quiet White",
    bgRgb: "245, 246, 245",
    chromeRgb: "236, 239, 237",
    popoverRgb: "255, 255, 255",
    glassRgb: "255, 255, 255",
    background: "#f5f6f5",
    foreground: "#1c1f1d",
    primary: "#4f6c56",
    primaryHover: "#435d49",
    primaryForeground: "#ffffff",
    secondary: "#e7ebe8",
    secondaryForeground: "#1c1f1d",
    accent: "#dce4de",
    accentForeground: "#1c1f1d",
    card: "#ffffff",
    cardElevated: "#ffffff",
    cardForeground: "#1c1f1d",
    popover: "#ffffff",
    popoverForeground: "#1c1f1d",
    muted: "#e7ebe8",
    mutedForeground: "#5e6861",
    border: "#d9deda",
    borderStrong: "#c2cac4",
    input: "#d9deda",
    ring: "#4f6c56",
    destructive: "#991b1b",
    destructiveForeground: "#ffffff",
    charts: ["#4f6c56", "#3e5242", "#2a372c", "#6b8771", "#8ba190"],
    sidebar: {
      background: "#ecefed",
      foreground: "#1c1f1d",
      primary: "#4f6c56",
      primaryForeground: "#ffffff",
      accent: "#dfe5e1",
      accentForeground: "#1c1f1d",
      border: "#d9deda",
      ring: "#4f6c56",
    },
    swatch: "#f5f6f5",
  },
};

export const brandConfig = {
  appName: "RessLess",
  defaultTheme: "ressless-dark" as ThemeId,
  defaultWindowOpacity: 0.78,
  minWindowOpacity: 0.55,
  maxWindowOpacity: 1.0,
  colors: {
    success: "#4f6c56",
    warning: "#c8a24b",
    danger: "#7f1d1d",
  },
  spacing: {
    1: "4px",
    2: "8px",
    3: "12px",
    4: "16px",
    5: "20px",
    6: "24px",
    8: "32px",
    10: "40px",
    12: "48px",
  },
  sizing: {
    controlSm: "32px",
    controlMd: "36px",
    controlLg: "44px",
    railWidth: "72px",
    navItemSize: "44px",
    titlebarHeight: "48px",
    dialogSm: "400px",
    dialogMd: "480px",
    dialogLg: "600px",
    popoverWidth: "264px",
  },
  typography: {
    displayFamily: '"Space Grotesk", "Vazirmatn", system-ui, sans-serif',
    sansFamily: '"Vazirmatn", "Space Grotesk", system-ui, sans-serif',
    monoFamily: '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace',
    defaultScale: 1,
    minScale: 0.85,
    maxScale: 1.3,
    allowedScales: [0.9, 1, 1.15, 1.25] as const,
  },
  icons: {
    sm: 16,
    md: 20,
    lg: 24,
    strokeWidth: 1.75,
  },
  radii: {
    xs: "4px",
    sm: "6px",
    md: "10px",
    lg: "14px",
    xl: "18px",
    full: "9999px",
  },
  motion: {
    fastMs: 120,
    durationMs: 180,
    slowMs: 280,
    respectReducedMotion: true,
  },
} as const;

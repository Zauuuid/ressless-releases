/** Non-secret application defaults. */
export const appConfig = {
  appId: "com.ressless.desktop",
  defaultLocale: "ar" as const,
  supportedLocales: ["ar", "en"] as const,
  defaultTheme: "dark" as const,
  dateFormat: "locale" as const,
  maxDefaultDiscoveryDepth: 1,
  maxDefaultAccountsPerRun: 250,
  showSyntheticDemoDataOnlyInDemoMode: true,
  enableTelemetry: false,
} as const;

export type SupportedLocale = (typeof appConfig.supportedLocales)[number];

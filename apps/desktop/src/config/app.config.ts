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
  releasesRepo: "Zauuuid/ressless-releases",
  // External pages must also be allowed in src-tauri/capabilities/default.json
  docsUrl: "https://github.com/Zauuuid/ressless-releases#readme",
  supportUrl: "https://discord.com/users/429005656457084956",
} as const;

export type SupportedLocale = (typeof appConfig.supportedLocales)[number];

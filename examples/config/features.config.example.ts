/**
 * Local feature switches. These are not a substitute for authorization checks.
 * A disabled or unavailable connector must remain inaccessible even if a flag is true.
 */
export const featuresConfig = {
  investigations: true,
  localRelationshipEngine: true,
  snapshotsAndHistory: true,
  localBackupRestore: true,
  syntheticDemoMode: true,
  instagramConnector: false,
  tiktokConnector: false,
  crossPlatformIdentitySuggestions: false,
} as const;

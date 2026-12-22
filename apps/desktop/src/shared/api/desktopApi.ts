import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface AppHealth {
  appName: string;
  version: string;
  dbSchemaVersion: number;
  status: string;
}

export interface InvestigationDto {
  id: string;
  title: string;
  description: string | null;
  status: string;
  retentionDays: number | null;
  createdAt: string;
  updatedAt: string;
}

export interface SubjectDto {
  id: string;
  investigationId: string;
  displayLabel: string;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface AccountDto {
  id: string;
  platform: string;
  platformAccountId: string | null;
  canonicalKey: string;
  primaryHandle: string | null;
  displayName: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface StorageUsageReportDto {
  canonicalDbBytes: number;
  walBytes: number;
  cacheBytes: number;
  backupsBytes: number;
  exportsBytes: number;
  totalBytes: number;
  investigationsCount: number;
  subjectsCount: number;
  accountsCount: number;
  relationshipsCount: number;
  snapshotsCount: number;
  evidenceItemsCount: number;
  auditEventsCount: number;
  journalMode: string;
  sqliteVersion: string;
  integrityOk: boolean;
  backupCount: number;
  exportCount: number;
}

export type InvestigationSideDto = "target" | "investigator";
export type ExpansionStatusDto =
  | "discovered"
  | "queued"
  | "analyzing"
  | "expanded"
  | "partially_expanded"
  | "failed"
  | "restricted";
export type PathKindDto = "directed" | "undirected_proximity";
export type PathVerificationStatusDto =
  "verified_current" | "stale_evidence" | "partial_evidence";
export type FreshnessStateDto =
  "current" | "stale" | "incomplete" | "unavailable";

export interface InvestigationIdentityDto {
  id: string;
  investigationId: string;
  role: InvestigationSideDto;
  accountId: string;
  createdAt: string;
}

export interface AccountSideStateDto {
  id: string;
  investigationId: string;
  accountId: string;
  side: InvestigationSideDto;
  minDepth: number;
  expansionStatus: ExpansionStatusDto;
  analyticalScore: number;
  analyticalReasons: string[];
  lastErrorCode: string | null;
  discoveredAt: string;
  expandedAt: string | null;
  updatedAt: string;
}

export interface DiscoveryProvenanceDto {
  id: string;
  investigationId: string;
  provenanceKey: string;
  accountId: string;
  side: InvestigationSideDto;
  parentAccountId: string | null;
  relationshipId: string | null;
  layerDepth: number;
  source: string;
  observedAt: string;
  createdAt: string;
}

export interface PathEdgeEvidenceDto {
  relationshipId: string;
  sourceAccountId: string;
  targetAccountId: string;
  relationshipType: string;
  traversalDir: string;
  freshness: FreshnessStateDto;
  observedAt: string;
  source: string;
}

export interface ConnectionPathDto {
  id: string;
  investigationId: string;
  pathKind: PathKindDto;
  pathHash: string;
  hopCount: number;
  nodes: string[];
  edges: PathEdgeEvidenceDto[];
  verificationStatus: PathVerificationStatusDto;
  discoveredAt: string;
}

export interface IndependentPathGroupDto {
  id: string;
  investigationId: string;
  pathKind: PathKindDto;
  groupRank: number;
  pathCount: number;
  pathIds: string[];
  computedAt: string;
}

export interface AccountAnnotationDto {
  id: string;
  investigationId: string;
  accountId: string;
  note: string | null;
  tags: string[];
  userPriority: number;
  isExcluded: boolean;
  updatedAt: string;
}

export interface InvestigationBudgetDto {
  investigationId: string;
  maxTargetDepth: number;
  maxInvestigatorDepth: number;
  maxAccounts: number;
  maxExpansions: number;
  maxRequests: number;
  desiredPathCount: number;
  stopOnFirstPath: boolean;
  mode: "manual" | "assisted";
  updatedAt: string;
}

export interface LayersDashboardDto {
  investigationId: string;
  identities: InvestigationIdentityDto[];
  budget: InvestigationBudgetDto;
  targetSideStates: AccountSideStateDto[];
  investigatorSideStates: AccountSideStateDto[];
  directedPaths: ConnectionPathDto[];
  proximityPaths: ConnectionPathDto[];
  independentGroups: IndependentPathGroupDto[];
  totalDiscoveredAccounts: number;
  totalRelationships: number;
  maxTargetDepthReached: number;
  maxInvestigatorDepthReached: number;
  pendingCount: number;
  expandedCount: number;
  handles?: Record<string, string>;
}

export interface ScoredCandidateDto {
  accountId: string;
  side: InvestigationSideDto;
  analyticalScore: number;
  reasons: string[];
  userPriority: number;
}

export interface RelationshipWithFreshnessDto {
  relationship: {
    id: string;
    sourceAccountId: string;
    targetAccountId: string;
    relationshipType: string;
    direction: string;
    canonicalKey: string;
    firstSeenAt: string;
    lastSeenAt: string | null;
    lastCheckedAt: string | null;
    createdAt: string;
  };
  freshness: FreshnessStateDto;
}

export interface AccountIntelligenceDossierDto {
  account: AccountDto;
  targetSideState: AccountSideStateDto | null;
  investigatorSideState: AccountSideStateDto | null;
  provenanceRecords: DiscoveryProvenanceDto[];
  relationships: RelationshipWithFreshnessDto[];
  appearancesInInvestigations: string[];
  annotation: AccountAnnotationDto | null;
  connectingPaths: ConnectionPathDto[];
}

export interface OfficialExportFileInputDto {
  fileName: string;
  content: string;
}

export interface ProviderApiKeyStatusDto {
  hikerapiConfigured: boolean;
  lamatokConfigured: boolean;
  apifyConfigured: boolean;
}

export interface ApifyQuotaSnapshotDto {
  monthlyUsageUsd: number;
  maxMonthlyUsageUsd: number;
  remainingUsd: number;
  monthlyComputeUnits: number;
  maxMonthlyComputeUnits: number | null;
  cycleStartAt: string | null;
  cycleEndAt: string | null;
}

export interface ProviderRequestLogDto {
  id: string;
  provider: string;
  platform: string;
  endpoint: string;
  targetHandle: string | null;
  cacheHit: boolean;
  httpStatus: number | null;
  itemsReturned: number;
  estimatedCostUsd: number;
  createdAt: string;
}

export interface ProviderUsageSummaryDto {
  totalLiveRequests: number;
  totalCacheHits: number;
  requestsSavedByCache: number;
  totalItemsFetched: number;
  estimatedLocalSpendUsd: number;
  cacheEntriesCount: number;
  recentLogs: ProviderRequestLogDto[];
}

export interface PlatformAccountSearchResultDto {
  platform: string;
  platformAccountId: string | null;
  username: string;
  displayName: string | null;
  avatarUrl: string | null;
  isPrivate: boolean;
  isVerified: boolean;
  followersCount: number | null;
  followingCount: number | null;
}

export interface StoryPreviewItemDto {
  id: string;
  mediaType: string;
  thumbnailUrl: string | null;
  mediaUrl: string | null;
  takenAt: string | null;
}

export interface AccountProfileSnapshotDto {
  platform: string;
  platformAccountId: string | null;
  username: string;
  displayName: string | null;
  biography: string | null;
  avatarUrl: string | null;
  isPrivate: boolean;
  isVerified: boolean;
  followersCount: number | null;
  followingCount: number | null;
  mediaCount: number | null;
  likesCount?: number | null;
  repostsCount?: number | null;
  dataSource?: string | null;
  isPartial?: boolean;
  hasActiveStories: boolean;
  stories: StoryPreviewItemDto[];
  observedAt: string;
}

export interface BucketAccountItemDto {
  accountId: string;
  platform: string;
  handle: string;
  displayName: string | null;
  relationshipType: string;
  lastSeenAt: string | null;
}

export interface RelationshipBucketsDto {
  rootAccountId: string;
  following: BucketAccountItemDto[];
  followers: BucketAccountItemDto[];
  mutual: BucketAccountItemDto[];
}

export interface LiveExpansionReportDto {
  platform: string;
  expansionsPerformed: number;
  requestsUsed: number;
  directedPathsFound: number;
  proximityPathsFound: number;
  stopReason: string;
}

export interface GeneratedReportArtifactDto {
  format: "json" | "html" | "pdf";
  fileName: string;
  path: string;
  sizeBytes: number;
  sha256: string;
  generatedAt: string;
}

export interface OfficialExportIngestSummaryDto {
  platform: string;
  recordsIngested: number;
  warnings: string[];
  newDirectedPaths: number;
  newProximityPaths: number;
}

export interface BackupRecordDto {
  id: string;
  fileName: string;
  path: string;
  sizeBytes: number;
  sha256: string;
  createdAt: string;
  integrityVerified: boolean;
}

export interface CleanupResultDto {
  filesRemoved: number;
  bytesFreed: number;
  canonicalUntouched: boolean;
}

export interface CompactionResultDto {
  beforeBytes: number;
  afterBytes: number;
  reclaimedBytes: number;
  backupFileName: string;
  integrityVerified: boolean;
}

export interface AuditEventDto {
  id: string;
  actor: string;
  action: string;
  targetType: string;
  targetId: string;
  detailsJson: string;
  createdAt: string;
}

export interface TimelineEntryDto {
  id: string;
  timestamp: string;
  entryType: "snapshot" | "evidence";
  title: string;
  source: string;
  stateKind:
    "changed" | "removed_after_complete_check" | "unavailable" | "unknown";
  contentHash?: string;
  custodyNotes?: string;
}

export interface CompressedExportResultDto {
  fileName: string;
  path: string;
  uncompressedBytes: number;
  compressedBytes: number;
  sha256: string;
}

export interface DiscoveryJobStatusDto {
  runId: string | null;
  investigationId: string;
  status: "idle" | "running" | "paused" | "completed" | "cancelled" | "failed";
  progressPct: number;
  currentDepth: number;
  accountsDiscovered: number;
  relationshipsDiscovered: number;
  requestsUsed: number;
  queuedJobs: number;
  stopReason: string | null;
  sourceId: string;
  errorMessage: string | null;
}

export interface DiscoveredAccountDto {
  account: AccountDto;
  discoveredDepth: number;
  relationshipType: string;
  source: string;
  observationState: string;
  scanCompleteness: string;
  observedAt: string;
  isSynthetic: boolean;
}

export interface MonitorDiffDto {
  hasChanges: boolean;
  biographyChanged: boolean;
  displayNameChanged: boolean;
  avatarChanged: boolean;
  followersDelta: number;
  followingDelta: number;
  postsDelta: number;
  privacyChanged: boolean;
  verifiedChanged: boolean;
  summary: string;
}

export interface AccountMonitorDto {
  id: string;
  investigationId: string;
  accountId: string;
  platform: string;
  handle: string;
  intervalMinutes: number;
  enabled: boolean;
  lastCheckedAt: string | null;
  lastStatus: string;
  lastDiff: MonitorDiffDto | null;
  createdAt: string;
  updatedAt: string;
}

export interface MonitorCheckResultDto {
  monitor: AccountMonitorDto;
  snapshot: AccountProfileSnapshotDto | null;
  diff: MonitorDiffDto;
  checkedAt: string;
  status: string;
  message: string;
}

export interface GithubReleaseDto {
  tagName: string;
  name: string;
  body: string;
  publishedAt: string;
  prerelease: boolean;
  isNewer: boolean;
  isCurrent: boolean;
  installerName: string | null;
  installerUrl: string | null;
  installerSizeBytes: number | null;
  expectedSha256?: string | null;
}

/** Stable releases newer than the installed one, newest first. */
export const pickNewerReleases = (releases: GithubReleaseDto[]) =>
  releases.filter((r) => r.isNewer && !r.isCurrent && !r.prerelease);

export interface UpdateProgressDto {
  stage: "downloading" | "verifying" | "installing" | "relaunching" | string;
  tagName: string | null;
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number;
}

export interface StartDiscoveryInputDto {
  investigationId: string;
  rootAccountId: string;
  mode: "instant" | "refresh" | "full_recheck";
  maxDepth: number;
  sourceKind: "manual_import" | "synthetic_demo";
  importFileName?: string;
  importContent?: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const demoInvestigations: InvestigationDto[] = [
  {
    id: "demo-inv-1",
    title: "Synthetic Demo Investigation",
    description: "Sample workspace using synthetic fixture records only.",
    status: "active",
    retentionDays: 30,
    createdAt: "2026-12-20T10:00:00Z",
    updatedAt: "2026-12-20T10:00:00Z",
  },
];

const demoSubjectsByInv: Record<string, SubjectDto[]> = {
  "demo-inv-1": [
    {
      id: "demo-subj-1",
      investigationId: "demo-inv-1",
      displayLabel: "Sample Subject A",
      notes: "Synthetic placeholder for UI verification",
      createdAt: "2026-12-20T10:05:00Z",
      updatedAt: "2026-12-20T10:05:00Z",
    },
  ],
};

const demoAccountsByInv: Record<string, AccountDto[]> = {
  "demo-inv-1": [
    {
      id: "demo-acc-1",
      platform: "instagram",
      platformAccountId: "1001",
      canonicalKey: "instagram:id:1001",
      primaryHandle: "sample_alpha",
      displayName: "Sample Alpha",
      createdAt: "2026-12-20T10:05:00Z",
      updatedAt: "2026-12-20T10:05:00Z",
    },
  ],
};

const demoDiscoveredByInv: Record<string, DiscoveredAccountDto[]> = {};
const demoJobsByInv: Record<string, DiscoveryJobStatusDto> = {};
const demoAuditByInv: Record<string, AuditEventDto[]> = {};
const demoTimelineByInv: Record<string, TimelineEntryDto[]> = {};

function pushDemoAudit(
  investigationId: string,
  action: string,
  details: Record<string, unknown>,
) {
  const now = new Date().toISOString();
  const entry: AuditEventDto = {
    id: `demo-aud-${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
    actor: "local_user",
    action,
    targetType: "investigation",
    targetId: investigationId,
    detailsJson: JSON.stringify(details),
    createdAt: now,
  };
  demoAuditByInv[investigationId] = [
    entry,
    ...(demoAuditByInv[investigationId] ?? []),
  ];
}

export const desktopApi = {
  async appHealth(): Promise<AppHealth | null> {
    if (!isTauriRuntime()) return null;
    try {
      return await invoke<AppHealth>("app_health");
    } catch {
      return null;
    }
  },

  async listInvestigations(): Promise<InvestigationDto[]> {
    if (!isTauriRuntime()) return [...demoInvestigations];
    return invoke<InvestigationDto[]>("list_investigations");
  },

  async createInvestigation(
    title: string,
    description?: string,
  ): Promise<InvestigationDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      const created: InvestigationDto = {
        id: `demo-inv-${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
        title: title.trim(),
        description: description?.trim() || null,
        status: "active",
        retentionDays: 30,
        createdAt: now,
        updatedAt: now,
      };
      demoInvestigations.unshift(created);
      return created;
    }
    return invoke<InvestigationDto>("create_investigation", {
      title,
      description: description || null,
      retentionDays: 30,
    });
  },

  async deleteInvestigation(
    investigationId: string,
    reason: string,
  ): Promise<boolean> {
    if (!isTauriRuntime()) {
      const idx = demoInvestigations.findIndex((i) => i.id === investigationId);
      if (idx >= 0) {
        demoInvestigations.splice(idx, 1);
        delete demoSubjectsByInv[investigationId];
        delete demoAccountsByInv[investigationId];
        delete demoDiscoveredByInv[investigationId];
        delete demoJobsByInv[investigationId];
        delete demoAuditByInv[investigationId];
        delete demoTimelineByInv[investigationId];
        return true;
      }
      return false;
    }
    return invoke<boolean>("delete_investigation", {
      investigationId,
      reason,
    });
  },

  async listSubjects(investigationId: string): Promise<SubjectDto[]> {
    if (!isTauriRuntime()) {
      return [...(demoSubjectsByInv[investigationId] ?? [])];
    }
    return invoke<SubjectDto[]>("list_subjects", { investigationId });
  },

  async createSubject(
    investigationId: string,
    displayLabel: string,
    notes?: string,
  ): Promise<SubjectDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      const created: SubjectDto = {
        id: `demo-subj-${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
        investigationId,
        displayLabel: displayLabel.trim(),
        notes: notes?.trim() || null,
        createdAt: now,
        updatedAt: now,
      };
      demoSubjectsByInv[investigationId] = [
        ...(demoSubjectsByInv[investigationId] ?? []),
        created,
      ];
      return created;
    }
    return invoke<SubjectDto>("create_subject", {
      investigationId,
      displayLabel,
      notes: notes || null,
    });
  },

  async addAccount(input: {
    investigationId: string;
    subjectId?: string;
    platform: string;
    platformAccountId?: string;
    primaryHandle?: string;
    displayName?: string;
  }): Promise<AccountDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      const handle =
        input.primaryHandle?.trim().replace(/^@/, "").toLowerCase() || null;
      const pid = input.platformAccountId?.trim() || null;
      const plat = input.platform.trim().toLowerCase();
      const canonicalKey = pid
        ? `${plat}:id:${pid}`
        : `${plat}:handle:${handle ?? "unknown"}`;
      const created: AccountDto = {
        id: `demo-acc-${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
        platform: plat,
        platformAccountId: pid,
        canonicalKey,
        primaryHandle: handle,
        displayName: input.displayName?.trim() || null,
        createdAt: now,
        updatedAt: now,
      };
      const existing = demoAccountsByInv[input.investigationId] ?? [];
      if (!existing.some((a) => a.canonicalKey === created.canonicalKey)) {
        demoAccountsByInv[input.investigationId] = [...existing, created];
      }
      return created;
    }
    return invoke<AccountDto>("add_account", {
      investigationId: input.investigationId,
      subjectId: input.subjectId || null,
      platform: input.platform,
      platformAccountId: input.platformAccountId || null,
      primaryHandle: input.primaryHandle || null,
      displayName: input.displayName || null,
    });
  },

  async listInvestigationAccounts(
    investigationId: string,
  ): Promise<AccountDto[]> {
    if (!isTauriRuntime()) {
      return [...(demoAccountsByInv[investigationId] ?? [])];
    }
    return invoke<AccountDto[]>("list_investigation_accounts", {
      investigationId,
    });
  },

  async listDiscoveredAccounts(
    investigationId: string,
  ): Promise<DiscoveredAccountDto[]> {
    if (!isTauriRuntime()) {
      return [...(demoDiscoveredByInv[investigationId] ?? [])];
    }
    return invoke<DiscoveredAccountDto[]>("list_discovered_accounts", {
      investigationId,
    });
  },

  async getAppSetting(key: string): Promise<string | null> {
    if (!isTauriRuntime()) {
      return typeof window !== "undefined"
        ? window.localStorage.getItem(`ressless:${key}`)
        : null;
    }
    const res = await invoke<{ valueJson: string } | null>("get_app_setting", {
      key,
    });
    return res ? res.valueJson : null;
  },

  async setAppSetting(key: string, valueJson: string): Promise<void> {
    if (!isTauriRuntime()) {
      if (typeof window !== "undefined") {
        window.localStorage.setItem(`ressless:${key}`, valueJson);
      }
      return;
    }
    await invoke<void>("set_app_setting", { key, valueJson });
  },

  async getInvestigationTimeline(
    investigationId: string,
  ): Promise<TimelineEntryDto[]> {
    if (!isTauriRuntime()) {
      return [...(demoTimelineByInv[investigationId] ?? [])];
    }
    const raw = await invoke<
      Array<{
        id: string;
        timestamp: string;
        entryType: string;
        title: string;
        source: string;
        observationState?: string;
        contentHash?: string | null;
        custodyNotes?: string | null;
      }>
    >("get_investigation_timeline", { investigationId });

    return raw.map((item) => ({
      id: item.id,
      timestamp: item.timestamp,
      entryType: item.entryType === "snapshot" ? "snapshot" : "evidence",
      title: item.title,
      source: item.source,
      stateKind:
        item.observationState === "observed_absent_complete_scan"
          ? "removed_after_complete_check"
          : item.observationState === "observed_present"
            ? "changed"
            : item.observationState === "not_authorized"
              ? "unavailable"
              : "unknown",
      contentHash: item.contentHash ?? undefined,
      custodyNotes: item.custodyNotes ?? undefined,
    }));
  },

  async startDiscoveryJob(
    input: StartDiscoveryInputDto,
  ): Promise<DiscoveryJobStatusDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      const discovered: DiscoveredAccountDto[] = [];

      if (input.sourceKind === "manual_import") {
        const text = (input.importContent ?? "").trim();
        if (!text) {
          throw new Error(
            "Manual import requires a non-empty CSV or JSON payload.",
          );
        }
        if (input.importFileName?.toLowerCase().endsWith(".json")) {
          const parsed = JSON.parse(text) as Array<{
            targetPlatform?: string;
            targetAccountId?: string;
            targetHandle?: string;
            relationshipType?: string;
          }>;
          if (!Array.isArray(parsed)) {
            throw new Error("JSON import must be an array of edge records.");
          }
          parsed.forEach((row, idx) => {
            const plat = (row.targetPlatform ?? "manual").toLowerCase();
            const handle = row.targetHandle?.replace(/^@/, "") ?? null;
            discovered.push({
              account: {
                id: `demo-disc-${idx}-${Date.now()}`,
                platform: plat,
                platformAccountId: row.targetAccountId ?? null,
                canonicalKey: row.targetAccountId
                  ? `${plat}:id:${row.targetAccountId}`
                  : `${plat}:handle:${handle ?? idx}`,
                primaryHandle: handle,
                displayName: handle,
                createdAt: now,
                updatedAt: now,
              },
              discoveredDepth: 1,
              relationshipType: row.relationshipType ?? "follows",
              source: "manual_user_import",
              observationState: "observed_present",
              scanCompleteness: "complete",
              observedAt: now,
              isSynthetic: false,
            });
          });
        } else {
          const lines = text
            .split(/\r?\n/)
            .map((l) => l.trim())
            .filter(Boolean);
          const expectedHeader =
            "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction";
          if (lines.length === 0 || lines[0] !== expectedHeader) {
            throw new Error("Unexpected CSV header.");
          }
          lines.slice(1).forEach((line, idx) => {
            const cols = line.split(",").map((c) => c.trim());
            if (cols.length !== 8) {
              throw new Error("CSV row must have exactly 8 columns.");
            }
            const plat = cols[3].toLowerCase();
            const pid = cols[4] || null;
            const handle = cols[5]?.replace(/^@/, "") || null;
            discovered.push({
              account: {
                id: `demo-disc-${idx}-${Date.now()}`,
                platform: plat,
                platformAccountId: pid,
                canonicalKey: pid
                  ? `${plat}:id:${pid}`
                  : `${plat}:handle:${handle ?? idx}`,
                primaryHandle: handle,
                displayName: handle,
                createdAt: now,
                updatedAt: now,
              },
              discoveredDepth: 1,
              relationshipType: cols[6] || "follows",
              source: "manual_user_import",
              observationState: "observed_present",
              scanCompleteness: "complete",
              observedAt: now,
              isSynthetic: false,
            });
          });
        }
      } else {
        discovered.push({
          account: {
            id: `demo-synth-${Date.now()}`,
            platform: "instagram",
            platformAccountId: "synth-101",
            canonicalKey: "instagram:id:synth-101",
            primaryHandle: "synth_hop1_alpha",
            displayName: "Synthetic Hop 1 Alpha",
            createdAt: now,
            updatedAt: now,
          },
          discoveredDepth: 1,
          relationshipType: "follows",
          source: "synthetic_mock",
          observationState: "observed_present",
          scanCompleteness: "complete",
          observedAt: now,
          isSynthetic: true,
        });
      }

      demoDiscoveredByInv[input.investigationId] = discovered;
      const done: DiscoveryJobStatusDto = {
        runId: `demo-run-${Date.now()}`,
        investigationId: input.investigationId,
        status: "completed",
        progressPct: 100,
        currentDepth: input.maxDepth,
        accountsDiscovered: discovered.length,
        relationshipsDiscovered: discovered.length,
        requestsUsed: 1,
        queuedJobs: 0,
        stopReason: "completed",
        sourceId:
          input.sourceKind === "manual_import"
            ? "manual_user_import"
            : "synthetic_mock",
        errorMessage: null,
      };
      demoJobsByInv[input.investigationId] = done;
      demoTimelineByInv[input.investigationId] = [
        {
          id: `demo-tl-${Date.now()}`,
          timestamp: now,
          entryType: "snapshot",
          title: `Discovery (${done.sourceId})`,
          source: done.sourceId,
          stateKind: "changed",
          custodyNotes: `Discovered ${discovered.length} accounts`,
        },
        ...(demoTimelineByInv[input.investigationId] ?? []),
      ];
      pushDemoAudit(input.investigationId, "discovery_run_finished", {
        source: done.sourceId,
        accountsDiscovered: discovered.length,
      });
      return done;
    }
    return invoke<DiscoveryJobStatusDto>("start_discovery_job", { input });
  },

  async pauseDiscoveryJob(
    investigationId: string,
  ): Promise<DiscoveryJobStatusDto> {
    if (!isTauriRuntime()) {
      const current = demoJobsByInv[investigationId];
      if (!current) {
        throw new Error("No active discovery job found.");
      }
      const next: DiscoveryJobStatusDto = {
        ...current,
        status: "paused",
        stopReason: "paused",
      };
      demoJobsByInv[investigationId] = next;
      return next;
    }
    return invoke<DiscoveryJobStatusDto>("pause_discovery_job", {
      investigationId,
    });
  },

  async resumeDiscoveryJob(
    investigationId: string,
  ): Promise<DiscoveryJobStatusDto> {
    if (!isTauriRuntime()) {
      const current = demoJobsByInv[investigationId];
      if (!current) {
        throw new Error("No paused discovery job found.");
      }
      const next: DiscoveryJobStatusDto = {
        ...current,
        status: "completed",
        progressPct: 100,
        stopReason: "completed",
      };
      demoJobsByInv[investigationId] = next;
      return next;
    }
    return invoke<DiscoveryJobStatusDto>("resume_discovery_job", {
      investigationId,
    });
  },

  async cancelDiscoveryJob(
    investigationId: string,
  ): Promise<DiscoveryJobStatusDto> {
    if (!isTauriRuntime()) {
      const current = demoJobsByInv[investigationId];
      if (!current) {
        throw new Error("No active discovery job found.");
      }
      const next: DiscoveryJobStatusDto = {
        ...current,
        status: "cancelled",
        stopReason: "cancelled",
      };
      demoJobsByInv[investigationId] = next;
      return next;
    }
    return invoke<DiscoveryJobStatusDto>("cancel_discovery_job", {
      investigationId,
    });
  },

  async getDiscoveryJobStatus(
    investigationId: string,
  ): Promise<DiscoveryJobStatusDto> {
    if (!isTauriRuntime()) {
      return (
        demoJobsByInv[investigationId] ?? {
          runId: null,
          investigationId,
          status: "idle",
          progressPct: 0,
          currentDepth: 0,
          accountsDiscovered: 0,
          relationshipsDiscovered: 0,
          requestsUsed: 0,
          queuedJobs: 0,
          stopReason: null,
          sourceId: "manual_user_import",
          errorMessage: null,
        }
      );
    }
    return invoke<DiscoveryJobStatusDto>("get_discovery_job_status", {
      investigationId,
    });
  },

  async listInvestigationAuditEvents(
    investigationId: string,
    limit = 50,
  ): Promise<AuditEventDto[]> {
    if (!isTauriRuntime()) {
      return [...(demoAuditByInv[investigationId] ?? [])].slice(0, limit);
    }
    return invoke<AuditEventDto[]>("list_investigation_audit_events", {
      investigationId,
      limit,
    });
  },

  async createFollowupInvestigation(input: {
    sourceInvestigationId: string;
    title: string;
    accountIds: string[];
  }): Promise<InvestigationDto> {
    if (!isTauriRuntime()) {
      const trimmed = input.title.trim();
      if (!trimmed) {
        throw new Error("follow-up investigation title must not be empty");
      }
      if (input.accountIds.length === 0) {
        throw new Error(
          "select at least one account for follow-up investigation",
        );
      }
      const now = new Date().toISOString();
      const created: InvestigationDto = {
        id: `demo-inv-${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
        title: trimmed,
        description: `Follow-up investigation created from ${input.sourceInvestigationId}`,
        status: "active",
        retentionDays: 30,
        createdAt: now,
        updatedAt: now,
      };
      demoInvestigations.unshift(created);
      const sourcePool = [
        ...(demoAccountsByInv[input.sourceInvestigationId] ?? []),
        ...(demoDiscoveredByInv[input.sourceInvestigationId] ?? []).map(
          (d) => d.account,
        ),
      ];
      const selectedAccounts = sourcePool.filter((acc) =>
        input.accountIds.includes(acc.id),
      );
      demoAccountsByInv[created.id] = selectedAccounts;
      demoSubjectsByInv[created.id] = [
        {
          id: `demo-subj-${Date.now()}`,
          investigationId: created.id,
          displayLabel: "Follow-up Subject",
          notes: `Seeded from investigation ${input.sourceInvestigationId}`,
          createdAt: now,
          updatedAt: now,
        },
      ];
      pushDemoAudit(created.id, "create_followup_investigation", {
        sourceInvestigationId: input.sourceInvestigationId,
        linkedAccountIds: input.accountIds,
      });
      return created;
    }
    return invoke<InvestigationDto>("create_followup_investigation", {
      sourceInvestigationId: input.sourceInvestigationId,
      title: input.title,
      accountIds: input.accountIds,
    });
  },

  async exportInvestigationCompressed(
    investigationId: string,
  ): Promise<CompressedExportResultDto> {
    if (!isTauriRuntime()) {
      return {
        fileName: `ressless-export-${investigationId}.json.gz`,
        path: "local-demo/exports",
        uncompressedBytes: 2048,
        compressedBytes: 748,
        sha256:
          "sha256:demo000000000000000000000000000000000000000000000000000000000000",
      };
    }
    return invoke<CompressedExportResultDto>(
      "export_investigation_compressed",
      {
        investigationId,
      },
    );
  },

  async getStorageUsage(): Promise<StorageUsageReportDto> {
    if (!isTauriRuntime()) {
      return {
        canonicalDbBytes: 163840,
        walBytes: 32768,
        cacheBytes: demoCacheBytes,
        backupsBytes: demoBackups.reduce((acc, b) => acc + b.sizeBytes, 0),
        exportsBytes: 24576,
        totalBytes:
          163840 +
          32768 +
          demoCacheBytes +
          demoBackups.reduce((acc, b) => acc + b.sizeBytes, 0) +
          24576,
        investigationsCount: demoInvestigations.length,
        subjectsCount: Object.values(demoSubjectsByInv).flat().length,
        accountsCount: Object.values(demoAccountsByInv).flat().length,
        relationshipsCount: 12,
        snapshotsCount: 2,
        evidenceItemsCount: 4,
        auditEventsCount: 6,
        journalMode: "wal",
        sqliteVersion: "3.54.1",
        integrityOk: true,
        backupCount: demoBackups.length,
        exportCount: 1,
      };
    }
    return invoke<StorageUsageReportDto>("get_storage_usage");
  },

  async cleanupDisposableCache(): Promise<CleanupResultDto> {
    if (!isTauriRuntime()) {
      const freed = demoCacheBytes;
      demoCacheBytes = 0;
      return {
        filesRemoved: freed > 0 ? 3 : 0,
        bytesFreed: freed,
        canonicalUntouched: true,
      };
    }
    return invoke<CleanupResultDto>("cleanup_storage", {
      scope: "disposable_cache_only",
    });
  },

  async listBackups(): Promise<BackupRecordDto[]> {
    if (!isTauriRuntime()) return [...demoBackups];
    return invoke<BackupRecordDto[]>("list_backups");
  },

  async createBackup(): Promise<BackupRecordDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      const created: BackupRecordDto = {
        id: `demo-bkp-${Date.now()}`,
        fileName: `ressless-backup-${now.replace(/:/g, "-")}.sqlite`,
        path: "local-demo/backups",
        sizeBytes: 163840,
        sha256:
          "sha256:demo000000000000000000000000000000000000000000000000000000000000",
        createdAt: now,
        integrityVerified: true,
      };
      demoBackups.unshift(created);
      return created;
    }
    return invoke<BackupRecordDto>("create_backup");
  },

  async restoreBackup(backupFileName: string): Promise<BackupRecordDto> {
    if (!isTauriRuntime()) {
      const found = demoBackups.find((b) => b.fileName === backupFileName);
      if (!found) throw new Error("Backup not found");
      return found;
    }
    return invoke<BackupRecordDto>("restore_backup", { backupFileName });
  },

  async compactDatabase(): Promise<CompactionResultDto> {
    if (!isTauriRuntime()) {
      const backup = await this.createBackup();
      return {
        beforeBytes: 196608,
        afterBytes: 147456,
        reclaimedBytes: 49152,
        backupFileName: backup.fileName,
        integrityVerified: true,
      };
    }
    return invoke<CompactionResultDto>("compact_database");
  },

  async listAuditEvents(limit = 50): Promise<AuditEventDto[]> {
    if (!isTauriRuntime()) {
      return [
        {
          id: "demo-audit-1",
          actor: "local_user",
          action: "synthetic_demo_session",
          targetType: "app",
          targetId: "ressless",
          detailsJson: '{"note":"Synthetic preview audit event"}',
          createdAt: "2026-12-20T10:00:00Z",
        },
      ];
    }
    return invoke<AuditEventDto[]>("list_audit_events", { limit });
  },

  async purgeExpiredInvestigations(): Promise<number> {
    if (!isTauriRuntime()) return 0;
    return invoke<number>("purge_expired_investigations");
  },

  async layersInitializeInvestigation(input: {
    investigationId: string;
    targetAccountId: string;
    investigatorAccountId?: string | null;
    maxTargetDepth: number;
    maxInvestigatorDepth: number;
    desiredPathCount: number;
    stopOnFirstPath: boolean;
  }): Promise<LayersDashboardDto> {
    if (!isTauriRuntime()) {
      return buildDemoLayersDashboard(input.investigationId);
    }
    return invoke<LayersDashboardDto>("layers_initialize_investigation", {
      ...input,
      investigatorAccountId: input.investigatorAccountId ?? null,
    });
  },

  async layersGetDashboard(
    investigationId: string,
  ): Promise<LayersDashboardDto> {
    if (!isTauriRuntime()) {
      return buildDemoLayersDashboard(investigationId);
    }
    return invoke<LayersDashboardDto>("layers_get_dashboard", {
      investigationId,
    });
  },

  async layersRecommendCandidates(
    investigationId: string,
    side: InvestigationSideDto,
    limit = 10,
  ): Promise<ScoredCandidateDto[]> {
    if (!isTauriRuntime()) {
      const dash = buildDemoLayersDashboard(investigationId);
      const list =
        side === "target" ? dash.targetSideStates : dash.investigatorSideStates;
      return list.slice(0, limit).map((s) => ({
        accountId: s.accountId,
        side: s.side,
        analyticalScore: s.analyticalScore,
        reasons: s.analyticalReasons,
        userPriority: 0,
      }));
    }
    return invoke<ScoredCandidateDto[]>("layers_recommend_candidates", {
      investigationId,
      side,
      limit,
    });
  },

  async layersGetAccountDossier(
    investigationId: string,
    accountId: string,
  ): Promise<AccountIntelligenceDossierDto> {
    if (!isTauriRuntime()) {
      const dash = buildDemoLayersDashboard(investigationId);
      const tState =
        dash.targetSideStates.find((s) => s.accountId === accountId) ?? null;
      const iState =
        dash.investigatorSideStates.find((s) => s.accountId === accountId) ??
        null;
      return {
        account: {
          id: accountId,
          platform: "instagram",
          platformAccountId: null,
          canonicalKey: `instagram:handle:${accountId}`,
          primaryHandle: accountId,
          displayName: accountId,
          createdAt: "2026-12-20T10:00:00Z",
          updatedAt: "2026-12-20T10:00:00Z",
        },
        targetSideState: tState,
        investigatorSideState: iState,
        provenanceRecords: [],
        relationships: [],
        appearancesInInvestigations: [investigationId],
        annotation: demoLayersAnnotations.get(accountId) ?? null,
        connectingPaths: dash.directedPaths.filter((p) =>
          p.nodes.includes(accountId),
        ),
      };
    }
    return invoke<AccountIntelligenceDossierDto>("layers_get_account_dossier", {
      investigationId,
      accountId,
    });
  },

  async layersUpsertAnnotation(input: {
    investigationId: string;
    accountId: string;
    note: string | null;
    tags: string[];
    userPriority: number;
    isExcluded: boolean;
  }): Promise<AccountAnnotationDto> {
    if (!isTauriRuntime()) {
      const ann: AccountAnnotationDto = {
        id: `demo-ann-${input.accountId}`,
        investigationId: input.investigationId,
        accountId: input.accountId,
        note: input.note,
        tags: input.tags,
        userPriority: input.userPriority,
        isExcluded: input.isExcluded,
        updatedAt: new Date().toISOString(),
      };
      demoLayersAnnotations.set(input.accountId, ann);
      return ann;
    }
    return invoke<AccountAnnotationDto>("layers_upsert_annotation", input);
  },

  async layersImportOfficialExport(input: {
    investigationId: string;
    platform: string;
    rootAccountId: string;
    side: InvestigationSideDto;
    files: OfficialExportFileInputDto[];
  }): Promise<OfficialExportIngestSummaryDto> {
    if (!isTauriRuntime()) {
      return {
        platform: input.platform,
        recordsIngested: input.files.length,
        warnings: [],
        newDirectedPaths: 1,
        newProximityPaths: 1,
      };
    }
    return invoke<OfficialExportIngestSummaryDto>(
      "layers_import_official_export",
      input,
    );
  },

  async layersGenerateReport(
    investigationId: string,
    format: "json" | "html" | "pdf",
  ): Promise<GeneratedReportArtifactDto> {
    if (!isTauriRuntime()) {
      return {
        format,
        fileName: `layers-report-${investigationId}-demo.${format}`,
        path: `local-demo/exports/layers-report-${investigationId}-demo.${format}`,
        sizeBytes: 2048,
        sha256:
          "0000000000000000000000000000000000000000000000000000000000000000",
        generatedAt: new Date().toISOString(),
      };
    }
    return invoke<GeneratedReportArtifactDto>("layers_generate_report", {
      investigationId,
      format,
    });
  },

  async setProviderApiKey(
    provider: "hikerapi" | "lamatok" | "apify",
    apiKey: string,
  ): Promise<ProviderApiKeyStatusDto> {
    if (!isTauriRuntime()) {
      return {
        hikerapiConfigured: provider === "hikerapi",
        lamatokConfigured: provider === "lamatok",
        apifyConfigured: provider === "apify",
      };
    }
    return invoke<ProviderApiKeyStatusDto>("set_provider_api_key", {
      provider,
      apiKey,
    });
  },

  async deleteProviderApiKey(
    provider: "hikerapi" | "lamatok" | "apify",
  ): Promise<ProviderApiKeyStatusDto> {
    if (!isTauriRuntime()) {
      return {
        hikerapiConfigured: false,
        lamatokConfigured: false,
        apifyConfigured: false,
      };
    }
    return invoke<ProviderApiKeyStatusDto>("delete_provider_api_key", {
      provider,
    });
  },

  async getProviderApiKeyStatus(): Promise<ProviderApiKeyStatusDto> {
    if (!isTauriRuntime()) {
      return {
        hikerapiConfigured: false,
        lamatokConfigured: false,
        apifyConfigured: false,
      };
    }
    return invoke<ProviderApiKeyStatusDto>("get_provider_api_key_status");
  },

  async getApifyQuota(): Promise<ApifyQuotaSnapshotDto> {
    if (!isTauriRuntime()) {
      return {
        monthlyUsageUsd: 0.25,
        maxMonthlyUsageUsd: 5.0,
        remainingUsd: 4.75,
        monthlyComputeUnits: 0.5,
        maxMonthlyComputeUnits: 20,
        cycleStartAt: "2026-12-01T00:00:00Z",
        cycleEndAt: "2026-12-29T00:00:00Z",
      };
    }
    return invoke<ApifyQuotaSnapshotDto>("get_apify_quota");
  },

  async getProviderUsageSummary(): Promise<ProviderUsageSummaryDto> {
    if (!isTauriRuntime()) {
      return {
        totalLiveRequests: 0,
        totalCacheHits: 0,
        requestsSavedByCache: 0,
        totalItemsFetched: 0,
        estimatedLocalSpendUsd: 0,
        cacheEntriesCount: 0,
        recentLogs: [],
      };
    }
    return invoke<ProviderUsageSummaryDto>("get_provider_usage_summary");
  },

  async clearProviderCache(): Promise<number> {
    if (!isTauriRuntime()) return 0;
    return invoke<number>("clear_provider_cache");
  },

  async searchPlatformAccounts(
    platform: "instagram" | "tiktok",
    query: string,
    allowPaidFallback = false,
  ): Promise<PlatformAccountSearchResultDto[]> {
    if (!isTauriRuntime()) {
      const clean = query.trim().replace(/^@/, "");
      if (!clean) return [];
      return [
        {
          platform,
          platformAccountId: "demo-uid-1",
          username: clean,
          displayName: `${clean} (Demo)`,
          avatarUrl: null,
          isPrivate: false,
          isVerified: false,
          followersCount: 1200,
          followingCount: 340,
        },
      ];
    }
    return invoke<PlatformAccountSearchResultDto[]>(
      "search_platform_accounts",
      { platform, query, allowPaidFallback },
    );
  },

  async fetchAccountProfileSnapshot(
    platform: "instagram" | "tiktok",
    username: string,
    allowPaidFallback = false,
  ): Promise<AccountProfileSnapshotDto> {
    if (!isTauriRuntime()) {
      const clean = username.trim().replace(/^@/, "");
      return {
        platform,
        platformAccountId: "demo-uid-1",
        username: clean,
        displayName: `${clean} (Demo)`,
        biography: "Demo profile snapshot",
        avatarUrl: null,
        isPrivate: false,
        isVerified: false,
        followersCount: 1200,
        followingCount: 340,
        mediaCount: 42,
        likesCount: platform === "tiktok" ? 18500 : null,
        repostsCount: platform === "tiktok" ? 12 : null,
        dataSource: "demo",
        isPartial: false,
        hasActiveStories: false,
        stories: [],
        observedAt: new Date().toISOString(),
      };
    }
    return invoke<AccountProfileSnapshotDto>("fetch_account_profile_snapshot", {
      platform,
      username,
      allowPaidFallback,
    });
  },

  async listAccountMonitors(
    investigationId: string,
  ): Promise<AccountMonitorDto[]> {
    if (!isTauriRuntime()) return [];
    return invoke<AccountMonitorDto[]>("list_account_monitors", {
      investigationId,
    });
  },

  async upsertAccountMonitor(input: {
    investigationId: string;
    accountId: string;
    platform: string;
    handle: string;
    intervalMinutes: number;
    enabled: boolean;
  }): Promise<AccountMonitorDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      return {
        id: `demo-mon-${input.accountId}`,
        investigationId: input.investigationId,
        accountId: input.accountId,
        platform: input.platform,
        handle: input.handle,
        intervalMinutes: input.intervalMinutes,
        enabled: input.enabled,
        lastCheckedAt: null,
        lastStatus: "idle",
        lastDiff: null,
        createdAt: now,
        updatedAt: now,
      };
    }
    return invoke<AccountMonitorDto>("upsert_account_monitor", input);
  },

  async deleteAccountMonitor(monitorId: string): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke<void>("delete_account_monitor", { monitorId });
  },

  async runMonitorCheckNow(monitorId: string): Promise<MonitorCheckResultDto> {
    if (!isTauriRuntime()) {
      const now = new Date().toISOString();
      return {
        monitor: {
          id: monitorId,
          investigationId: "demo",
          accountId: "demo-acc",
          platform: "instagram",
          handle: "demo",
          intervalMinutes: 30,
          enabled: true,
          lastCheckedAt: now,
          lastStatus: "ok",
          lastDiff: {
            hasChanges: false,
            biographyChanged: false,
            displayNameChanged: false,
            avatarChanged: false,
            followersDelta: 0,
            followingDelta: 0,
            postsDelta: 0,
            privacyChanged: false,
            verifiedChanged: false,
            summary: "no_changes",
          },
          createdAt: now,
          updatedAt: now,
        },
        snapshot: null,
        diff: {
          hasChanges: false,
          biographyChanged: false,
          displayNameChanged: false,
          avatarChanged: false,
          followersDelta: 0,
          followingDelta: 0,
          postsDelta: 0,
          privacyChanged: false,
          verifiedChanged: false,
          summary: "no_changes",
        },
        checkedAt: now,
        status: "ok",
        message: "no_changes",
      };
    }
    return invoke<MonitorCheckResultDto>("run_monitor_check_now", {
      monitorId,
    });
  },

  async checkGithubReleases(
    repoSlug?: string,
    currentVersion?: string,
  ): Promise<GithubReleaseDto[]> {
    if (!isTauriRuntime()) return [];
    return invoke<GithubReleaseDto[]>("check_github_releases", {
      repoSlug: repoSlug ?? null,
      currentVersion: currentVersion ?? null,
    });
  },

  async downloadAndLaunchRelease(
    downloadUrl: string,
    filename: string,
    expectedSha256?: string | null,
    tagName?: string | null,
  ): Promise<string> {
    if (!isTauriRuntime()) {
      throw new Error(
        "Installer download is only available in desktop runtime.",
      );
    }
    return invoke<string>("download_and_launch_release", {
      downloadUrl,
      filename,
      expectedSha256: expectedSha256 ?? null,
      tagName: tagName ?? null,
    });
  },

  async onUpdateProgress(
    cb: (evt: UpdateProgressDto) => void,
  ): Promise<() => void> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    return listen<UpdateProgressDto>("updater:progress", (event) => {
      cb(event.payload);
    });
  },

  async layersRunLiveExpansion(input: {
    investigationId: string;
    platform: "instagram" | "tiktok";
    maxExpansions?: number;
  }): Promise<LiveExpansionReportDto> {
    if (!isTauriRuntime()) {
      return {
        platform: input.platform,
        expansionsPerformed: 2,
        requestsUsed: 4,
        directedPathsFound: 1,
        proximityPathsFound: 1,
        stopReason: "FirstPathFound",
      };
    }
    return invoke<LiveExpansionReportDto>("layers_run_live_expansion", input);
  },

  async layersCancel(): Promise<void> {
    if (isTauriRuntime()) await invoke("layers_cancel");
  },

  async layersListRelationshipBuckets(
    investigationId: string,
    rootAccountId: string,
  ): Promise<RelationshipBucketsDto> {
    if (!isTauriRuntime()) {
      return {
        rootAccountId,
        following: [],
        followers: [],
        mutual: [],
      };
    }
    return invoke<RelationshipBucketsDto>("layers_list_relationship_buckets", {
      investigationId,
      rootAccountId,
    });
  },
};

const demoLayersAnnotations = new Map<string, AccountAnnotationDto>();

function buildDemoLayersDashboard(investigationId: string): LayersDashboardDto {
  const now = "2026-12-20T12:00:00Z";
  return {
    investigationId,
    identities: [
      {
        id: "id-t",
        investigationId,
        role: "target",
        accountId: "target_demo",
        createdAt: now,
      },
      {
        id: "id-i",
        investigationId,
        role: "investigator",
        accountId: "investigator_demo",
        createdAt: now,
      },
    ],
    budget: {
      investigationId,
      maxTargetDepth: 3,
      maxInvestigatorDepth: 3,
      maxAccounts: 500,
      maxExpansions: 50,
      maxRequests: 200,
      desiredPathCount: 3,
      stopOnFirstPath: false,
      mode: "assisted",
      updatedAt: now,
    },
    targetSideStates: [
      {
        id: "st-t-0",
        investigationId,
        accountId: "target_demo",
        side: "target",
        minDepth: 0,
        expansionStatus: "expanded",
        analyticalScore: 100,
        analyticalReasons: ["investigation_root"],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: now,
        updatedAt: now,
      },
      {
        id: "st-t-1",
        investigationId,
        accountId: "bridge_demo",
        side: "target",
        minDepth: 1,
        expansionStatus: "discovered",
        analyticalScore: 64,
        analyticalReasons: [
          "present_on_opposite_side:+50",
          "local_connectivity:+8",
          "expandable:+10",
          "depth_penalty:-4",
        ],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: null,
        updatedAt: now,
      },
    ],
    investigatorSideStates: [
      {
        id: "st-i-0",
        investigationId,
        accountId: "investigator_demo",
        side: "investigator",
        minDepth: 0,
        expansionStatus: "expanded",
        analyticalScore: 100,
        analyticalReasons: ["investigation_root"],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: now,
        updatedAt: now,
      },
      {
        id: "st-i-1",
        investigationId,
        accountId: "bridge_demo",
        side: "investigator",
        minDepth: 1,
        expansionStatus: "queued",
        analyticalScore: 64,
        analyticalReasons: [
          "present_on_opposite_side:+50",
          "local_connectivity:+8",
          "expandable:+10",
          "depth_penalty:-4",
        ],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: null,
        updatedAt: now,
      },
    ],
    directedPaths: [
      {
        id: "path-d-1",
        investigationId,
        pathKind: "directed",
        pathHash: "hash-d-1",
        hopCount: 2,
        nodes: ["target_demo", "bridge_demo", "investigator_demo"],
        edges: [
          {
            relationshipId: "rel-1",
            sourceAccountId: "target_demo",
            targetAccountId: "bridge_demo",
            relationshipType: "follows",
            traversalDir: "forward",
            freshness: "current",
            observedAt: now,
            source: "official_export",
          },
          {
            relationshipId: "rel-2",
            sourceAccountId: "bridge_demo",
            targetAccountId: "investigator_demo",
            relationshipType: "follows",
            traversalDir: "forward",
            freshness: "current",
            observedAt: now,
            source: "official_export",
          },
        ],
        verificationStatus: "verified_current",
        discoveredAt: now,
      },
    ],
    proximityPaths: [],
    independentGroups: [
      {
        id: "grp-1",
        investigationId,
        pathKind: "directed",
        groupRank: 1,
        pathCount: 1,
        pathIds: ["path-d-1"],
        computedAt: now,
      },
    ],
    totalDiscoveredAccounts: 3,
    totalRelationships: 2,
    maxTargetDepthReached: 1,
    maxInvestigatorDepthReached: 1,
    pendingCount: 2,
    expandedCount: 2,
  };
}

let demoCacheBytes = 49152;
const demoBackups: BackupRecordDto[] = [
  {
    id: "demo-bkp-1",
    fileName: "ressless-backup-2026-12-20T10-00-00Z-demo.sqlite",
    path: "local-demo/backups",
    sizeBytes: 163840,
    sha256:
      "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    createdAt: "2026-12-20T10:00:00Z",
    integrityVerified: true,
  },
];

import type {
  AccountProfileSnapshotDto,
  RelationshipBucketsDto,
} from "../../shared/api/desktopApi";
import type {
  V2PersonalSnapshot,
  V2Profile,
  V2RelationshipEntry,
  V2RelationshipFilter,
  V2SocialAccount,
} from "./v2Types";

const STORAGE_KEY = "ressless.v2.profiles";

const AVATAR_TINTS = ["#1e3a5f", "#23304a", "#1f3d4d", "#2b2f52"];

export function pickProfileAvatarUrl(
  accounts: V2SocialAccount[],
): string | null {
  const primary = accounts.find((a) => a.isPrimaryAvatar && a.avatarUrl);
  if (primary?.avatarUrl) return primary.avatarUrl;
  const fallback = accounts.find((a) => Boolean(a.avatarUrl));
  return fallback?.avatarUrl ?? null;
}

export function normalizeHandle(raw: string): string {
  return raw.trim().replace(/^@+/, "");
}

export function pickAvatarInitial(
  name: string,
  accounts: V2SocialAccount[],
): string {
  const trimmed = name.trim();
  if (trimmed.length > 0) {
    return trimmed.slice(0, 1).toUpperCase();
  }
  const primary = accounts.find((a) => a.isPrimaryAvatar) ?? accounts[0];
  if (primary && primary.handle.length > 0) {
    return primary.handle.slice(0, 1).toUpperCase();
  }
  return "R";
}

export function pickAvatarTint(index: number): string {
  return AVATAR_TINTS[Math.abs(index) % AVATAR_TINTS.length];
}

export function loadV2Profiles(): V2Profile[] {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (Array.isArray(parsed)) {
      return parsed as V2Profile[];
    }
  } catch {
    // Return empty list if localStorage is unavailable or corrupted.
  }
  return [];
}

export function saveV2Profiles(profiles: V2Profile[]): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(profiles));
  } catch {
    // Ignore storage quota errors in restricted environments.
  }
}

export function countPlatforms(accounts: V2SocialAccount[]): {
  ig: number;
  tt: number;
} {
  let ig = 0;
  let tt = 0;
  for (const acc of accounts) {
    if (acc.platform === "instagram") ig += 1;
    else if (acc.platform === "tiktok") tt += 1;
  }
  return { ig, tt };
}

/**
 * Pure relationship filter supporting All, Following, Followers, and Mutual (Intersection) + handle search.
 */
export function filterRelationships(
  entries: V2RelationshipEntry[],
  filter: V2RelationshipFilter,
  query: string,
): V2RelationshipEntry[] {
  const normalizedQuery = normalizeHandle(query).toLowerCase();
  return entries.filter((entry) => {
    if (filter === "mutual" && entry.kind !== "mutual") return false;
    if (
      filter === "following" &&
      entry.kind !== "following" &&
      entry.kind !== "mutual"
    ) {
      return false;
    }
    if (
      filter === "followers" &&
      entry.kind !== "follower" &&
      entry.kind !== "mutual"
    ) {
      return false;
    }
    if (
      normalizedQuery.length > 0 &&
      !entry.handle.toLowerCase().includes(normalizedQuery)
    ) {
      return false;
    }
    return true;
  });
}

export function createEmptyPersonalSnapshot(
  account: V2SocialAccount,
  profileName: string,
  errorMessage: string | null = null,
): V2PersonalSnapshot {
  const cleanHandle = normalizeHandle(account.handle);
  const initial =
    profileName.trim().slice(0, 1).toUpperCase() ||
    cleanHandle.slice(0, 1).toUpperCase() ||
    "R";

  return {
    accountId: account.id,
    handle: cleanHandle,
    displayName: account.displayName ?? null,
    platform: account.platform,
    avatarInitial: initial,
    avatarUrl: account.avatarUrl ?? null,
    isPrivate: false,
    isVerified: false,
    postsCount: 0,
    followersCount: 0,
    followingCount: 0,
    likesCount: null,
    repostsCount: null,
    dataSource: null,
    isPartial: false,
    biography: "",
    hasActiveStories: false,
    stories: [],
    relationships: [],
    errorMessage,
  };
}

export function mapLiveDataToPersonalSnapshot(
  account: V2SocialAccount,
  profileName: string,
  liveProfile: AccountProfileSnapshotDto,
  buckets: RelationshipBucketsDto | null,
): V2PersonalSnapshot {
  const cleanHandle = normalizeHandle(liveProfile.username || account.handle);
  const initial =
    profileName.trim().slice(0, 1).toUpperCase() ||
    cleanHandle.slice(0, 1).toUpperCase() ||
    "R";

  const entries: V2RelationshipEntry[] = [];
  if (buckets) {
    const mutualHandles = new Set(
      buckets.mutual.map((m) => m.handle.toLowerCase()),
    );
    for (const m of buckets.mutual) {
      entries.push({
        id: `m-${m.accountId}`,
        handle: m.handle,
        displayName: m.displayName,
        platform: account.platform,
        kind: "mutual",
        freshness: "Current",
      });
    }
    for (const f of buckets.following) {
      if (mutualHandles.has(f.handle.toLowerCase())) continue;
      entries.push({
        id: `fg-${f.accountId}`,
        handle: f.handle,
        displayName: f.displayName,
        platform: account.platform,
        kind: "following",
        freshness: "Current",
      });
    }
    for (const fr of buckets.followers) {
      if (mutualHandles.has(fr.handle.toLowerCase())) continue;
      entries.push({
        id: `fr-${fr.accountId}`,
        handle: fr.handle,
        displayName: fr.displayName,
        platform: account.platform,
        kind: "follower",
        freshness: "Current",
      });
    }
  }

  return {
    accountId: account.id,
    handle: cleanHandle,
    displayName: liveProfile.displayName,
    platform: account.platform,
    avatarInitial: initial,
    avatarUrl: liveProfile.avatarUrl ?? account.avatarUrl ?? null,
    isPrivate: liveProfile.isPrivate,
    isVerified: liveProfile.isVerified,
    postsCount: liveProfile.mediaCount ?? 0,
    followersCount: liveProfile.followersCount ?? 0,
    followingCount: liveProfile.followingCount ?? 0,
    likesCount: liveProfile.likesCount ?? null,
    repostsCount: liveProfile.repostsCount ?? null,
    dataSource: liveProfile.dataSource ?? null,
    isPartial: Boolean(liveProfile.isPartial),
    biography: liveProfile.biography ?? "",
    hasActiveStories: liveProfile.hasActiveStories,
    stories: liveProfile.stories,
    relationships: entries,
    errorMessage: null,
  };
}

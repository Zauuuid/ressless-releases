import type { StoryPreviewItemDto } from "../../shared/api/desktopApi";

export type V2Platform = "instagram" | "tiktok";

export type V2Step =
  | "splash"
  | "profiles"
  | "add-accounts"
  | "select-mode"
  | "personal-preview"
  | "personal-dashboard";

export type V2RelationshipKind = "mutual" | "following" | "follower";
export type V2RelationshipFilter = "all" | "following" | "followers" | "mutual";

export interface V2SocialAccount {
  id: string;
  platform: V2Platform;
  handle: string;
  isPrimaryAvatar: boolean;
  dbAccountId?: string;
  platformAccountId?: string | null;
  displayName?: string | null;
  avatarUrl?: string | null;
}

export interface V2Profile {
  id: string;
  name: string;
  avatarInitial: string;
  avatarTint: string;
  avatarUrl?: string | null;
  investigationId: string | null;
  accounts: V2SocialAccount[];
  casesCount: number;
  updatedAt: string;
}

export interface V2RelationshipEntry {
  id: string;
  handle: string;
  displayName: string | null;
  platform: V2Platform;
  kind: V2RelationshipKind;
  freshness: "Current" | "Stale";
}

export interface V2PersonalSnapshot {
  accountId: string;
  handle: string;
  displayName: string | null;
  platform: V2Platform;
  avatarInitial: string;
  avatarUrl: string | null;
  isPrivate: boolean;
  isVerified: boolean;
  postsCount: number;
  followersCount: number;
  followingCount: number;
  likesCount: number | null;
  repostsCount: number | null;
  dataSource: string | null;
  isPartial: boolean;
  biography: string;
  hasActiveStories: boolean;
  stories: StoryPreviewItemDto[];
  relationships: V2RelationshipEntry[];
  errorMessage?: string | null;
}

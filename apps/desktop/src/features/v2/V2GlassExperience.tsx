import { useCallback, useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import type { SupportedLocale } from "../../config/app.config";
import type { LocaleMessages } from "../../i18n/types";
import { desktopApi } from "../../shared/api/desktopApi";
import { darwinSprings } from "../../shared/ui/animation-config";
import { HybridSplash } from "./HybridSplash";
import {
  InvestigationModeView,
  type V2InvestigationMode,
} from "./InvestigationModeView";
import { PersonalDashboardView } from "./PersonalDashboardView";
import { PersonalPreviewView } from "./PersonalPreviewView";
import { ProfileAccountsSetupView } from "./ProfileAccountsSetupView";
import { ProfileSelectorView } from "./ProfileSelectorView";
import { V2LayersFlowView } from "./V2LayersFlowView";
import { V2Rail } from "./V2Rail";
import {
  createEmptyPersonalSnapshot,
  loadV2Profiles,
  mapLiveDataToPersonalSnapshot,
  pickAvatarInitial,
  pickAvatarTint,
  pickProfileAvatarUrl,
  saveV2Profiles,
} from "./v2Data";
import type {
  V2PersonalSnapshot,
  V2Profile,
  V2SocialAccount,
  V2Step,
} from "./v2Types";

type InternalV2Step = V2Step | "layers";

export interface SyncedV2InvestigationResult {
  investigationId: string;
  accountIdsByKey: Record<string, string>;
}

interface V2GlassExperienceProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  reducedMotion: boolean;
  backdropMotion?: boolean;
  splashMinDurationMs?: number;
  isReady?: boolean;
  initError?: string | null;
  onRetryInit?: () => void;
  onSyncProfileInvestigation: (
    profileName: string,
    accounts: V2SocialAccount[],
  ) => Promise<SyncedV2InvestigationResult | null>;
  onDeleteProfileInvestigation?: (investigationId: string) => Promise<void>;
  onOpenApiSettings?: () => void;
  onOpenSettings?: () => void;
  onOpenUpdates?: () => void;
  onToggleLocale?: () => void;
  onStepLabelChange?: (label: string) => void;
}

export function V2GlassExperience({
  copy,
  locale,
  reducedMotion,
  backdropMotion = false,
  splashMinDurationMs,
  isReady = true,
  initError = null,
  onRetryInit,
  onSyncProfileInvestigation,
  onDeleteProfileInvestigation,
  onOpenApiSettings,
  onOpenSettings,
  onOpenUpdates,
  onToggleLocale,
  onStepLabelChange,
}: V2GlassExperienceProps) {
  const effectiveSplashMs = splashMinDurationMs ?? (reducedMotion ? 80 : 3000);
  const [step, setStep] = useState<InternalV2Step>("splash");
  const [profiles, setProfiles] = useState<V2Profile[]>(() => loadV2Profiles());
  const [activeProfileId, setActiveProfileId] = useState<string | null>(null);
  const [editingProfileId, setEditingProfileId] = useState<string | null>(null);
  const [selectedAccountId, setSelectedAccountId] = useState<string>("");
  const [selectedMode, setSelectedMode] =
    useState<V2InvestigationMode>("personal");
  const [liveSnapshot, setLiveSnapshot] = useState<V2PersonalSnapshot | null>(
    null,
  );
  const [loadingSnapshot, setLoadingSnapshot] = useState<boolean>(false);
  const [fetchingRelations, setFetchingRelations] = useState<boolean>(false);
  const [layersAutoLoadSaved, setLayersAutoLoadSaved] =
    useState<boolean>(false);

  const activeProfile = useMemo(
    () => profiles.find((p) => p.id === activeProfileId) ?? profiles[0] ?? null,
    [profiles, activeProfileId],
  );

  const editingProfile = useMemo(
    () => profiles.find((p) => p.id === editingProfileId) ?? null,
    [profiles, editingProfileId],
  );

  const activeAccount = useMemo(() => {
    if (!activeProfile) return null;
    return (
      activeProfile.accounts.find((a) => a.id === selectedAccountId) ??
      activeProfile.accounts.find((a) => a.isPrimaryAvatar) ??
      activeProfile.accounts[0] ??
      null
    );
  }, [activeProfile, selectedAccountId]);

  const personalSnapshot = useMemo(() => {
    if (liveSnapshot && activeAccount?.id === liveSnapshot.accountId) {
      return liveSnapshot;
    }
    if (!activeProfile || !activeAccount) return null;
    return createEmptyPersonalSnapshot(activeAccount, activeProfile.name);
  }, [liveSnapshot, activeProfile, activeAccount]);

  useEffect(() => {
    if (!onStepLabelChange) return;
    const labelMap: Record<InternalV2Step, string> = {
      splash: "",
      profiles: copy.v2Flow.profilesTitle,
      "add-accounts": copy.v2Flow.setupTitle,
      "select-mode": activeProfile?.name ?? "",
      "personal-preview": copy.v2Flow.previewTitle,
      "personal-dashboard": copy.v2Flow.dashboardTitle,
      layers: copy.layers.heading,
    };
    onStepLabelChange(labelMap[step]);
  }, [step, activeProfile?.name, copy, onStepLabelChange]);

  const loadLivePersonalData = useCallback(
    async (
      profile: V2Profile,
      account: V2SocialAccount,
      allowPaidFallback = false,
    ) => {
      setLoadingSnapshot(true);
      setLiveSnapshot(createEmptyPersonalSnapshot(account, profile.name));
      try {
        const snap = await desktopApi.fetchAccountProfileSnapshot(
          account.platform,
          account.handle,
          allowPaidFallback,
        );

        // Sync fetched avatarUrl back onto the account & profile if missing
        if (snap.avatarUrl && !account.avatarUrl) {
          setProfiles((prev) => {
            const updated = prev.map((p) => {
              if (p.id !== profile.id) return p;
              const nextAccounts = p.accounts.map((a) =>
                a.id === account.id ? { ...a, avatarUrl: snap.avatarUrl } : a,
              );
              return {
                ...p,
                accounts: nextAccounts,
                avatarUrl: pickProfileAvatarUrl(nextAccounts),
              };
            });
            saveV2Profiles(updated);
            return updated;
          });
        }

        // Read ONLY already-stored SQLite buckets ($0 — never auto-burn API credits on open!)
        let buckets = null;
        if (profile.investigationId && account.dbAccountId) {
          buckets = await desktopApi.layersListRelationshipBuckets(
            profile.investigationId,
            account.dbAccountId,
          );
        }

        setLiveSnapshot(
          mapLiveDataToPersonalSnapshot(account, profile.name, snap, buckets),
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setLiveSnapshot(
          createEmptyPersonalSnapshot(account, profile.name, msg),
        );
      } finally {
        setLoadingSnapshot(false);
      }
    },
    [],
  );

  const handleFetchLayer1Relationships = useCallback(
    async (profile: V2Profile, account: V2SocialAccount) => {
      if (!profile.investigationId || !account.dbAccountId) return;
      setFetchingRelations(true);
      try {
        await desktopApi.layersInitializeInvestigation({
          investigationId: profile.investigationId,
          targetAccountId: account.dbAccountId,
          investigatorAccountId: null,
          maxTargetDepth: 1,
          maxInvestigatorDepth: 1,
          desiredPathCount: 3,
          stopOnFirstPath: false,
        });
        await desktopApi.layersRunLiveExpansion({
          investigationId: profile.investigationId,
          platform: account.platform,
          maxExpansions: 1,
        });
        const buckets = await desktopApi.layersListRelationshipBuckets(
          profile.investigationId,
          account.dbAccountId,
        );
        const snap = await desktopApi.fetchAccountProfileSnapshot(
          account.platform,
          account.handle,
        );
        setLiveSnapshot(
          mapLiveDataToPersonalSnapshot(account, profile.name, snap, buckets),
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setLiveSnapshot((prev) =>
          prev
            ? { ...prev, errorMessage: msg }
            : createEmptyPersonalSnapshot(account, profile.name, msg),
        );
      } finally {
        setFetchingRelations(false);
      }
    },
    [],
  );

  const handleSplashComplete = useCallback(() => {
    setStep((prev) => (prev === "splash" ? "profiles" : prev));
  }, []);

  const handleStartAddUser = () => {
    setEditingProfileId(null);
    setStep("add-accounts");
  };

  const handleSelectProfile = (profileId: string) => {
    const found = profiles.find((p) => p.id === profileId);
    setActiveProfileId(profileId);
    if (found && found.accounts.length > 0) {
      const primary =
        found.accounts.find((a) => a.isPrimaryAvatar) ?? found.accounts[0];
      setSelectedAccountId(primary.id);
    }
    setStep("select-mode");
  };

  const handleOpenSavedDashboard = async (
    profileId: string,
    overrideAccountId?: string,
  ) => {
    const found = profiles.find((p) => p.id === profileId);
    if (!found || found.accounts.length === 0) {
      handleSelectProfile(profileId);
      return;
    }
    const account =
      found.accounts.find((a) => a.id === overrideAccountId) ??
      found.accounts.find((a) => a.isPrimaryAvatar) ??
      found.accounts[0];
    setActiveProfileId(profileId);
    setSelectedAccountId(account.id);
    setLiveSnapshot(createEmptyPersonalSnapshot(account, found.name));
    setStep("personal-dashboard");

    // Load ONLY already-saved SQLite relationship buckets ($0 — never triggers paid APIs)
    if (found.investigationId && account.dbAccountId) {
      try {
        const buckets = await desktopApi.layersListRelationshipBuckets(
          found.investigationId,
          account.dbAccountId,
        );
        const emptySnap = createEmptyPersonalSnapshot(account, found.name);
        setLiveSnapshot(
          mapLiveDataToPersonalSnapshot(
            account,
            found.name,
            {
              platform: account.platform,
              platformAccountId: account.platformAccountId ?? null,
              username: account.handle,
              displayName: account.displayName ?? null,
              biography: emptySnap.biography,
              avatarUrl: account.avatarUrl ?? null,
              isPrivate: false,
              isVerified: false,
              followersCount: null,
              followingCount: null,
              mediaCount: null,
              hasActiveStories: false,
              stories: [],
              observedAt: new Date().toISOString(),
            },
            buckets,
          ),
        );
      } catch {
        // Keep empty snapshot gracefully
      }
    }
  };

  const handleOpenSavedLayers = (
    profileId: string,
    overrideAccountId?: string,
  ) => {
    const found = profiles.find((p) => p.id === profileId);
    if (!found || found.accounts.length === 0) {
      handleSelectProfile(profileId);
      return;
    }
    const account =
      found.accounts.find((a) => a.id === overrideAccountId) ??
      found.accounts.find((a) => a.isPrimaryAvatar) ??
      found.accounts[0];
    setActiveProfileId(profileId);
    setSelectedAccountId(account.id);
    setLayersAutoLoadSaved(true);
    setStep("layers");
  };

  const handleSaveProfileAccounts = async (
    name: string,
    v2Accounts: V2SocialAccount[],
  ) => {
    const synced = await onSyncProfileInvestigation(name, v2Accounts);
    const enrichedAccounts = v2Accounts.map((acc) => {
      const key = `${acc.platform}:${acc.handle.toLowerCase()}`;
      return {
        ...acc,
        dbAccountId: synced?.accountIdsByKey[key] ?? acc.dbAccountId,
      };
    });

    let targetId = editingProfileId;
    const nextProfiles = [...profiles];
    if (editingProfileId) {
      const idx = nextProfiles.findIndex((p) => p.id === editingProfileId);
      if (idx >= 0) {
        nextProfiles[idx] = {
          ...nextProfiles[idx],
          name,
          avatarInitial: pickAvatarInitial(name, enrichedAccounts),
          avatarUrl: pickProfileAvatarUrl(enrichedAccounts),
          accounts: enrichedAccounts,
          investigationId:
            synced?.investigationId ?? nextProfiles[idx].investigationId,
          updatedAt: new Date().toISOString(),
        };
      }
    } else {
      targetId = `v2-prof-${Date.now()}`;
      const newProfile: V2Profile = {
        id: targetId,
        name,
        avatarInitial: pickAvatarInitial(name, enrichedAccounts),
        avatarTint: pickAvatarTint(nextProfiles.length),
        avatarUrl: pickProfileAvatarUrl(enrichedAccounts),
        investigationId: synced?.investigationId ?? null,
        accounts: enrichedAccounts,
        casesCount: 1,
        updatedAt: new Date().toISOString(),
      };
      nextProfiles.unshift(newProfile);
    }

    setProfiles(nextProfiles);
    saveV2Profiles(nextProfiles);
    setActiveProfileId(targetId);
    const primary =
      enrichedAccounts.find((a) => a.isPrimaryAvatar) ?? enrichedAccounts[0];
    if (primary) setSelectedAccountId(primary.id);
    setStep("select-mode");
  };

  const handleStartInvestigation = () => {
    if (selectedMode === "layers") {
      setLayersAutoLoadSaved(false);
      setStep("layers");
      return;
    }
    setStep("personal-preview");
    if (activeProfile && activeAccount) {
      void loadLivePersonalData(activeProfile, activeAccount, false);
    }
  };

  const handleSwitchProfile = () => {
    setStep("profiles");
  };

  const handleDeleteProfile = (profileId: string) => {
    const target = profiles.find((p) => p.id === profileId);
    const nextProfiles = profiles.filter((p) => p.id !== profileId);
    setProfiles(nextProfiles);
    saveV2Profiles(nextProfiles);

    if (target?.investigationId && onDeleteProfileInvestigation) {
      void onDeleteProfileInvestigation(target.investigationId);
    }

    if (activeProfileId === profileId) {
      setActiveProfileId(null);
      setSelectedAccountId("");
      setLiveSnapshot(null);
      setStep((prev) => (prev === "splash" ? prev : "profiles"));
    }
    if (editingProfileId === profileId) {
      setEditingProfileId(null);
    }
  };

  const handleDeleteAccountFromProfile = (
    profileId: string,
    accountId: string,
  ) => {
    const nextProfiles = profiles.map((p) => {
      if (p.id !== profileId) return p;
      const filtered = p.accounts.filter((a) => a.id !== accountId);
      if (filtered.length > 0 && !filtered.some((a) => a.isPrimaryAvatar)) {
        filtered[0] = { ...filtered[0], isPrimaryAvatar: true };
      }
      return {
        ...p,
        accounts: filtered,
        avatarInitial: pickAvatarInitial(p.name, filtered),
        avatarUrl: pickProfileAvatarUrl(filtered),
        updatedAt: new Date().toISOString(),
      };
    });

    setProfiles(nextProfiles);
    saveV2Profiles(nextProfiles);

    if (selectedAccountId === accountId) {
      const updatedProfile = nextProfiles.find((p) => p.id === profileId);
      const nextAccount =
        updatedProfile?.accounts.find((a) => a.isPrimaryAvatar) ??
        updatedProfile?.accounts[0];
      setSelectedAccountId(nextAccount?.id ?? "");
    }
  };

  return (
    <div className="flex h-full w-full overflow-hidden">
      {/* Settings and updates stay reachable when the core fails to start */}
      {(step !== "splash" || initError) && (
        <V2Rail
          copy={copy}
          profiles={step === "splash" ? [] : profiles}
          currentProfileId={
            step === "profiles" || step === "add-accounts"
              ? null
              : (activeProfile?.id ?? null)
          }
          homeActive={step === "profiles"}
          onHome={() => {
            if (step !== "splash") handleSwitchProfile();
          }}
          onSelectProfile={handleSelectProfile}
          onOpenUpdates={onOpenUpdates}
          onOpenSettings={onOpenSettings}
          onToggleLocale={onToggleLocale}
        />
      )}
      <div
        className={
          step === "splash"
            ? "min-w-0 flex-1"
            : "v2-panel relative me-2 mb-2 min-w-0 flex-1 overflow-hidden"
        }
      >
        <AnimatePresence mode="wait">
          <motion.div
            key={step}
            initial={reducedMotion ? false : { opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reducedMotion ? undefined : { opacity: 0, y: -6 }}
            transition={darwinSprings.snappy}
            className="h-full w-full"
          >
            {step === "splash" && (
              <HybridSplash
                copy={copy}
                reducedMotion={reducedMotion}
                isReady={isReady}
                initError={initError}
                onRetryInit={onRetryInit}
                minDurationMs={effectiveSplashMs}
                onComplete={handleSplashComplete}
              />
            )}

            {step === "profiles" && (
              <ProfileSelectorView
                copy={copy}
                backdropMotion={backdropMotion}
                profiles={profiles}
                reducedMotion={reducedMotion}
                onAddUser={handleStartAddUser}
                onSelectProfile={handleSelectProfile}
                onOpenSavedDashboard={(id) => void handleOpenSavedDashboard(id)}
                onOpenSavedLayers={handleOpenSavedLayers}
                onEditProfile={(id) => {
                  setEditingProfileId(id);
                  setStep("add-accounts");
                }}
                onDeleteProfile={handleDeleteProfile}
              />
            )}

            {step === "add-accounts" && (
              <ProfileAccountsSetupView
                copy={copy}
                initialName={editingProfile?.name ?? ""}
                initialAccounts={editingProfile?.accounts ?? []}
                onBack={() =>
                  setStep(editingProfileId ? "select-mode" : "profiles")
                }
                onNext={(name, v2Accounts) => {
                  void handleSaveProfileAccounts(name, v2Accounts);
                }}
              />
            )}

            {step === "select-mode" && activeProfile && (
              <InvestigationModeView
                copy={copy}
                profile={activeProfile}
                selectedAccountId={activeAccount?.id ?? ""}
                selectedMode={selectedMode}
                onSelectAccount={setSelectedAccountId}
                onSelectMode={setSelectedMode}
                onDeleteAccount={(accId) =>
                  handleDeleteAccountFromProfile(activeProfile.id, accId)
                }
                onEditAccounts={() => {
                  setEditingProfileId(activeProfile.id);
                  setStep("add-accounts");
                }}
                onSwitchProfile={handleSwitchProfile}
                onStartInvestigation={handleStartInvestigation}
                onOpenSavedDashboard={() =>
                  void handleOpenSavedDashboard(
                    activeProfile.id,
                    activeAccount?.id,
                  )
                }
                onOpenSavedLayers={() =>
                  handleOpenSavedLayers(activeProfile.id, activeAccount?.id)
                }
              />
            )}

            {step === "personal-preview" &&
              activeProfile &&
              personalSnapshot && (
                <PersonalPreviewView
                  copy={copy}
                  locale={locale}
                  profile={activeProfile}
                  snapshot={personalSnapshot}
                  investigationId={activeProfile.investigationId ?? null}
                  accountId={activeAccount?.dbAccountId ?? null}
                  isLoading={loadingSnapshot}
                  isFetchingRelations={fetchingRelations}
                  onFetchRelationships={
                    activeAccount
                      ? () =>
                          void handleFetchLayer1Relationships(
                            activeProfile,
                            activeAccount,
                          )
                      : undefined
                  }
                  onFetchFullProfilePaid={
                    activeAccount
                      ? () =>
                          void loadLivePersonalData(
                            activeProfile,
                            activeAccount,
                            true,
                          )
                      : undefined
                  }
                  onSwitchProfile={handleSwitchProfile}
                  onOpenApiSettings={onOpenApiSettings}
                  onNext={() => setStep("personal-dashboard")}
                />
              )}

            {step === "personal-dashboard" &&
              activeProfile &&
              personalSnapshot && (
                <PersonalDashboardView
                  copy={copy}
                  profile={activeProfile}
                  snapshot={personalSnapshot}
                  onBack={() => setStep("select-mode")}
                  onSwitchProfile={handleSwitchProfile}
                  onOpenLayers={() => {
                    setLayersAutoLoadSaved(false);
                    setStep("layers");
                  }}
                />
              )}

            {step === "layers" && activeProfile && activeAccount && (
              <V2LayersFlowView
                copy={copy}
                locale={locale}
                profile={activeProfile}
                targetAccount={activeAccount}
                initialLoadSaved={layersAutoLoadSaved}
                onBack={() => {
                  setLayersAutoLoadSaved(false);
                  setStep("select-mode");
                }}
                onSwitchProfile={handleSwitchProfile}
                onOpenApiSettings={onOpenApiSettings}
              />
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

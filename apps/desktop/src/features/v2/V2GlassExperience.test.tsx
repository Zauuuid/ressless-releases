import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { arMessages } from "../../i18n/locales/ar";
import { enMessages } from "../../i18n/locales/en";
import { desktopApi } from "../../shared/api/desktopApi";
import { ErrorBoundary } from "../../shared/ui/ErrorBoundary";
import { PersonalDashboardView } from "./PersonalDashboardView";
import {
  PersonalPreviewView,
  pickRandomMonitorMinutes,
} from "./PersonalPreviewView";
import { ProfileAccountsSetupView } from "./ProfileAccountsSetupView";
import { V2GlassExperience } from "./V2GlassExperience";
import { V2LayersFlowView } from "./V2LayersFlowView";
import { V2SettingsView } from "./V2SettingsView";
import { filterRelationships, loadV2Profiles, saveV2Profiles } from "./v2Data";
import type { V2Profile, V2RelationshipEntry } from "./v2Types";

describe("V2 Smoked-Glass Experience (Live Data, Zero Mock)", () => {
  beforeEach(() => {
    window.localStorage.clear();
    vi.restoreAllMocks();
  });

  it("filters relationships accurately for All / Following / Followers / Mutual + search", () => {
    const sample: V2RelationshipEntry[] = [
      {
        id: "1",
        handle: "sara_design",
        displayName: "Sara",
        platform: "instagram",
        kind: "mutual",
        freshness: "Current",
      },
      {
        id: "2",
        handle: "omar_vfx",
        displayName: "Omar",
        platform: "instagram",
        kind: "following",
        freshness: "Current",
      },
      {
        id: "3",
        handle: "north_feed",
        displayName: "North",
        platform: "instagram",
        kind: "follower",
        freshness: "Current",
      },
    ];

    expect(filterRelationships(sample, "all", "")).toHaveLength(3);
    expect(filterRelationships(sample, "mutual", "")).toHaveLength(1);
    expect(filterRelationships(sample, "following", "")).toHaveLength(2);
    expect(filterRelationships(sample, "followers", "")).toHaveLength(2);
    expect(filterRelationships(sample, "all", "@sara")).toHaveLength(1);
  });

  it("starts with zero fake profiles, supports unified profile lookup, syncs avatar, and keeps Layer 1 explicit", async () => {
    vi.spyOn(desktopApi, "searchPlatformAccounts").mockResolvedValue([
      {
        platform: "instagram",
        platformAccountId: "uid-900",
        username: "saad_live",
        displayName: "Saad Live",
        avatarUrl: "https://cdn.example/saad.jpg",
        isPrivate: false,
        isVerified: true,
        followersCount: 1500,
        followingCount: 200,
      },
    ]);
    vi.spyOn(desktopApi, "fetchAccountProfileSnapshot").mockResolvedValue({
      platform: "instagram",
      platformAccountId: "uid-900",
      username: "saad_live",
      displayName: "Saad Live",
      biography: "Real live bio",
      avatarUrl: "https://cdn.example/saad.jpg",
      isPrivate: false,
      isVerified: true,
      followersCount: 1500,
      followingCount: 200,
      mediaCount: 33,
      hasActiveStories: true,
      stories: [
        {
          id: "st-1",
          mediaType: "image",
          thumbnailUrl: null,
          mediaUrl: null,
          taken_at: "2026-12-21T01:00:00Z",
          takenAt: "2026-12-21T01:00:00Z",
        } as never,
      ],
      observedAt: "2026-12-21T01:00:00Z",
    });

    vi.spyOn(desktopApi, "layersInitializeInvestigation").mockResolvedValue(
      {} as never,
    );
    const expandSpy = vi
      .spyOn(desktopApi, "layersRunLiveExpansion")
      .mockResolvedValue({
        platform: "instagram",
        expansionsPerformed: 1,
        requestsUsed: 2,
        directedPathsFound: 0,
        proximityPathsFound: 0,
        stopReason: "BudgetExpansionsExhausted",
      });
    vi.spyOn(desktopApi, "layersListRelationshipBuckets").mockResolvedValue({
      rootAccountId: "db-acc-1",
      following: [
        {
          accountId: "a1",
          platform: "instagram",
          handle: "mutual_ally",
          displayName: "Mutual Ally",
          relationshipType: "follows",
          lastSeenAt: null,
        },
      ],
      followers: [
        {
          accountId: "a1",
          platform: "instagram",
          handle: "mutual_ally",
          displayName: "Mutual Ally",
          relationshipType: "follows",
          lastSeenAt: null,
        },
      ],
      mutual: [
        {
          accountId: "a1",
          platform: "instagram",
          handle: "mutual_ally",
          displayName: "Mutual Ally",
          relationshipType: "mutual",
          lastSeenAt: null,
        },
      ],
    });

    const onSync = vi.fn().mockResolvedValue({
      investigationId: "inv-live-1",
      accountIdsByKey: { "instagram:saad_live": "db-acc-1" },
    });

    render(
      <V2GlassExperience
        copy={arMessages}
        locale="ar"
        reducedMotion={true}
        onSyncProfileInvestigation={onSync}
      />,
    );

    // Wait for splash -> profiles (should have 0 fake profiles!)
    await waitFor(() => {
      expect(screen.getByTestId("v2-profile-selector")).toBeTruthy();
    });
    expect(screen.queryByText("طارق")).toBeNull();
    expect(screen.queryByText("سارة")).toBeNull();

    // Add user
    fireEvent.click(screen.getByText(arMessages.v2Flow.addUserLabel));
    fireEvent.change(
      screen.getByLabelText(arMessages.v2Flow.profileNameLabel),
      {
        target: { value: "سعد" },
      },
    );
    fireEvent.change(
      screen.getByLabelText(arMessages.v2Flow.addAccountPlaceholder),
      {
        target: { value: "saad" },
      },
    );

    // Unified Profile Lookup (single request, no separate search)
    fireEvent.click(screen.getByText("فحص الحساب"));
    await waitFor(() => {
      expect(screen.getByText("@saad_live")).toBeTruthy();
    });
    fireEvent.click(screen.getByText("@saad_live"));

    // Save & proceed to mode selection
    fireEvent.click(screen.getByText(arMessages.v2Flow.nextButton));
    await waitFor(() => {
      expect(
        screen.getByText(arMessages.v2Flow.startInvestigationButton),
      ).toBeTruthy();
    });

    // Start Personal Preview -> fetches profile only, does NOT auto-burn Layer 1 credits!
    fireEvent.click(
      screen.getByText(arMessages.v2Flow.startInvestigationButton),
    );
    await waitFor(() => {
      expect(screen.getByText("Real live bio")).toBeTruthy();
    });
    expect(expandSpy).not.toHaveBeenCalled();

    // Explicit Layer 1 button opens CostConfirmModal, then triggers live expansion
    fireEvent.click(screen.getByText(/سحب المتابعين والمتابَعين/));
    expect(screen.getByTestId("cost-confirm-modal")).toBeTruthy();
    fireEvent.click(screen.getByTestId("cost-confirm-proceed"));
    await waitFor(() => {
      expect(expandSpy).toHaveBeenCalledTimes(1);
    });

    // Proceed to Personal Dashboard -> shows real mutual_ally
    fireEvent.click(screen.getByText(arMessages.v2Flow.nextButton));
    await waitFor(() => {
      expect(screen.getByText("@mutual_ally")).toBeTruthy();
    });
  });

  it("auto-syncs profile avatar across add, fallback on delete, and clear when empty", async () => {
    render(
      <ProfileAccountsSetupView
        copy={enMessages}
        initialName="Tariq"
        initialAccounts={[
          {
            id: "a1",
            platform: "instagram",
            handle: "first_acc",
            avatarUrl: "https://cdn.example/first.jpg",
            isPrimaryAvatar: true,
          },
          {
            id: "a2",
            platform: "tiktok",
            handle: "second_acc",
            avatarUrl: "https://cdn.example/second.jpg",
            isPrimaryAvatar: false,
          },
        ]}
        onBack={vi.fn()}
        onNext={vi.fn()}
      />,
    );

    const imgs1 = screen.getAllByRole("img") as HTMLImageElement[];
    expect(imgs1.some((img) => img.src.includes("first.jpg"))).toBe(true);

    // Delete first account -> falls back to second_acc avatar automatically
    fireEvent.click(screen.getByLabelText("first_acc"));
    const imgs2 = screen.getAllByRole("img") as HTMLImageElement[];
    expect(imgs2.some((img) => img.src.includes("second.jpg"))).toBe(true);

    // Delete second account -> all accounts removed, avatar disappears completely
    fireEvent.click(screen.getByLabelText("second_acc"));
    expect(screen.queryAllByRole("img")).toHaveLength(0);
  });

  it("supports LAYERS target-only mode when investigator input is left empty", async () => {
    const initSpy = vi
      .spyOn(desktopApi, "layersInitializeInvestigation")
      .mockResolvedValue({} as never);
    vi.spyOn(desktopApi, "layersRunLiveExpansion").mockResolvedValue({
      platform: "instagram",
      expansionsPerformed: 1,
      requestsUsed: 2,
      directedPathsFound: 0,
      proximityPathsFound: 0,
      stopReason: "NoExpandableCandidates",
    });
    vi.spyOn(desktopApi, "layersGetDashboard").mockResolvedValue({
      investigationId: "inv-t1",
      identities: [],
      budget: {} as never,
      targetSideStates: [],
      investigatorSideStates: [],
      directedPaths: [],
      proximityPaths: [],
      independentGroups: [],
      totalDiscoveredAccounts: 2,
      totalRelationships: 1,
      maxTargetDepthReached: 1,
      maxInvestigatorDepthReached: 0,
      pendingCount: 0,
      expandedCount: 1,
    });
    vi.spyOn(desktopApi, "layersListRelationshipBuckets").mockResolvedValue({
      rootAccountId: "db-t1",
      following: [],
      followers: [],
      mutual: [],
    });

    render(
      <V2LayersFlowView
        copy={enMessages}
        locale="en"
        profile={{
          id: "p1",
          name: "Target Case",
          avatarInitial: "T",
          avatarTint: "#26382b",
          investigationId: "inv-t1",
          accounts: [],
          casesCount: 1,
          updatedAt: "2026-12-21T01:00:00Z",
        }}
        targetAccount={{
          id: "acc1",
          platform: "instagram",
          handle: "target_one",
          isPrimaryAvatar: true,
          dbAccountId: "db-t1",
        }}
        onBack={vi.fn()}
        onSwitchProfile={vi.fn()}
      />,
    );

    // Leave investigator empty and start -> confirm cost modal
    fireEvent.click(screen.getByText(enMessages.v2Flow.nextButton));
    fireEvent.click(screen.getByText("Start search"));
    await waitFor(() => {
      expect(screen.getByTestId("cost-confirm-modal")).toBeTruthy();
    });
    fireEvent.click(screen.getByTestId("cost-confirm-proceed"));
    await waitFor(() => {
      expect(initSpy).toHaveBeenCalledWith(
        expect.objectContaining({
          investigationId: "inv-t1",
          targetAccountId: "db-t1",
          investigatorAccountId: null,
        }),
      );
    });
  });

  it("switches between dark and light from settings", () => {
    const onChangeColorMode = vi.fn();
    render(
      <V2SettingsView
        copy={enMessages}
        locale="en"
        appVersion="0.1.0"
        colorMode="dark"
        onChangeColorMode={onChangeColorMode}
        backdropMotion
        onChangeBackdropMotion={vi.fn()}
        onToggleLocale={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Appearance" }));
    expect(
      screen.getByRole("button", { name: "Dark" }).getAttribute("aria-pressed"),
    ).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Light" }));
    expect(onChangeColorMode).toHaveBeenCalledWith("light");
  });

  it("saves Apify, HikerAPI, and displays Apify Quota and Request Ledger in V2SettingsView", async () => {
    vi.spyOn(desktopApi, "getProviderApiKeyStatus").mockResolvedValue({
      hikerapiConfigured: false,
      lamatokConfigured: false,
      apifyConfigured: false,
    });
    vi.spyOn(desktopApi, "getProviderUsageSummary").mockResolvedValue({
      totalLiveRequests: 2,
      totalCacheHits: 5,
      requestsSavedByCache: 5,
      totalItemsFetched: 42,
      estimatedLocalSpendUsd: 0.05,
      cacheEntriesCount: 2,
      recentLogs: [],
    });
    vi.spyOn(desktopApi, "getApifyQuota").mockResolvedValue({
      monthlyUsageUsd: 0.75,
      maxMonthlyUsageUsd: 5.0,
      remainingUsd: 4.25,
      monthlyComputeUnits: 1.1,
      maxMonthlyComputeUnits: 20,
      cycleStartAt: "2026-12-01T00:00:00Z",
      cycleEndAt: "2026-12-29T00:00:00Z",
    });
    const setSpy = vi.spyOn(desktopApi, "setProviderApiKey").mockResolvedValue({
      hikerapiConfigured: false,
      lamatokConfigured: false,
      apifyConfigured: true,
    });

    render(
      <V2SettingsView
        copy={enMessages}
        locale="en"
        appVersion="0.1.0"
        dbSchemaVersion={3}
        initialTab="api-keys"
        colorMode="dark"
        onChangeColorMode={vi.fn()}
        backdropMotion
        onChangeBackdropMotion={vi.fn()}
        onToggleLocale={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    fireEvent.change(screen.getByLabelText("Apify API Token"), {
      target: { value: "apify_mock_test" },
    });
    const saveBtns = screen.getAllByText("Save");
    fireEvent.click(saveBtns[0]);

    await waitFor(() => {
      expect(setSpy).toHaveBeenCalledWith("apify", "apify_mock_test");
    });
    await waitFor(() => {
      expect(screen.getByText("$4.25")).toBeTruthy();
    });

    fireEvent.change(screen.getByLabelText("HikerAPI Access Key"), {
      target: { value: "hk_test_key" },
    });
    fireEvent.click(saveBtns[1]);

    await waitFor(() => {
      expect(setSpy).toHaveBeenCalledWith("hikerapi", "hk_test_key");
    });
  });

  it("deletes a saved profile on right-click and triggers backend investigation delete", async () => {
    const saved: V2Profile[] = [
      {
        id: "prof-del-1",
        name: "Case Alpha",
        avatarInitial: "C",
        avatarTint: "#26382b",
        investigationId: "inv-del-1",
        accounts: [
          {
            id: "acc-1",
            platform: "instagram",
            handle: "alpha_user",
            isPrimaryAvatar: true,
          },
        ],
        casesCount: 1,
        updatedAt: "2026-12-21T01:00:00Z",
      },
    ];
    saveV2Profiles(saved);
    const onDeleteInv = vi.fn().mockResolvedValue(undefined);

    render(
      <V2GlassExperience
        copy={enMessages}
        locale="en"
        reducedMotion={true}
        onSyncProfileInvestigation={vi.fn()}
        onDeleteProfileInvestigation={onDeleteInv}
      />,
    );

    await waitFor(() => {
      expect(screen.getByText("Case Alpha")).toBeTruthy();
    });

    fireEvent.contextMenu(screen.getByLabelText("Case Alpha"));
    expect(screen.getByTestId("v2-context-menu")).toBeTruthy();

    fireEvent.click(screen.getByText(enMessages.v2Flow.deleteProfile));
    fireEvent.click(screen.getByTestId("v2-delete-profile-confirm"));

    await waitFor(() => {
      expect(screen.queryByText("Case Alpha")).toBeNull();
    });
    expect(loadV2Profiles()).toHaveLength(0);
    expect(onDeleteInv).toHaveBeenCalledWith("inv-del-1");
  });

  it("deletes an added account chip on right-click in ProfileAccountsSetupView", () => {
    render(
      <ProfileAccountsSetupView
        copy={enMessages}
        initialName="Tariq"
        initialAccounts={[
          {
            id: "acc-chip-1",
            platform: "instagram",
            handle: "chip_user",
            isPrimaryAvatar: true,
          },
        ]}
        onBack={vi.fn()}
        onNext={vi.fn()}
      />,
    );

    const handleEl = screen.getByText("@chip_user");
    fireEvent.contextMenu(handleEl);
    expect(screen.getByTestId("v2-context-menu")).toBeTruthy();

    fireEvent.click(screen.getByText(enMessages.v2Flow.deleteAccount));
    expect(screen.queryByText("@chip_user")).toBeNull();
  });

  it("deletes an account pill on right-click in InvestigationModeView and persists to localStorage", async () => {
    const saved: V2Profile[] = [
      {
        id: "prof-acc-del",
        name: "Tariq",
        avatarInitial: "T",
        avatarTint: "#26382b",
        investigationId: "inv-acc-del",
        accounts: [
          {
            id: "acc-a",
            platform: "instagram",
            handle: "first_handle",
            isPrimaryAvatar: true,
          },
          {
            id: "acc-b",
            platform: "tiktok",
            handle: "second_handle",
            isPrimaryAvatar: false,
          },
        ],
        casesCount: 1,
        updatedAt: "2026-12-21T01:00:00Z",
      },
    ];
    saveV2Profiles(saved);

    render(
      <V2GlassExperience
        copy={enMessages}
        locale="en"
        reducedMotion={true}
        onSyncProfileInvestigation={vi.fn()}
      />,
    );

    await waitFor(() => {
      expect(screen.getByText("Tariq")).toBeTruthy();
    });
    fireEvent.click(screen.getByLabelText("Tariq"));

    await waitFor(() => {
      expect(screen.getByTestId("v2-select-mode")).toBeTruthy();
    });

    fireEvent.contextMenu(screen.getByText("@second_handle"));
    expect(screen.getByTestId("v2-context-menu")).toBeTruthy();

    fireEvent.click(screen.getByText(enMessages.v2Flow.deleteAccount));

    await waitFor(() => {
      expect(screen.queryByText("@second_handle")).toBeNull();
    });
    const updated = loadV2Profiles();
    expect(updated[0].accounts).toHaveLength(1);
    expect(updated[0].accounts[0].handle).toBe("first_handle");
  });

  it("removes a discovered account row on right-click in PersonalDashboardView", () => {
    render(
      <PersonalDashboardView
        copy={enMessages}
        profile={{
          id: "prof-dash",
          name: "Tariq",
          avatarInitial: "T",
          avatarTint: "#26382b",
          investigationId: null,
          accounts: [],
          casesCount: 1,
          updatedAt: "2026-12-21T01:00:00Z",
        }}
        snapshot={{
          accountId: "acc-dash",
          handle: "target_dash",
          displayName: "Target",
          platform: "instagram",
          avatarInitial: "T",
          avatarUrl: null,
          biography: "",
          isPrivate: false,
          isVerified: false,
          hasActiveStories: false,
          stories: [],
          postsCount: 0,
          followersCount: 10,
          followingCount: 10,
          likesCount: null,
          repostsCount: null,
          dataSource: null,
          isPartial: false,
          relationships: [
            {
              id: "row-1",
              handle: "remove_me_user",
              displayName: "Remove Me",
              platform: "instagram",
              kind: "mutual",
              freshness: "Current",
            },
          ],
        }}
        onSwitchProfile={vi.fn()}
        onOpenLayers={vi.fn()}
      />,
    );

    const rowHandle = screen.getByText("@remove_me_user");
    fireEvent.contextMenu(rowHandle);
    expect(screen.getByTestId("v2-context-menu")).toBeTruthy();

    fireEvent.click(screen.getByText(enMessages.v2Flow.removeFromList));
    expect(screen.queryByText("@remove_me_user")).toBeNull();
  });

  it("renders V2ContextMenu via document.body portal on right-click", async () => {
    saveV2Profiles([
      {
        id: "prof-portal-1",
        name: "Portal Case",
        avatarInitial: "P",
        avatarTint: "#26382b",
        investigationId: "inv-portal-1",
        accounts: [
          {
            id: "acc-p1",
            platform: "instagram",
            handle: "portal_user",
            isPrimaryAvatar: true,
          },
        ],
        casesCount: 1,
        updatedAt: "2026-12-21T01:00:00Z",
      },
    ]);

    render(
      <V2GlassExperience
        copy={enMessages}
        locale="en"
        reducedMotion={true}
        onSyncProfileInvestigation={vi.fn()}
      />,
    );

    await waitFor(() => {
      expect(screen.getByLabelText("Portal Case")).toBeTruthy();
    });

    fireEvent.contextMenu(screen.getByLabelText("Portal Case"));
    const menu = screen.getByTestId("v2-context-menu");
    expect(menu.parentElement).toBe(document.body);

    fireEvent.click(screen.getByText(enMessages.v2Flow.deleteProfile));
    fireEvent.click(screen.getByTestId("v2-delete-profile-confirm"));
    await waitFor(() => {
      expect(screen.queryByText("Portal Case")).toBeNull();
    });
    expect(loadV2Profiles()).toHaveLength(0);
  });

  it("blocks Arabic Instagram handle client-side with zero API request", async () => {
    const searchSpy = vi.spyOn(desktopApi, "searchPlatformAccounts");

    render(
      <ProfileAccountsSetupView
        copy={arMessages}
        onBack={vi.fn()}
        onNext={vi.fn()}
      />,
    );

    const handleInput = screen.getByPlaceholderText(
      arMessages.v2Flow.addAccountPlaceholder,
    );
    fireEvent.change(handleInput, { target: { value: "سعد" } });
    fireEvent.click(screen.getByTestId("v2-lookup-account-btn"));

    await waitFor(() => {
      expect(screen.getByText(/أحرف إنجليزية/)).toBeTruthy();
    });
    expect(searchSpy).not.toHaveBeenCalled();
  });

  it("requires CostConfirmModal confirmation before Layer 1 paid relationship fetch", () => {
    const onFetch = vi.fn();
    render(
      <PersonalPreviewView
        copy={arMessages}
        locale="ar"
        profile={{
          id: "p-cost",
          name: "Saad",
          avatarInitial: "S",
          avatarTint: "#1e293b",
          investigationId: "inv-cost",
          accounts: [
            {
              id: "a-1",
              platform: "instagram",
              handle: "saad_live",
              isPrimaryAvatar: true,
            },
          ],
          casesCount: 1,
          updatedAt: "2026-12-21T08:00:00Z",
        }}
        snapshot={{
          accountId: "a-1",
          handle: "saad_live",
          platform: "instagram",
          displayName: "Saad",
          avatarInitial: "S",
          avatarUrl: null,
          biography: "",
          isPrivate: false,
          isVerified: false,
          hasActiveStories: false,
          postsCount: 5,
          followersCount: 100,
          followingCount: 50,
          likesCount: null,
          repostsCount: null,
          dataSource: null,
          isPartial: false,
          stories: [],
          relationships: [],
        }}
        isLoading={false}
        onFetchRelationships={onFetch}
        onSwitchProfile={vi.fn()}
        onNext={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByText(/سحب المتابعين والمتابَعين/));
    expect(onFetch).not.toHaveBeenCalled();
    expect(screen.getByTestId("cost-confirm-modal")).toBeTruthy();

    fireEvent.click(screen.getByTestId("cost-confirm-proceed"));
    expect(onFetch).toHaveBeenCalledTimes(1);
  });

  it("ErrorBoundary catches runtime errors cleanly without white-screen crash", () => {
    const consoleSpy = vi.spyOn(console, "error").mockImplementation(() => {});
    function BrokenChild(): never {
      throw new Error("boom_ui_crash");
    }

    render(
      <ErrorBoundary>
        <BrokenChild />
      </ErrorBoundary>,
    );

    expect(screen.getByTestId("global-error-boundary")).toBeTruthy();
    expect(screen.getByText(/boom_ui_crash/)).toBeTruthy();
    consoleSpy.mockRestore();
  });

  it("pickRandomMonitorMinutes stays strictly within 5-15, 15-25, 30-60, and 60-120 ranges", () => {
    for (let i = 0; i < 20; i += 1) {
      const r1 = pickRandomMonitorMinutes("5-15");
      expect(r1).toBeGreaterThanOrEqual(5);
      expect(r1).toBeLessThanOrEqual(15);

      const r2 = pickRandomMonitorMinutes("15-25");
      expect(r2).toBeGreaterThanOrEqual(15);
      expect(r2).toBeLessThanOrEqual(25);

      const r3 = pickRandomMonitorMinutes("30-60");
      expect(r3).toBeGreaterThanOrEqual(30);
      expect(r3).toBeLessThanOrEqual(60);

      const r4 = pickRandomMonitorMinutes("60-120");
      expect(r4).toBeGreaterThanOrEqual(60);
      expect(r4).toBeLessThanOrEqual(120);
    }
  });

  it("Updates tab checks Zauuuid/ressless-releases automatically, hides current release, and renders Markdown", async () => {
    const checkSpy = vi
      .spyOn(desktopApi, "checkGithubReleases")
      .mockResolvedValue([
        {
          tagName: "v0.3.0",
          name: "Ressless v0.3.0",
          body: "## Highlights\n- **Faster** graph discovery",
          publishedAt: "2026-12-25T10:00:00Z",
          prerelease: false,
          isNewer: true,
          isCurrent: false,
          installerName: "Ressless_0.3.0_x64-setup.exe",
          installerUrl:
            "https://github.com/Zauuuid/ressless-releases/releases/download/v0.3.0/Ressless_0.3.0_x64-setup.exe",
          installerSizeBytes: 5_000_000,
          expectedSha256:
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        },
        {
          tagName: "v0.2.0",
          name: "Current Release",
          body: "Already installed",
          publishedAt: "2026-12-21T10:00:00Z",
          prerelease: false,
          isNewer: false,
          isCurrent: true,
          installerName: null,
          installerUrl: null,
          installerSizeBytes: null,
        },
      ]);

    const { container } = render(
      <V2SettingsView
        copy={enMessages}
        locale="en"
        appVersion="0.2.0"
        dbSchemaVersion={4}
        initialTab="updates"
        colorMode="dark"
        onChangeColorMode={vi.fn()}
        backdropMotion
        onChangeBackdropMotion={vi.fn()}
        onToggleLocale={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    await waitFor(() => {
      expect(checkSpy).toHaveBeenCalledWith(
        "Zauuuid/ressless-releases",
        "0.2.0",
      );
      expect(screen.getByText(/Update to Latest \(v0\.3\.0\)/)).toBeTruthy();
      expect(screen.getByText("Highlights")).toBeTruthy();
    });
    expect(screen.queryByText("Already installed")).toBeNull();
    expect(screen.getByRole("link", { name: "Docs" })).toHaveProperty(
      "href",
      "https://github.com/Zauuuid/ressless-releases#readme",
    );
    expect(screen.getByRole("link", { name: "Support" })).toHaveProperty(
      "href",
      "https://discord.com/users/429005656457084956",
    );
    expect(container.textContent).not.toContain("##");
    expect(container.textContent).not.toContain("**");
    expect(screen.queryByPlaceholderText(/ghp_/)).toBeNull();
    expect(screen.queryByPlaceholderText(/owner\/ressless/)).toBeNull();

    const dlSpy = vi
      .spyOn(desktopApi, "downloadAndLaunchRelease")
      .mockResolvedValue("C:\\updates\\Ressless_0.3.0_x64-setup.exe");
    fireEvent.click(screen.getByRole("button", { name: /Update Now/ }));
    await waitFor(() => {
      expect(dlSpy).toHaveBeenCalledWith(
        "https://github.com/Zauuuid/ressless-releases/releases/download/v0.3.0/Ressless_0.3.0_x64-setup.exe",
        "Ressless_0.3.0_x64-setup.exe",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "v0.3.0",
      );
    });
  });

  it("opens saved analytics dashboard directly via right-click shortcut at $0 without live fetch", async () => {
    window.localStorage.setItem(
      "ressless.v2.profiles",
      JSON.stringify([
        {
          id: "prof-saved-1",
          name: "Tariq",
          avatarInitial: "T",
          avatarTint: "#16211b",
          avatarUrl: null,
          investigationId: "inv-saved-1",
          accounts: [
            {
              id: "acc-saved-1",
              platform: "tiktok",
              handle: "tariq_tt",
              isPrimaryAvatar: true,
              dbAccountId: "db-acc-1",
            },
          ],
          casesCount: 1,
          updatedAt: "2026-12-21T00:00:00Z",
        },
      ]),
    );

    const fetchSpy = vi.spyOn(desktopApi, "fetchAccountProfileSnapshot");
    const bucketsSpy = vi
      .spyOn(desktopApi, "layersListRelationshipBuckets")
      .mockResolvedValue({
        rootAccountId: "db-acc-1",
        following: [],
        followers: [],
        mutual: [
          {
            accountId: "db-m-1",
            platform: "tiktok",
            handle: "mutual_tt",
            displayName: "Mutual TT",
            relationshipType: "mutual",
            lastSeenAt: "2026-12-21T00:00:00Z",
          },
        ],
      });

    render(
      <V2GlassExperience
        copy={enMessages}
        locale="en"
        reducedMotion={true}
        splashMinDurationMs={0}
        onSyncProfileInvestigation={vi.fn()}
      />,
    );

    await waitFor(() => {
      expect(screen.getByTestId("v2-profile-selector")).toBeTruthy();
    });

    const profileBtn = screen.getByRole("button", { name: "Tariq" });
    fireEvent.contextMenu(profileBtn);

    const shortcutBtn = await screen.findByText(
      /Open Analytics Dashboard \(\$0\)/,
    );
    fireEvent.click(shortcutBtn);

    await waitFor(() => {
      expect(screen.getByTestId("v2-personal-dashboard")).toBeTruthy();
      expect(screen.getByText(/@mutual_tt/)).toBeTruthy();
    });
    expect(bucketsSpy).toHaveBeenCalledWith("inv-saved-1", "db-acc-1");
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});

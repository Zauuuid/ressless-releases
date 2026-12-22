import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { MotionConfig, useReducedMotion } from "framer-motion";
import { Sparkles } from "lucide-react";
import { version as packageVersion } from "../../package.json";
import { appConfig, type SupportedLocale } from "../config/app.config";
import {
  brandConfig,
  themePresets,
  type ThemeId,
} from "../config/brand.config";
import { HistoryView } from "../features/history/HistoryView";
import { InvestigationsView } from "../features/investigations/InvestigationsView";
import { LayersView } from "../features/layers/LayersView";
import { SettingsView } from "../features/settings/SettingsView";
import { StorageView } from "../features/storage/StorageView";
import { WorkspaceView } from "../features/workspace/WorkspaceView";
import {
  V2GlassExperience,
  type SyncedV2InvestigationResult,
} from "../features/v2/V2GlassExperience";
import {
  V2SettingsView,
  type SettingsTab,
} from "../features/v2/V2SettingsView";
import { V2Titlebar } from "../features/v2/V2Titlebar";
import { V2Notice } from "../features/v2/V2Ui";
import type { V2SocialAccount } from "../features/v2/v2Types";
import { messages } from "../i18n";
import {
  desktopApi,
  isTauriRuntime,
  pickNewerReleases,
  type AccountDto,
  type AppHealth,
  type AuditEventDto,
  type DiscoveredAccountDto,
  type DiscoveryJobStatusDto,
  type InvestigationDto,
  type StartDiscoveryInputDto,
  type SubjectDto,
  type TimelineEntryDto,
} from "../shared/api/desktopApi";
import { Ltr } from "../shared/ui/Bidi";
import { Button } from "../shared/ui/Button";
import { IconRail, type NavSection } from "../shared/ui/IconRail";
import { LiquidWaterBackdrop } from "../shared/ui/LiquidWaterBackdrop";
import { SkeletonCard } from "../shared/ui/SkeletonCard";
import { Titlebar } from "../shared/ui/Titlebar";
import { Modal } from "../shared/ui/Surface";
import { useScrollReveal } from "../shared/ui/useScrollReveal";
import { cn } from "../shared/ui/cn";
import { formatFriendlyError } from "../shared/validation/errorMessages";

export type ExperienceMode = "v2-glass" | "classic";

export interface AppProps {
  initialExperience?: ExperienceMode;
}

export function App({ initialExperience }: AppProps = {}) {
  const defaultExperience: ExperienceMode =
    initialExperience ??
    (import.meta.env.MODE === "test" ? "classic" : "v2-glass");
  const [experienceMode] = useState<ExperienceMode>(defaultExperience);
  const [v2SettingsOpen, setV2SettingsOpen] = useState<boolean>(false);
  const [v2SettingsTab, setV2SettingsTab] = useState<SettingsTab>("general");
  const [newerVersion, setNewerVersion] = useState<string>();
  // Skipping is never saved, so the reminder returns on the next launch
  const [updateSkipped, setUpdateSkipped] = useState(false);
  const [v2StepLabel, setV2StepLabel] = useState<string>("");
  const [initError, setInitError] = useState<string | null>(null);
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [locale, setLocale] = useState<SupportedLocale>(
    appConfig.defaultLocale,
  );
  const [activeSection, setActiveSection] =
    useState<NavSection>("investigations");
  const [health, setHealth] = useState<AppHealth | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [themeId, setThemeId] = useState<ThemeId>(brandConfig.defaultTheme);
  const [windowOpacity, setWindowOpacity] = useState<number>(
    brandConfig.defaultWindowOpacity,
  );
  const [textScale, setTextScale] = useState<number>(
    brandConfig.typography.defaultScale,
  );
  const [reducedMotion, setReducedMotion] = useState<boolean>(false);
  const systemReducedMotion = useReducedMotion();
  // null follows the system until the user picks
  const [savedBackdropMotion, setSavedBackdropMotion] = useState<
    boolean | null
  >(null);
  const backdropMotion =
    savedBackdropMotion ?? !(reducedMotion || systemReducedMotion);

  const [investigations, setInvestigations] = useState<InvestigationDto[]>([]);
  const [selectedInvestigation, setSelectedInvestigation] =
    useState<InvestigationDto | null>(null);
  const [subjects, setSubjects] = useState<SubjectDto[]>([]);
  const [accounts, setAccounts] = useState<AccountDto[]>([]);
  const [timelineEntries, setTimelineEntries] = useState<TimelineEntryDto[]>(
    [],
  );
  const [auditEvents, setAuditEvents] = useState<AuditEventDto[]>([]);
  const [discoveryJobsByInv, setDiscoveryJobsByInv] = useState<
    Record<string, DiscoveryJobStatusDto>
  >({});
  const [discoveredByInv, setDiscoveredByInv] = useState<
    Record<string, DiscoveredAccountDto[]>
  >({});

  const stageRef = useRef<HTMLElement>(null);
  const copy = messages[locale];
  const inTauri = isTauriRuntime();
  const activePreset = themePresets[themeId];

  useScrollReveal(stageRef, `${activeSection}-${isLoading}`, reducedMotion);

  const installedVersion = health?.version ?? packageVersion;
  useEffect(() => {
    if (experienceMode !== "v2-glass" || isLoading) return;
    desktopApi
      .checkGithubReleases(appConfig.releasesRepo, installedVersion)
      .then((list) => setNewerVersion(pickNewerReleases(list)[0]?.tagName))
      // Offline at launch is normal; the updates page reports its own errors
      .catch(() => undefined);
  }, [experienceMode, isLoading, installedVersion]);

  const openV2Settings = (tab: SettingsTab) => {
    if (tab === "updates") setUpdateSkipped(true);
    setV2SettingsTab(tab);
    setV2SettingsOpen(true);
  };

  useEffect(() => {
    document.documentElement.lang = locale;
    document.documentElement.dir = copy.dir;
  }, [locale, copy.dir]);

  useEffect(() => {
    document.documentElement.style.setProperty(
      "--font-scale",
      String(textScale),
    );
  }, [textScale]);

  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute("data-color-mode", activePreset.mode);
    root.style.setProperty("--theme-bg-rgb", activePreset.bgRgb);
    root.style.setProperty("--chrome-rgb", activePreset.chromeRgb);
    root.style.setProperty("--popover-rgb", activePreset.popoverRgb);
    root.style.setProperty("--glass-rgb", activePreset.glassRgb);
    root.style.setProperty("--background", activePreset.background);
    root.style.setProperty("--foreground", activePreset.foreground);
    root.style.setProperty("--primary", activePreset.primary);
    root.style.setProperty("--primary-hover", activePreset.primaryHover);
    root.style.setProperty(
      "--primary-foreground",
      activePreset.primaryForeground,
    );
    root.style.setProperty("--secondary", activePreset.secondary);
    root.style.setProperty(
      "--secondary-foreground",
      activePreset.secondaryForeground,
    );
    root.style.setProperty("--accent", activePreset.accent);
    root.style.setProperty(
      "--accent-foreground",
      activePreset.accentForeground,
    );
    root.style.setProperty("--card", activePreset.card);
    root.style.setProperty("--card-elevated", activePreset.cardElevated);
    root.style.setProperty("--card-foreground", activePreset.cardForeground);
    root.style.setProperty("--popover", activePreset.popover);
    root.style.setProperty(
      "--popover-foreground",
      activePreset.popoverForeground,
    );
    root.style.setProperty("--muted", activePreset.muted);
    root.style.setProperty("--muted-foreground", activePreset.mutedForeground);
    root.style.setProperty("--border", activePreset.border);
    root.style.setProperty("--border-strong", activePreset.borderStrong);
    root.style.setProperty("--input", activePreset.input);
    root.style.setProperty("--ring", activePreset.ring);
    root.style.setProperty("--destructive", activePreset.destructive);
    root.style.setProperty(
      "--destructive-foreground",
      activePreset.destructiveForeground,
    );
    root.style.setProperty("--chart-1", activePreset.charts[0]);
    root.style.setProperty("--chart-2", activePreset.charts[1]);
    root.style.setProperty("--chart-3", activePreset.charts[2]);
    root.style.setProperty("--chart-4", activePreset.charts[3]);
    root.style.setProperty("--chart-5", activePreset.charts[4]);
    root.style.setProperty("--sidebar", activePreset.sidebar.background);
    root.style.setProperty(
      "--sidebar-foreground",
      activePreset.sidebar.foreground,
    );
    root.style.setProperty("--sidebar-primary", activePreset.sidebar.primary);
    root.style.setProperty(
      "--sidebar-primary-foreground",
      activePreset.sidebar.primaryForeground,
    );
    root.style.setProperty("--sidebar-accent", activePreset.sidebar.accent);
    root.style.setProperty(
      "--sidebar-accent-foreground",
      activePreset.sidebar.accentForeground,
    );
    root.style.setProperty("--sidebar-border", activePreset.sidebar.border);
    root.style.setProperty("--sidebar-ring", activePreset.sidebar.ring);
    root.style.setProperty("--window-opacity", String(windowOpacity));
    if (!isLoading) {
      void desktopApi.setAppSetting("ui.theme", themeId).catch(() => {});
      void desktopApi
        .setAppSetting("ui.windowOpacity", String(windowOpacity))
        .catch(() => {});
      void desktopApi
        .setAppSetting("ui.textScale", String(textScale))
        .catch(() => {});
      void desktopApi
        .setAppSetting("ui.reducedMotion", String(reducedMotion))
        .catch(() => {});
    }
  }, [
    activePreset,
    windowOpacity,
    themeId,
    textScale,
    reducedMotion,
    isLoading,
  ]);

  // Keyboard zoom support: Ctrl + +, Ctrl + -, Ctrl + 0
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      if (e.key === "+" || e.key === "=") {
        e.preventDefault();
        setTextScale((prev) =>
          Math.min(
            brandConfig.typography.maxScale,
            Number((prev + 0.05).toFixed(2)),
          ),
        );
      } else if (e.key === "-") {
        e.preventDefault();
        setTextScale((prev) =>
          Math.max(
            brandConfig.typography.minScale,
            Number((prev - 0.05).toFixed(2)),
          ),
        );
      } else if (e.key === "0") {
        e.preventDefault();
        setTextScale(brandConfig.typography.defaultScale);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Global unhandled rejection & window error catcher
  useEffect(() => {
    const onUnhandledRejection = (event: PromiseRejectionEvent) => {
      event.preventDefault();
      setGlobalError(formatFriendlyError(event.reason, locale));
    };
    const onWindowError = (event: ErrorEvent) => {
      setGlobalError(formatFriendlyError(event.error ?? event.message, locale));
    };
    window.addEventListener("unhandledrejection", onUnhandledRejection);
    window.addEventListener("error", onWindowError);
    return () => {
      window.removeEventListener("unhandledrejection", onUnhandledRejection);
      window.removeEventListener("error", onWindowError);
    };
  }, [locale]);

  const runStartupInit = useCallback(async () => {
    setInitError(null);
    setIsLoading(true);
    try {
      const [
        h,
        invs,
        savedLocale,
        savedTheme,
        savedScale,
        savedOpacity,
        savedMotion,
        savedBackdrop,
      ] = await Promise.all([
        desktopApi.appHealth(),
        desktopApi.listInvestigations(),
        desktopApi.getAppSetting("ui.locale").catch(() => null),
        desktopApi.getAppSetting("ui.theme").catch(() => null),
        desktopApi.getAppSetting("ui.textScale").catch(() => null),
        desktopApi.getAppSetting("ui.windowOpacity").catch(() => null),
        desktopApi.getAppSetting("ui.reducedMotion").catch(() => null),
        desktopApi.getAppSetting("ui.backdropMotion").catch(() => null),
      ]);
      if (savedLocale === "ar" || savedLocale === "en") setLocale(savedLocale);
      if (savedTheme === "ressless-dark" || savedTheme === "ressless-light") {
        setThemeId(savedTheme);
      }
      if (savedScale) {
        const n = Number(savedScale);
        if (!Number.isNaN(n) && n >= 0.85 && n <= 1.3) setTextScale(n);
      }
      if (savedOpacity) {
        const n = Number(savedOpacity);
        if (!Number.isNaN(n) && n >= 0.55 && n <= 1) setWindowOpacity(n);
      }
      if (savedMotion === "true" || savedMotion === "false") {
        setReducedMotion(savedMotion === "true");
      }
      if (savedBackdrop === "true" || savedBackdrop === "false") {
        setSavedBackdropMotion(savedBackdrop === "true");
      }
      setHealth(h);
      setInvestigations(invs);
      if (invs.length > 0) {
        const firstInv = invs[0];
        setSelectedInvestigation(firstInv);
        const [subjs, invAccounts, discovered, jobStatus, timeline, audits] =
          await Promise.all([
            desktopApi.listSubjects(firstInv.id),
            desktopApi.listInvestigationAccounts(firstInv.id),
            desktopApi.listDiscoveredAccounts(firstInv.id),
            desktopApi.getDiscoveryJobStatus(firstInv.id),
            desktopApi.getInvestigationTimeline(firstInv.id),
            desktopApi.listInvestigationAuditEvents(firstInv.id),
          ]);
        setSubjects(subjs);
        setAccounts(invAccounts);
        setDiscoveredByInv((prev) => ({
          ...prev,
          [firstInv.id]: discovered,
        }));
        setDiscoveryJobsByInv((prev) => ({
          ...prev,
          [firstInv.id]: jobStatus,
        }));
        setTimelineEntries(timeline);
        setAuditEvents(audits);
      }
    } catch (err) {
      setInitError(formatFriendlyError(err, appConfig.defaultLocale));
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void runStartupInit();
  }, [runStartupInit]);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    void listen<DiscoveryJobStatusDto>("discovery-progress", (event) => {
      const st = event.payload;
      setDiscoveryJobsByInv((prev) => ({
        ...prev,
        [st.investigationId]: st,
      }));
      if (
        st.status === "completed" ||
        st.status === "paused" ||
        st.status === "cancelled" ||
        st.status === "failed"
      ) {
        void Promise.all([
          desktopApi.listDiscoveredAccounts(st.investigationId),
          desktopApi.getInvestigationTimeline(st.investigationId),
        ]).then(([discovered, timeline]) => {
          setDiscoveredByInv((prev) => ({
            ...prev,
            [st.investigationId]: discovered,
          }));
          if (selectedInvestigation?.id === st.investigationId) {
            setTimelineEntries(timeline);
          }
        });
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [inTauri, selectedInvestigation?.id]);

  const toggleLocale = () => {
    setLocale((prev) => {
      const next = prev === "ar" ? "en" : "ar";
      void desktopApi.setAppSetting("ui.locale", next).catch(() => {});
      return next;
    });
  };

  const handleOpenInvestigation = async (inv: InvestigationDto) => {
    setSelectedInvestigation(inv);
    const [subjs, invAccounts, discovered, jobStatus, timeline, audits] =
      await Promise.all([
        desktopApi.listSubjects(inv.id),
        desktopApi.listInvestigationAccounts(inv.id),
        desktopApi.listDiscoveredAccounts(inv.id),
        desktopApi.getDiscoveryJobStatus(inv.id),
        desktopApi.getInvestigationTimeline(inv.id),
        desktopApi.listInvestigationAuditEvents(inv.id),
      ]);
    setSubjects(subjs);
    setAccounts(invAccounts);
    setDiscoveredByInv((prev) => ({ ...prev, [inv.id]: discovered }));
    setDiscoveryJobsByInv((prev) => ({ ...prev, [inv.id]: jobStatus }));
    setTimelineEntries(timeline);
    setAuditEvents(audits);
    setActiveSection("workspace");
  };

  const handleCreateInvestigation = async (
    title: string,
    description: string,
  ) => {
    const created = await desktopApi.createInvestigation(title, description);
    setInvestigations((prev) => [created, ...prev]);
    setSelectedInvestigation(created);
    setSubjects([]);
    setAccounts([]);
    setTimelineEntries([]);
    setAuditEvents([]);
  };

  const handleDeleteInvestigation = async (investigationId: string) => {
    await desktopApi.deleteInvestigation(investigationId, "user_requested");
    setInvestigations((prev) => prev.filter((i) => i.id !== investigationId));
    if (selectedInvestigation?.id === investigationId) {
      setSelectedInvestigation(null);
      setSubjects([]);
      setAccounts([]);
      setTimelineEntries([]);
      setAuditEvents([]);
    }
  };

  const handleAddSubject = async (label: string, notes: string) => {
    if (!selectedInvestigation) return;
    const created = await desktopApi.createSubject(
      selectedInvestigation.id,
      label,
      notes,
    );
    setSubjects((prev) => [...prev, created]);
  };

  const handleAddAccount = async (input: {
    platform: string;
    platformAccountId: string;
    primaryHandle: string;
    displayName: string;
  }) => {
    if (!selectedInvestigation) return;
    const created = await desktopApi.addAccount({
      investigationId: selectedInvestigation.id,
      ...input,
    });
    setAccounts((prev) => {
      if (prev.some((a) => a.id === created.id)) return prev;
      return [...prev, created];
    });
  };

  const handleStartDiscovery = async (
    input: Omit<StartDiscoveryInputDto, "investigationId">,
  ) => {
    if (!selectedInvestigation) return;
    const invId = selectedInvestigation.id;
    const status = await desktopApi.startDiscoveryJob({
      investigationId: invId,
      ...input,
    });
    setDiscoveryJobsByInv((prev) => ({ ...prev, [invId]: status }));
    const [discovered, timeline, audits] = await Promise.all([
      desktopApi.listDiscoveredAccounts(invId),
      desktopApi.getInvestigationTimeline(invId),
      desktopApi.listInvestigationAuditEvents(invId),
    ]);
    setDiscoveredByInv((prev) => ({ ...prev, [invId]: discovered }));
    setTimelineEntries(timeline);
    setAuditEvents(audits);
  };

  const handleCreateFollowupInvestigation = async (
    title: string,
    accountIds: string[],
  ) => {
    if (!selectedInvestigation) return;
    const created = await desktopApi.createFollowupInvestigation({
      sourceInvestigationId: selectedInvestigation.id,
      title,
      accountIds,
    });
    setInvestigations((prev) => [created, ...prev]);
    await handleOpenInvestigation(created);
  };

  const handlePauseDiscovery = async () => {
    if (!selectedInvestigation) return;
    const invId = selectedInvestigation.id;
    const status = await desktopApi.pauseDiscoveryJob(invId);
    setDiscoveryJobsByInv((prev) => ({ ...prev, [invId]: status }));
  };

  const handleResumeDiscovery = async () => {
    if (!selectedInvestigation) return;
    const invId = selectedInvestigation.id;
    const status = await desktopApi.resumeDiscoveryJob(invId);
    setDiscoveryJobsByInv((prev) => ({ ...prev, [invId]: status }));
    const discovered = await desktopApi.listDiscoveredAccounts(invId);
    setDiscoveredByInv((prev) => ({ ...prev, [invId]: discovered }));
  };

  const handleCancelDiscovery = async () => {
    if (!selectedInvestigation) return;
    const invId = selectedInvestigation.id;
    const status = await desktopApi.cancelDiscoveryJob(invId);
    setDiscoveryJobsByInv((prev) => ({ ...prev, [invId]: status }));
  };

  const handleSyncV2ProfileInvestigation = async (
    profileName: string,
    v2Accounts: V2SocialAccount[],
  ): Promise<SyncedV2InvestigationResult | null> => {
    try {
      const created = await desktopApi.createInvestigation(profileName);
      setInvestigations((prev) => [created, ...prev]);
      setSelectedInvestigation(created);
      const subject = await desktopApi.createSubject(created.id, profileName);
      setSubjects([subject]);
      const addedAccounts: AccountDto[] = [];
      const accountIdsByKey: Record<string, string> = {};
      for (const acc of v2Accounts) {
        const createdAcc = await desktopApi.addAccount({
          investigationId: created.id,
          platform: acc.platform,
          platformAccountId: acc.platformAccountId ?? "",
          primaryHandle: acc.handle,
          displayName: acc.displayName ?? acc.handle,
        });
        addedAccounts.push(createdAcc);
        accountIdsByKey[`${acc.platform}:${acc.handle.toLowerCase()}`] =
          createdAcc.id;
      }
      setAccounts(addedAccounts);
      return { investigationId: created.id, accountIdsByKey };
    } catch {
      return null;
    }
  };

  if (experienceMode === "v2-glass") {
    return (
      <MotionConfig reducedMotion={reducedMotion ? "always" : "user"}>
        <div
          className="workstation v2-theme v2-black-base relative flex h-screen w-screen flex-col overflow-hidden text-[var(--foreground)]"
          dir={copy.dir}
          data-reduced-motion={reducedMotion ? "true" : "false"}
        >
          <V2Titlebar copy={copy} stepLabel={v2StepLabel} />

          {globalError && (
            <div className="fixed inset-x-0 bottom-4 z-[var(--z-tooltip)] mx-auto w-[min(92vw,520px)] rounded-xl bg-[var(--modal-bg)] shadow-[var(--elevation-4)]">
              <V2Notice
                tone="danger"
                onDismiss={() => setGlobalError(null)}
                dismissLabel={locale === "ar" ? "إغلاق" : "Dismiss"}
              >
                {globalError}
              </V2Notice>
            </div>
          )}

          {/* The step label is empty while the splash is showing */}
          {newerVersion && !updateSkipped && !globalError && v2StepLabel && (
            <div className="fixed inset-x-0 bottom-4 z-[var(--z-sticky)] mx-auto w-[min(92vw,520px)] rounded-xl bg-[var(--modal-bg)] shadow-[var(--elevation-4)]">
              <V2Notice
                actions={
                  <>
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={() => openV2Settings("updates")}
                    >
                      {locale === "ar" ? "تحديث" : "Update"}
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => setUpdateSkipped(true)}
                    >
                      {locale === "ar" ? "تخطي" : "Skip"}
                    </Button>
                  </>
                }
              >
                {locale === "ar"
                  ? "فيه تحديث جديد متاح: "
                  : "A new update is available: "}
                <Ltr>{newerVersion}</Ltr>
              </V2Notice>
            </div>
          )}

          <main className="relative z-[var(--z-base)] min-h-0 flex-1 overflow-hidden">
            <V2GlassExperience
              copy={copy}
              locale={locale}
              reducedMotion={reducedMotion}
              backdropMotion={backdropMotion}
              isReady={!isLoading && (Boolean(health) || !inTauri)}
              initError={initError}
              onRetryInit={() => void runStartupInit()}
              onSyncProfileInvestigation={handleSyncV2ProfileInvestigation}
              onDeleteProfileInvestigation={async (id) => {
                try {
                  await handleDeleteInvestigation(id);
                } catch {
                  // ignore if already removed in local store
                }
              }}
              onOpenApiSettings={() => openV2Settings("api-keys")}
              onOpenSettings={() => openV2Settings("general")}
              onOpenUpdates={() => openV2Settings("updates")}
              onToggleLocale={toggleLocale}
              onStepLabelChange={setV2StepLabel}
            />
          </main>

          <Modal
            open={v2SettingsOpen}
            onClose={() => setV2SettingsOpen(false)}
            ariaLabel={copy.nav.settings}
            size="xl"
            scopeClassName="v2-theme"
            className="rounded-2xl border-0 bg-[rgb(var(--frame-rgb))] p-2"
          >
            <V2SettingsView
              copy={copy}
              locale={locale}
              appVersion={installedVersion}
              dbSchemaVersion={health?.dbSchemaVersion}
              initialTab={v2SettingsTab}
              newerVersion={newerVersion}
              colorMode={activePreset.mode}
              onChangeColorMode={(mode) =>
                setThemeId(
                  mode === "light" ? "ressless-light" : "ressless-dark",
                )
              }
              backdropMotion={backdropMotion}
              onChangeBackdropMotion={(on) => {
                setSavedBackdropMotion(on);
                void desktopApi
                  .setAppSetting("ui.backdropMotion", String(on))
                  .catch(() => {});
              }}
              onToggleLocale={toggleLocale}
              onClose={() => setV2SettingsOpen(false)}
            />
          </Modal>
        </div>
      </MotionConfig>
    );
  }

  return (
    <MotionConfig reducedMotion={reducedMotion ? "always" : "user"}>
      <div
        className="workstation ressless-window relative flex h-screen w-screen flex-col overflow-hidden text-[var(--foreground)]"
        dir={copy.dir}
        data-color-mode={activePreset.mode}
        data-reduced-motion={reducedMotion ? "true" : "false"}
      >
        <LiquidWaterBackdrop reducedMotion={reducedMotion} />

        <Titlebar
          copy={copy}
          locale={locale}
          activeSection={activeSection}
          themeId={themeId}
          windowOpacity={windowOpacity}
          onToggleLocale={toggleLocale}
          onChangeTheme={setThemeId}
          onChangeOpacity={setWindowOpacity}
        />

        {/* Main Desktop Body: Sidebar Icon Rail + Token-Aligned Content Stage */}
        <div className="relative z-[var(--z-base)] flex min-h-0 flex-1 flex-col md:flex-row">
          <IconRail
            copy={copy}
            activeSection={activeSection}
            onSelectSection={setActiveSection}
          />

          <main
            ref={stageRef}
            className="flex-1 overflow-y-auto px-[var(--space-5)] py-[var(--space-6)] sm:px-[var(--space-8)] sm:py-[var(--space-8)]"
          >
            <div className="mx-auto grid max-w-[1060px] gap-[var(--space-6)]">
              {isLoading ? (
                <div className="grid gap-[var(--space-5)]">
                  <SkeletonCard lines={3} label={copy.loadingLabel} />
                  <SkeletonCard lines={4} label={copy.loadingLabel} />
                </div>
              ) : (
                <>
                  {activeSection === "investigations" && (
                    <InvestigationsView
                      copy={copy.investigations}
                      subtitle={copy.subtitle}
                      investigations={investigations}
                      onCreate={handleCreateInvestigation}
                      onOpen={handleOpenInvestigation}
                      onDelete={handleDeleteInvestigation}
                    />
                  )}

                  {activeSection === "workspace" && (
                    <WorkspaceView
                      copy={copy.workspace}
                      locale={locale}
                      investigation={selectedInvestigation}
                      subjects={subjects}
                      accounts={accounts}
                      discoveredAccounts={
                        selectedInvestigation
                          ? (discoveredByInv[selectedInvestigation.id] ?? [])
                          : []
                      }
                      jobStatus={
                        selectedInvestigation
                          ? discoveryJobsByInv[selectedInvestigation.id]
                          : undefined
                      }
                      onAddSubject={handleAddSubject}
                      onAddAccount={handleAddAccount}
                      onStartDiscovery={
                        selectedInvestigation ? handleStartDiscovery : undefined
                      }
                      onPauseDiscovery={
                        selectedInvestigation ? handlePauseDiscovery : undefined
                      }
                      onResumeDiscovery={
                        selectedInvestigation
                          ? handleResumeDiscovery
                          : undefined
                      }
                      onCancelDiscovery={
                        selectedInvestigation
                          ? handleCancelDiscovery
                          : undefined
                      }
                      onCreateFollowupInvestigation={
                        selectedInvestigation
                          ? handleCreateFollowupInvestigation
                          : undefined
                      }
                    />
                  )}

                  {activeSection === "layers" && (
                    <LayersView
                      copy={copy.layers}
                      selectedInvestigation={selectedInvestigation}
                      accounts={accounts}
                    />
                  )}

                  {activeSection === "history" && (
                    <HistoryView
                      copy={copy.history}
                      locale={locale}
                      entries={
                        selectedInvestigation || inTauri
                          ? timelineEntries
                          : undefined
                      }
                      isSyntheticPreview={!inTauri && !selectedInvestigation}
                      currentInvestigation={selectedInvestigation}
                      investigations={investigations}
                      auditEvents={auditEvents}
                      onLoadHistoricalRecords={async (invId) => {
                        const [timeline, audits] = await Promise.all([
                          desktopApi.getInvestigationTimeline(invId),
                          desktopApi.listInvestigationAuditEvents(invId),
                        ]);
                        return { timeline, auditEvents: audits };
                      }}
                      onExportCompressed={
                        selectedInvestigation
                          ? () =>
                              desktopApi.exportInvestigationCompressed(
                                selectedInvestigation.id,
                              )
                          : undefined
                      }
                    />
                  )}

                  {activeSection === "storage" && (
                    <StorageView copy={copy.storage} />
                  )}

                  {activeSection === "settings" && (
                    <SettingsView
                      copy={copy.settings}
                      locale={locale}
                      switchLanguageLabel={copy.switchLanguageLabel}
                      themeId={themeId}
                      windowOpacity={windowOpacity}
                      textScale={textScale}
                      reducedMotion={reducedMotion}
                      onToggleLocale={toggleLocale}
                      onChangeTheme={setThemeId}
                      onChangeOpacity={setWindowOpacity}
                      onChangeTextScale={setTextScale}
                      onToggleReducedMotion={setReducedMotion}
                    />
                  )}
                </>
              )}
            </div>
          </main>
        </div>

        {/* Compact Status Footer */}
        <footer className="relative z-[var(--z-sticky)] flex flex-wrap items-center justify-between gap-[var(--space-3)] border-t border-[var(--sidebar-border)] bg-[var(--sidebar)] px-[var(--space-5)] py-[var(--space-2)] text-[var(--muted-foreground)]">
          <div className="type-metadata flex items-center gap-[var(--space-3)]">
            <span className="inline-flex items-center gap-[var(--space-2)]">
              <span
                className={cn(
                  "h-2 w-2 rounded-full",
                  health ? "bg-[var(--primary)]" : "bg-[var(--chart-4)]",
                )}
                aria-hidden="true"
              />
              <span>
                {copy.coreStatusLabel}:{" "}
                <strong className="font-medium text-[var(--foreground)]">
                  {health ? copy.statusReady : copy.statusBrowserFallback}
                </strong>
              </span>
            </span>

            {selectedInvestigation && (
              <span className="hidden sm:inline opacity-35">•</span>
            )}
            {selectedInvestigation && (
              <span
                dir="auto"
                className="hidden sm:inline text-[var(--chart-4)]"
              >
                {selectedInvestigation.title}
              </span>
            )}
          </div>

          <div className="type-metadata flex items-center gap-[var(--space-3)]">
            {!inTauri && (
              <span className="inline-flex items-center gap-[var(--space-1)] rounded-[var(--radius-full)] border border-[var(--warning)]/40 bg-[var(--warning)]/15 px-[var(--space-2)] py-0.5 text-[var(--warning)]">
                <Sparkles className="h-3 w-3" aria-hidden="true" />
                {copy.syntheticDemoBanner}
              </span>
            )}
            <Ltr className="font-mono-code opacity-80">
              v{health?.version ?? packageVersion}
              {health ? ` · DB v${health.dbSchemaVersion}` : ""}
            </Ltr>
          </div>
        </footer>
      </div>
    </MotionConfig>
  );
}

export default App;

import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Download,
  GitBranch,
  KeyRound,
  Layers,
  Users,
  Waypoints,
} from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import type { LocaleMessages } from "../../i18n/types";
import {
  desktopApi,
  type ConnectionPathDto,
  type PathVerificationStatusDto,
  type LayersDashboardDto,
  type RelationshipBucketsDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { cn } from "../../shared/ui/cn";
import { Input } from "../../shared/ui/Input";
import { formatFriendlyError } from "../../shared/validation/errorMessages";
import { CostConfirmModal, type CostConfirmDetails } from "./CostConfirmModal";
import { LayersGraph } from "./LayersGraph";
import { V2Badge, V2Empty, V2Header, V2Notice, V2Segmented } from "./V2Ui";
import type { V2Profile, V2SocialAccount } from "./v2Types";

interface V2LayersFlowViewProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  profile: V2Profile;
  targetAccount: V2SocialAccount;
  initialLoadSaved?: boolean;
  onBack: () => void;
  onSwitchProfile: () => void;
  onOpenApiSettings?: () => void;
}

type LayersSubStep = "configure" | "scanning" | "results";
type LayersTab = "graph" | "paths" | "buckets";

export function V2LayersFlowView({
  copy,
  locale,
  profile,
  targetAccount,
  initialLoadSaved = false,
  onBack,
  onSwitchProfile,
  onOpenApiSettings,
}: V2LayersFlowViewProps) {
  const isAr = locale === "ar";
  const [subStep, setSubStep] = useState<LayersSubStep>("configure");
  const [investigatorHandle, setInvestigatorHandle] = useState("");
  const [maxDepth, setMaxDepth] = useState<number>(2);
  const [activeTab, setActiveTab] = useState<LayersTab>("graph");
  const [dashboard, setDashboard] = useState<LayersDashboardDto | null>(null);
  const [buckets, setBuckets] = useState<RelationshipBucketsDto | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [reportNotice, setReportNotice] = useState<string | null>(null);
  const [costModalDetails, setCostModalDetails] =
    useState<CostConfirmDetails | null>(null);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  // The handle these results belong to, not whatever is typed right now.
  const [resultInvestigator, setResultInvestigator] = useState("");

  const handleLoadSavedResults = useCallback(async () => {
    setErrorMessage(null);
    setSavedNotice(null);
    const invId = profile.investigationId;
    if (!invId) {
      setSavedNotice(
        isAr
          ? "لا توجد نتائج LAYERS محفوظة لهذا الملف بعد — يمكنك تشغيل استكشاف جديد."
          : "No saved LAYERS results found for this profile yet — start a new expansion.",
      );
      return;
    }
    try {
      const dash = await desktopApi.layersGetDashboard(invId);
      const relBuckets = targetAccount.dbAccountId
        ? await desktopApi.layersListRelationshipBuckets(
            invId,
            targetAccount.dbAccountId,
          )
        : null;
      if (dash.totalDiscoveredAccounts > 0 || dash.totalRelationships > 0) {
        setDashboard(dash);
        setBuckets(relBuckets);
        setResultInvestigator("");
        setActiveTab(
          dash.directedPaths.length > 0 || dash.proximityPaths.length > 0
            ? "graph"
            : "buckets",
        );
        setSubStep("results");
      } else {
        setSavedNotice(
          isAr
            ? "لا توجد نتائج LAYERS محفوظة لهذا الملف بعد — يمكنك تشغيل استكشاف جديد."
            : "No saved LAYERS results found for this profile yet — start a new expansion.",
        );
      }
    } catch (err) {
      setErrorMessage(formatFriendlyError(err, locale));
    }
  }, [profile.investigationId, targetAccount.dbAccountId, isAr, locale]);

  useEffect(() => {
    if (initialLoadSaved) {
      void handleLoadSavedResults();
    }
  }, [initialLoadSaved, handleLoadSavedResults]);

  const cleanTarget = targetAccount.handle.replace(/^@+/, "");
  const cleanInvestigator = investigatorHandle.trim().replace(/^@+/, "");

  const handleRequestLiveLayers = async () => {
    const estimatedRequests = maxDepth * 4;
    const estimatedUsd = Number((estimatedRequests * 0.02).toFixed(3));
    const quota = await desktopApi.getApifyQuota().catch(() => null);
    setCostModalDetails({
      actionTitle: isAr
        ? `استكشاف الطبقات الحي (Layer ${maxDepth})`
        : `Live LAYERS Expansion (Layer ${maxDepth})`,
      targetHandle: cleanTarget,
      provider: "apify",
      estimatedRequests,
      estimatedUsd,
      remainingUsd: quota?.remainingUsd ?? null,
      reasonNote: isAr
        ? "تشغيل الاستكشاف الحي يستهلك طلبات مدفوعة حسب عمق الطبقات."
        : "Running live expansion consumes paid API requests based on layer depth.",
    });
  };

  const handleStartLiveLayers = async () => {
    setErrorMessage(null);
    setReportNotice(null);
    setSubStep("scanning");
    try {
      let invId = profile.investigationId;
      if (!invId) {
        const created = await desktopApi.createInvestigation(profile.name);
        invId = created.id;
      }

      let targetDbId = targetAccount.dbAccountId;
      if (!targetDbId) {
        const addedTarget = await desktopApi.addAccount({
          investigationId: invId,
          platform: targetAccount.platform,
          platformAccountId: targetAccount.platformAccountId ?? "",
          primaryHandle: cleanTarget,
          displayName: targetAccount.displayName ?? cleanTarget,
        });
        targetDbId = addedTarget.id;
      }

      let investigatorDbId: string | null = null;
      if (cleanInvestigator.length > 0) {
        const addedInv = await desktopApi.addAccount({
          investigationId: invId,
          platform: targetAccount.platform,
          platformAccountId: "",
          primaryHandle: cleanInvestigator,
          displayName: cleanInvestigator,
        });
        investigatorDbId = addedInv.id;
      }

      await desktopApi.layersInitializeInvestigation({
        investigationId: invId,
        targetAccountId: targetDbId,
        investigatorAccountId: investigatorDbId,
        maxTargetDepth: maxDepth,
        maxInvestigatorDepth: investigatorDbId ? maxDepth : 1,
        desiredPathCount: 5,
        stopOnFirstPath: false,
      });

      await desktopApi.layersRunLiveExpansion({
        investigationId: invId,
        platform: targetAccount.platform,
        maxExpansions: maxDepth * 4,
      });

      const [dash, relBuckets] = await Promise.all([
        desktopApi.layersGetDashboard(invId),
        desktopApi.layersListRelationshipBuckets(invId, targetDbId),
      ]);

      setDashboard(dash);
      setBuckets(relBuckets);
      setResultInvestigator(cleanInvestigator);
      setActiveTab(investigatorDbId ? "graph" : "buckets");
      setSubStep("results");
    } catch (err) {
      setErrorMessage(formatFriendlyError(err, locale));
      setSubStep("configure");
    }
  };

  const handleExportReport = async (format: "json" | "html" | "pdf") => {
    if (!dashboard) return;
    try {
      const artifact = await desktopApi.layersGenerateReport(
        dashboard.investigationId,
        format,
      );
      setReportNotice(`${copy.layers.reportSavedPrefix} ${artifact.fileName}`);
    } catch (err) {
      setErrorMessage(formatFriendlyError(err, locale));
    }
  };

  const allPaths: ConnectionPathDto[] = useMemo(() => {
    if (!dashboard) return [];
    return [...dashboard.directedPaths, ...dashboard.proximityPaths];
  }, [dashboard]);

  // TODO(C4): the dashboard only carries account ids. Once the functional plan
  // adds handles to it, read them here and drop the id fallback.
  const labelFor = useMemo(() => {
    const handles = new Map<string, string>();
    for (const list of [
      buckets?.following,
      buckets?.followers,
      buckets?.mutual,
    ])
      for (const item of list ?? []) handles.set(item.accountId, item.handle);
    for (const identity of dashboard?.identities ?? []) {
      if (identity.role === "target")
        handles.set(identity.accountId, cleanTarget);
      else if (resultInvestigator)
        handles.set(identity.accountId, resultInvestigator);
    }
    return (id: string) => {
      const handle = handles.get(id);
      return handle ? `@${handle}` : `#${id.slice(0, 8)}`;
    };
  }, [buckets, dashboard, cleanTarget, resultInvestigator]);

  const pathStatus: Record<PathVerificationStatusDto, string> = {
    verified_current: copy.layers.pathVerified,
    stale_evidence: copy.layers.pathStale,
    partial_evidence: copy.layers.pathPartial,
  };

  const depthHint = (depth: number) => {
    if (depth === 1) return isAr ? "اتصال مباشر" : "Direct contacts";
    if (isAr) return depth === 2 ? "حتى مستويين" : `حتى ${depth} مستويات`;
    return `Up to ${depth} steps away`;
  };

  return (
    <div
      className="flex h-full w-full flex-col gap-5 overflow-y-auto p-6"
      data-testid="v2-layers-flow"
    >
      <V2Header
        copy={copy}
        title={copy.layers.heading}
        subtitle={<Ltr>@{cleanTarget}</Ltr>}
        profile={profile}
        onBack={subStep === "results" ? () => setSubStep("configure") : onBack}
        onExit={onSwitchProfile}
      />

      {errorMessage && (
        <V2Notice
          tone="danger"
          actions={
            onOpenApiSettings && (
              <Button
                size="sm"
                onClick={onOpenApiSettings}
                leftIcon={<KeyRound className="h-4 w-4" aria-hidden="true" />}
              >
                {isAr ? "إعداد مفاتيح API" : "Configure API Keys"}
              </Button>
            )
          }
        >
          {errorMessage}
        </V2Notice>
      )}

      {subStep === "configure" && (
        <div className="v2-card flex flex-col gap-7 rounded-2xl p-7">
          <div className="grid items-stretch gap-4 md:grid-cols-[1fr_auto_1fr]">
            <div className="v2-tint flex flex-col justify-center gap-1 rounded-xl p-5">
              <span className="text-xs font-medium text-ice">
                {copy.layers.targetAccountLabel}
              </span>
              <span className="font-display truncate text-xl font-semibold text-foreground">
                <Ltr>@{cleanTarget}</Ltr>
              </span>
              <span className="text-xs capitalize text-muted-foreground">
                {targetAccount.platform}
              </span>
            </div>

            <Waypoints
              className="hidden h-6 w-6 self-center text-muted-foreground md:block"
              aria-hidden="true"
            />

            <div className="v2-inset flex flex-col justify-center p-5">
              <Input
                id="v2-layers-investigator"
                size="lg"
                dir="ltr"
                label={copy.layers.investigatorAccountLabel}
                hint={
                  isAr
                    ? "اختياري. اتركه فارغاً لاستكشاف الهدف فقط."
                    : "Optional. Leave empty to explore the target only."
                }
                value={investigatorHandle}
                onChange={(e) => setInvestigatorHandle(e.target.value)}
                placeholder="@username"
                className="font-mono-code"
              />
            </div>
          </div>

          <div
            role="group"
            aria-labelledby="v2-layers-depth"
            className="flex flex-col gap-3"
          >
            <h3
              id="v2-layers-depth"
              className="flex items-center gap-2 text-sm font-semibold text-foreground"
            >
              <Layers className="h-4 w-4 text-ice" aria-hidden="true" />
              {isAr ? "إلى أي عمق نستكشف؟" : "How deep should we explore?"}
            </h3>
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {[1, 2, 3, 4].map((depth) => (
                <button
                  key={depth}
                  type="button"
                  aria-pressed={maxDepth === depth}
                  onClick={() => setMaxDepth(depth)}
                  className={cn(
                    "flex cursor-pointer flex-col items-start gap-0.5 rounded-xl px-4 py-3.5 text-start",
                    maxDepth === depth ? "v2-tint" : "v2-choice",
                  )}
                >
                  <span className="text-base font-semibold text-foreground">
                    <Ltr>Layer {depth}</Ltr>
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {depthHint(depth)}
                  </span>
                </button>
              ))}
            </div>
          </div>

          {savedNotice && <V2Notice>{savedNotice}</V2Notice>}

          <div className="flex flex-wrap items-center justify-end gap-3">
            <Button size="lg" onClick={() => void handleLoadSavedResults()}>
              {isAr ? "عرض النتائج المحفوظة ($0)" : "View Saved Results ($0)"}
            </Button>
            <Button
              size="lg"
              variant="primary"
              className="px-8"
              onClick={() => void handleRequestLiveLayers()}
            >
              {isAr ? "بدء الاستكشاف الحي" : "Start Live Expansion"}
            </Button>
          </div>
        </div>
      )}

      {subStep === "scanning" && (
        <div className="v2-card flex flex-1 rounded-2xl">
          <V2Empty
            busy
            icon={<GitBranch />}
            title={
              isAr
                ? "جارٍ جلب البيانات الحية وبناء الشبكة"
                : "Fetching live relationships and building the network"
            }
            hint={
              isAr
                ? "المدة تعتمد على العمق وعدد الحسابات."
                : "How long this takes depends on the depth and account sizes."
            }
          />
        </div>
      )}

      {subStep === "results" && dashboard && (
        <>
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-3">
            <V2Segmented
              label={copy.layers.heading}
              value={activeTab}
              onChange={setActiveTab}
              options={[
                {
                  id: "graph",
                  label: `${copy.layers.viewGraphTab} (${dashboard.totalDiscoveredAccounts})`,
                },
                {
                  id: "paths",
                  label: `${copy.layers.pathsTab} (${allPaths.length})`,
                },
                { id: "buckets", label: copy.layers.bucketsTab },
              ]}
            />
            <div
              role="group"
              aria-label={copy.layers.exportReportHeading}
              className="flex items-center gap-2"
            >
              {(["json", "html", "pdf"] as const).map((fmt) => (
                <Button
                  key={fmt}
                  size="sm"
                  className="uppercase"
                  onClick={() => void handleExportReport(fmt)}
                  leftIcon={
                    <Download className="h-3.5 w-3.5" aria-hidden="true" />
                  }
                >
                  {fmt}
                </Button>
              ))}
            </div>
          </div>

          {reportNotice && <V2Notice>{reportNotice}</V2Notice>}

          {activeTab === "graph" && (
            <div className="v2-card flex min-h-96 flex-1 flex-col rounded-2xl p-5">
              <LayersGraph
                copy={copy}
                dashboard={dashboard}
                labelFor={labelFor}
              />
            </div>
          )}

          {activeTab === "paths" && (
            <div className="v2-card flex min-h-64 flex-1 flex-col gap-3 overflow-y-auto rounded-2xl p-5">
              {allPaths.length === 0 ? (
                <V2Empty
                  icon={<Waypoints />}
                  title={copy.layers.noPathsYet}
                  hint={
                    isAr
                      ? "جرّب عمقاً أكبر أو أضف حساب المحقق."
                      : "Try a deeper layer or add an investigator account."
                  }
                />
              ) : (
                allPaths.map((p) => (
                  <div
                    key={p.id}
                    className="v2-inset flex flex-wrap items-center justify-between gap-3 px-4 py-3.5"
                  >
                    <ol
                      dir="ltr"
                      className="font-mono-code flex flex-wrap items-center gap-2 text-xs text-foreground"
                    >
                      {p.nodes.map((id, i) => (
                        <li
                          key={`${p.id}-${id}`}
                          className="flex items-center gap-2"
                        >
                          {i > 0 && (
                            <span className="text-ice" aria-hidden="true">
                              {p.pathKind === "directed" ? "→" : "↔"}
                            </span>
                          )}
                          <span className="rounded-full bg-fill px-3 py-1">
                            {labelFor(id)}
                          </span>
                        </li>
                      ))}
                    </ol>
                    <div className="flex items-center gap-2">
                      <V2Badge>
                        {copy.layers.pathSteps} <Ltr>{p.hopCount}</Ltr>
                      </V2Badge>
                      <V2Badge
                        tone={
                          p.verificationStatus === "verified_current"
                            ? "accent"
                            : "warn"
                        }
                      >
                        {pathStatus[p.verificationStatus]}
                      </V2Badge>
                    </div>
                  </div>
                ))
              )}
            </div>
          )}

          {activeTab === "buckets" && (
            <div className="grid min-h-64 flex-1 grid-cols-1 gap-4 md:grid-cols-3">
              {(
                [
                  ["filterFollowing", buckets?.following],
                  ["filterFollowers", buckets?.followers],
                  ["filterMutual", buckets?.mutual],
                ] as const
              ).map(([key, items = []]) => (
                <section
                  key={key}
                  className="v2-card flex min-h-0 flex-col rounded-2xl"
                >
                  <h3 className="flex items-center justify-between px-5 pt-4 pb-2 text-sm font-semibold text-foreground">
                    {copy.v2Flow[key]}
                    <V2Badge
                      tone={key === "filterMutual" ? "accent" : "neutral"}
                    >
                      {items.length}
                    </V2Badge>
                  </h3>
                  {items.length === 0 ? (
                    <V2Empty
                      icon={<Users />}
                      title={isAr ? "لا توجد حسابات" : "No accounts"}
                    />
                  ) : (
                    <ul className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-2">
                      {items.map((item) => (
                        <li
                          key={item.accountId}
                          className="rounded-md px-3 py-2 text-xs transition-colors hover:bg-fill"
                        >
                          <div className="font-mono-code font-medium text-foreground">
                            <Ltr>@{item.handle}</Ltr>
                          </div>
                          {item.displayName && (
                            <div className="truncate text-2xs text-muted-foreground">
                              <bdi>{item.displayName}</bdi>
                            </div>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              ))}
            </div>
          )}
        </>
      )}

      <CostConfirmModal
        open={costModalDetails !== null}
        locale={locale}
        details={costModalDetails}
        onCancel={() => setCostModalDetails(null)}
        onConfirm={() => {
          setCostModalDetails(null);
          void handleStartLiveLayers();
        }}
      />
    </div>
  );
}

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

type LayersSubStep = "account" | "depth" | "scanning" | "results";

/** Apify returns up to 25 followers + 25 following per account. */
const USD_PER_ACCOUNT = 0.1;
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
  const [subStep, setSubStep] = useState<LayersSubStep>("account");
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
  const [stopNotice, setStopNotice] = useState<string | null>(null);

  const handleLoadSavedResults = useCallback(async () => {
    setErrorMessage(null);
    setSavedNotice(null);
    const invId = profile.investigationId;
    if (!invId) {
      setSavedNotice(
        isAr ? "لا توجد نتائج سابقة بعد." : "No previous results yet.",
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
        setStopNotice(null);
        setActiveTab(
          dash.directedPaths.length > 0 || dash.proximityPaths.length > 0
            ? "graph"
            : "buckets",
        );
        setSubStep("results");
      } else {
        setSavedNotice(
          isAr ? "لا توجد نتائج سابقة بعد." : "No previous results yet.",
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

  // One level only searches the two accounts themselves; deeper levels also
  // search the accounts found, capped per run.
  const accountsToCheck =
    maxDepth === 1 ? (cleanInvestigator ? 2 : 1) : maxDepth * 4;

  const handleRequestLiveLayers = async () => {
    const quota = await desktopApi.getApifyQuota().catch(() => null);
    setCostModalDetails({
      actionTitle: isAr ? "بحث جديد" : "New search",
      targetHandle: cleanTarget,
      provider: "apify",
      estimatedRequests: accountsToCheck,
      estimatedUsd: Number((accountsToCheck * USD_PER_ACCOUNT).toFixed(2)),
      remainingUsd: quota?.remainingUsd ?? null,
      reasonNote: isAr
        ? "هذا أقصى تقدير. الحسابات اللي بحثناها قبل ما تنحسب مرة ثانية."
        : "This is the maximum. Accounts searched before are not charged again.",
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

      const run = await desktopApi.layersRunLiveExpansion({
        investigationId: invId,
        platform: targetAccount.platform,
        maxExpansions: accountsToCheck,
      });

      const [dash, relBuckets] = await Promise.all([
        desktopApi.layersGetDashboard(invId),
        desktopApi.layersListRelationshipBuckets(invId, targetDbId),
      ]);

      setDashboard(dash);
      setBuckets(relBuckets);
      setStopNotice(stopMessage(run.stopReason, isAr));
      setActiveTab(investigatorDbId ? "graph" : "buckets");
      setSubStep("results");
    } catch (err) {
      setErrorMessage(formatFriendlyError(err, locale));
      setSubStep("depth");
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

  const labelFor = useCallback(
    (id: string) => {
      const handle = dashboard?.handles?.[id];
      return handle ? `@${handle}` : `#${id.slice(0, 8)}`;
    },
    [dashboard],
  );

  const pathStatus: Record<PathVerificationStatusDto, string> = {
    verified_current: copy.layers.pathVerified,
    stale_evidence: copy.layers.pathStale,
    partial_evidence: copy.layers.pathPartial,
  };

  const depthHint = (depth: number) => {
    if (depth === 1) return isAr ? "المقربين مباشرة" : "Direct contacts";
    if (depth === 2) return isAr ? "وأصحابهم" : "And their contacts";
    return isAr ? "أوسع، وأغلى" : "Wider, costs more";
  };

  const steps = isAr
    ? ["الحسابات", "مدى البحث", "النتائج"]
    : ["Accounts", "Depth", "Results"];
  const stepIndex = subStep === "account" ? 0 : subStep === "results" ? 2 : 1;
  const goBack =
    subStep === "results"
      ? () => setSubStep("depth")
      : subStep === "depth"
        ? () => setSubStep("account")
        : onBack;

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
        onBack={subStep === "scanning" ? undefined : goBack}
        onExit={onSwitchProfile}
      />

      <ol className="flex items-center justify-center gap-6 text-xs">
        {steps.map((label, i) => (
          <li
            key={label}
            aria-current={i === stepIndex ? "step" : undefined}
            className={cn(
              "flex items-center gap-2",
              i === stepIndex
                ? "font-semibold text-foreground"
                : "text-muted-foreground",
            )}
          >
            <span
              className={cn(
                "flex h-6 w-6 items-center justify-center rounded-full",
                i <= stepIndex ? "v2-tint text-ice" : "bg-fill",
              )}
            >
              {i + 1}
            </span>
            {label}
          </li>
        ))}
      </ol>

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
                {isAr ? "إعدادات المفتاح" : "Key settings"}
              </Button>
            )
          }
        >
          {errorMessage}
        </V2Notice>
      )}

      {subStep === "account" && (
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
                    ? "اختياري. اتركه فاضي لو تبي الحساب المطلوب بس."
                    : "Optional. Leave empty to check the target only."
                }
                value={investigatorHandle}
                onChange={(e) => setInvestigatorHandle(e.target.value)}
                placeholder="@username"
                className="font-mono-code"
              />
            </div>
          </div>

          {savedNotice && <V2Notice>{savedNotice}</V2Notice>}

          <div className="flex flex-wrap items-center justify-between gap-3">
            <Button size="lg" onClick={() => void handleLoadSavedResults()}>
              {isAr ? "آخر النتائج (مجاناً)" : "Last results (free)"}
            </Button>
            <Button
              size="lg"
              variant="primary"
              className="px-8"
              onClick={() => setSubStep("depth")}
            >
              {copy.v2Flow.nextButton}
            </Button>
          </div>
        </div>
      )}

      {subStep === "depth" && (
        <div className="v2-card flex flex-col gap-7 rounded-2xl p-7">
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
              {isAr ? "إلى وين نوصل؟" : "How far should we look?"}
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
                    {isAr ? `المستوى ${depth}` : `Level ${depth}`}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {depthHint(depth)}
                  </span>
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <Button size="lg" onClick={() => setSubStep("account")}>
              {copy.v2Flow.backButton}
            </Button>
            <Button
              size="lg"
              variant="primary"
              className="px-8"
              onClick={() => void handleRequestLiveLayers()}
            >
              {isAr ? "ابدأ البحث" : "Start search"}
            </Button>
          </div>
        </div>
      )}

      {subStep === "scanning" && (
        <div className="v2-card flex flex-1 flex-col rounded-2xl">
          <V2Empty
            busy
            icon={<GitBranch />}
            title={isAr ? "نبحث الحين…" : "Searching…"}
            hint={isAr ? "ممكن تاخذ دقايق." : "This can take a few minutes."}
          />
          <Button
            className="m-4 self-center"
            onClick={() => void desktopApi.layersCancel()}
          >
            {isAr ? "إيقاف" : "Stop"}
          </Button>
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

          {stopNotice && <V2Notice tone="warn">{stopNotice}</V2Notice>}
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
                      ? "وسّع البحث أو أضف حسابك."
                      : "Look further or add your account."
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
            <p className="text-2xs text-muted-foreground">
              {isAr
                ? "القوائم الكبيرة ممكن تكون ناقصة."
                : "Large lists may be partial."}
            </p>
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

function stopMessage(reason: string, isAr: boolean): string | null {
  const messages: Record<string, [string, string]> = {
    RateLimited: [
      "الخدمة طلبت نهدّي. وقفنا البحث، جرّب بعد شوي.",
      "The service asked us to slow down. Try again later.",
    ],
    NotAuthorized: [
      "المفتاح مرفوض. تأكد منه في الإعدادات.",
      "Your key was rejected. Check it in settings.",
    ],
    Cancelled: ["وقّفت البحث. هذا اللي لقيناه.", "Stopped. Partial results."],
  };
  return messages[reason]?.[isAr ? 0 : 1] ?? null;
}

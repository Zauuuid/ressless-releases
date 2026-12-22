import { useEffect, useState } from "react";
import {
  Activity,
  CheckCircle2,
  ImageOff,
  KeyRound,
  Loader2,
  Lock,
  RefreshCw,
  ShieldCheck,
  TriangleAlert,
  Users,
} from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { formatLocalizedDate } from "../../i18n";
import type { LocaleMessages } from "../../i18n/types";
import {
  desktopApi,
  type AccountMonitorDto,
  type MonitorDiffDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { cn } from "../../shared/ui/cn";
import { formatFriendlyError } from "../../shared/validation/errorMessages";
import { CostConfirmModal, type CostConfirmDetails } from "./CostConfirmModal";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import {
  V2Badge,
  V2Empty,
  V2Header,
  V2Notice,
  V2Progress,
  V2Segmented,
  V2Stat,
  V2Switch,
} from "./V2Ui";
import { pickProfileAvatarUrl } from "./v2Data";
import type { V2PersonalSnapshot, V2Profile } from "./v2Types";

type MonitorRangeKey = "5-15" | "15-25" | "30-60" | "60-120";

const MONITOR_RANGES: { key: MonitorRangeKey; min: number; max: number }[] = [
  { key: "5-15", min: 5, max: 15 },
  { key: "15-25", min: 15, max: 25 },
  { key: "30-60", min: 30, max: 60 },
  { key: "60-120", min: 60, max: 120 },
];

export function pickRandomMonitorMinutes(rangeKey: MonitorRangeKey): number {
  const found =
    MONITOR_RANGES.find((r) => r.key === rangeKey) ?? MONITOR_RANGES[1];
  return Math.floor(Math.random() * (found.max - found.min + 1)) + found.min;
}

function rangeFromUpperMinutes(minutes: number): MonitorRangeKey {
  if (minutes <= 15) return "5-15";
  if (minutes <= 25) return "15-25";
  if (minutes <= 60) return "30-60";
  return "60-120";
}

interface PersonalPreviewViewProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  profile: V2Profile;
  snapshot: V2PersonalSnapshot;
  investigationId?: string | null;
  accountId?: string | null;
  isLoading: boolean;
  isFetchingRelations?: boolean;
  onFetchRelationships?: () => void;
  onFetchFullProfilePaid?: () => void;
  onSwitchProfile: () => void;
  onOpenApiSettings?: () => void;
  onNext: () => void;
}

export function PersonalPreviewView({
  copy,
  locale,
  profile,
  snapshot,
  investigationId = null,
  accountId = null,
  isLoading,
  isFetchingRelations = false,
  onFetchRelationships,
  onFetchFullProfilePaid,
  onSwitchProfile,
  onOpenApiSettings,
  onNext,
}: PersonalPreviewViewProps) {
  const isAr = locale === "ar";
  const busy = isLoading || isFetchingRelations;
  const profileAvatar =
    profile.avatarUrl ?? pickProfileAvatarUrl(profile.accounts);

  const [costModalDetails, setCostModalDetails] =
    useState<CostConfirmDetails | null>(null);

  // Free ($0) Account Monitor state with randomized jitter intervals
  const [monitor, setMonitor] = useState<AccountMonitorDto | null>(null);
  const [monitorEnabled, setMonitorEnabled] = useState<boolean>(false);
  const [rangeKey, setRangeKey] = useState<MonitorRangeKey>("15-25");
  const [nextDelayMin, setNextDelayMin] = useState<number>(() =>
    pickRandomMonitorMinutes("15-25"),
  );
  const [checkingMonitor, setCheckingMonitor] = useState<boolean>(false);
  const [monitorError, setMonitorError] = useState<string | null>(null);
  const [lastCheckedAt, setLastCheckedAt] = useState<string | null>(null);
  const [lastDiff, setLastDiff] = useState<MonitorDiffDto | null>(null);

  useEffect(() => {
    let active = true;
    if (!investigationId) return;
    void desktopApi
      .listAccountMonitors(investigationId)
      .then((list) => {
        if (!active) return;
        const found = list.find(
          (m) =>
            (accountId && m.accountId === accountId) ||
            (m.platform === snapshot.platform &&
              m.handle.toLowerCase() === snapshot.handle.toLowerCase()),
        );
        if (found) {
          setMonitor(found);
          setMonitorEnabled(found.enabled);
          const restoredRange = rangeFromUpperMinutes(found.intervalMinutes);
          setRangeKey(restoredRange);
          setNextDelayMin(pickRandomMonitorMinutes(restoredRange));
          setLastCheckedAt(found.lastCheckedAt);
          setLastDiff(found.lastDiff);
        }
      })
      .catch(() => {
        // Ignore in demo/browser fallback
      });
    return () => {
      active = false;
    };
  }, [investigationId, accountId, snapshot.platform, snapshot.handle]);

  const [pendingPaidProfile, setPendingPaidProfile] = useState(false);

  const handleRequestFullProfilePaid = () => {
    if (!onFetchFullProfilePaid) return;
    setPendingPaidProfile(true);
    setCostModalDetails({
      actionTitle: isAr
        ? "جلب البروفايل الكامل عبر Apify"
        : "Fetch Full Profile via Apify",
      targetHandle: snapshot.handle,
      provider: "apify",
      estimatedRequests: 1,
      estimatedUsd: 0.003,
      remainingUsd: null,
      reasonNote: isAr
        ? "الوضع المجاني ($0) أرجع بيانات جزئية فقط. المتابعة تستخدم رصيد Apify المدفوع لجلب الصورة والبايو والإحصائيات والمنشورات."
        : "Free Guest ($0) returned partial data. Confirm to fetch full avatar, bio, stats, and recent posts via paid Apify.",
    });
    void desktopApi
      .getApifyQuota()
      .then((quota) => {
        setCostModalDetails((prev) =>
          prev ? { ...prev, remainingUsd: quota.remainingUsd } : prev,
        );
      })
      .catch(() => {});
  };

  const handleRequestLayer1Fetch = () => {
    if (!onFetchRelationships) return;
    setPendingPaidProfile(false);
    setCostModalDetails({
      actionTitle: isAr
        ? "سحب المتابعين والمتابَعين (Layer 1 • 25 عنصر)"
        : "Fetch Followers & Following (Layer 1 • 25 items)",
      targetHandle: snapshot.handle,
      provider: "apify",
      estimatedRequests: 1,
      estimatedUsd: 0.05,
      remainingUsd: null,
      reasonNote: isAr
        ? "جلب علاقات المتابعة يستخدم رصيد Apify المدفوع (~$0.05 لكل 25 عنصر)."
        : "Fetching relationship lists consumes paid Apify credits (~$0.05 per 25 items).",
    });
    void desktopApi
      .getApifyQuota()
      .then((quota) => {
        setCostModalDetails((prev) =>
          prev ? { ...prev, remainingUsd: quota.remainingUsd } : prev,
        );
      })
      .catch(() => {});
  };

  const handleToggleMonitor = async (
    nextEnabled: boolean,
    nextRange: MonitorRangeKey = rangeKey,
  ) => {
    setMonitorEnabled(nextEnabled);
    setRangeKey(nextRange);
    setNextDelayMin(pickRandomMonitorMinutes(nextRange));
    setMonitorError(null);

    if (!investigationId || !accountId) {
      return;
    }
    const maxMins = MONITOR_RANGES.find((r) => r.key === nextRange)?.max ?? 25;
    try {
      const upserted = await desktopApi.upsertAccountMonitor({
        investigationId,
        accountId,
        platform: snapshot.platform,
        handle: snapshot.handle,
        intervalMinutes: maxMins,
        enabled: nextEnabled,
      });
      setMonitor(upserted);
    } catch (err) {
      setMonitorError(formatFriendlyError(err, locale));
    }
  };

  const handleRunMonitorCheckNow = async () => {
    setCheckingMonitor(true);
    setMonitorError(null);
    const maxMins = MONITOR_RANGES.find((r) => r.key === rangeKey)?.max ?? 25;
    try {
      if (investigationId && accountId) {
        const upserted = await desktopApi.upsertAccountMonitor({
          investigationId,
          accountId,
          platform: snapshot.platform,
          handle: snapshot.handle,
          intervalMinutes: maxMins,
          enabled: monitorEnabled,
        });
        setMonitor(upserted);
        const res = await desktopApi.runMonitorCheckNow(upserted.id);
        setMonitor(res.monitor);
        setLastCheckedAt(res.checkedAt);
        setLastDiff(res.diff);
      } else {
        const res = await desktopApi.runMonitorCheckNow(
          monitor?.id ?? `demo-mon-${snapshot.accountId}`,
        );
        setLastCheckedAt(res.checkedAt);
        setLastDiff(res.diff);
      }
      setNextDelayMin(pickRandomMonitorMinutes(rangeKey));
    } catch (err) {
      setMonitorError(formatFriendlyError(err, locale));
    } finally {
      setCheckingMonitor(false);
    }
  };

  useEffect(() => {
    if (!monitorEnabled) return;
    const timer = window.setTimeout(() => {
      void handleRunMonitorCheckNow();
    }, nextDelayMin * 60_000);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [monitorEnabled, nextDelayMin, rangeKey]);

  const stats = [
    {
      label:
        snapshot.platform === "tiktok"
          ? isAr
            ? "فيديو"
            : "Videos"
          : copy.v2Flow.postsLabel,
      value: snapshot.postsCount,
    },
    { label: copy.v2Flow.followersLabel, value: snapshot.followersCount },
    { label: copy.v2Flow.followingLabel, value: snapshot.followingCount },
    { label: isAr ? "إعجاب" : "Likes", value: snapshot.likesCount },
    { label: isAr ? "ريبوست" : "Reposts", value: snapshot.repostsCount },
  ];

  const status = busy
    ? { icon: Loader2, text: copy.v2Flow.collectingData, tone: "text-ice" }
    : snapshot.errorMessage
      ? {
          icon: TriangleAlert,
          text: copy.v2Flow.collectionFailed,
          tone: "text-danger",
        }
      : snapshot.isPartial
        ? {
            icon: TriangleAlert,
            text: copy.v2Flow.collectionPartial,
            tone: "text-warn",
          }
        : {
            icon: CheckCircle2,
            text: copy.v2Flow.collectionComplete,
            tone: "text-ice",
          };
  const StatusIcon = status.icon;

  const signed = (n: number) => (n > 0 ? `+${n}` : String(n));
  const changes = lastDiff
    ? [
        lastDiff.biographyChanged && (isAr ? "تغيّر الوصف" : "Bio Changed"),
        lastDiff.avatarChanged && (isAr ? "تغيّرت الصورة" : "Avatar Changed"),
        lastDiff.followersDelta !== 0 && (
          <>
            {isAr ? "المتابعون:" : "Followers:"}{" "}
            <Ltr>{signed(lastDiff.followersDelta)}</Ltr>
          </>
        ),
        lastDiff.followingDelta !== 0 && (
          <>
            {isAr ? "المتابَعون:" : "Following:"}{" "}
            <Ltr>{signed(lastDiff.followingDelta)}</Ltr>
          </>
        ),
      ].filter(Boolean)
    : [];

  return (
    <div
      className="flex h-full w-full flex-col gap-4 p-6"
      data-testid="v2-personal-preview"
    >
      <V2Header
        copy={copy}
        title={copy.v2Flow.previewTitle}
        subtitle={profile.name}
        profile={profile}
        onExit={onSwitchProfile}
      />

      <div className="-mx-2 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-2 pb-2">
        {(snapshot.errorMessage || snapshot.isPartial) && (
          <V2Notice
            tone="warn"
            actions={
              <>
                {onFetchFullProfilePaid && (
                  <Button
                    size="sm"
                    variant="primary"
                    onClick={handleRequestFullProfilePaid}
                    disabled={isLoading}
                  >
                    {isAr
                      ? "جلب البروفايل الكامل (~$0.003)"
                      : "Fetch Full Profile (~$0.003)"}
                  </Button>
                )}
                {onOpenApiSettings && snapshot.errorMessage && (
                  <Button
                    size="sm"
                    onClick={onOpenApiSettings}
                    leftIcon={
                      <KeyRound className="h-4 w-4" aria-hidden="true" />
                    }
                  >
                    {isAr ? "إعداد مفاتيح API" : "Configure API Keys"}
                  </Button>
                )}
              </>
            }
          >
            {snapshot.errorMessage
              ? snapshot.errorMessage
              : isAr
                ? "الوضع المجاني ($0) جلب تعريفاً جزئياً فقط لهذا الحساب. يمكنك جلب البروفايل الكامل (الصورة والبايو والمتابعين والفيديوهات) عبر Apify."
                : "Free Public Guest ($0) returned partial metadata only. You can fetch the full profile (avatar, bio, counts & media) via Apify."}
          </V2Notice>
        )}

        <div className="grid shrink-0 gap-4 lg:grid-cols-[1fr_340px]">
          <section className="v2-card flex flex-col gap-5 rounded-2xl p-6">
            <div className="flex items-start gap-5">
              <V2ProfileAvatar
                avatarUrl={snapshot.avatarUrl ?? profileAvatar}
                initial={snapshot.avatarInitial}
                tint="var(--accent)"
                alt={snapshot.handle}
                sizeClass="h-32 w-32 rounded-xl"
                textClass="font-display text-5xl font-bold text-foreground"
              />
              <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-display truncate text-2xl font-semibold text-foreground">
                    <Ltr>@{snapshot.handle}</Ltr>
                  </span>
                  {snapshot.isVerified && (
                    <ShieldCheck
                      className="h-5 w-5 text-ring"
                      role="img"
                      aria-label={isAr ? "موثّق" : "Verified"}
                    />
                  )}
                  {snapshot.isPrivate && (
                    <Lock
                      className="h-4 w-4 text-warn"
                      role="img"
                      aria-label={isAr ? "حساب خاص" : "Private account"}
                    />
                  )}
                  <V2Badge tone="accent" className="capitalize">
                    {snapshot.platform}
                  </V2Badge>
                </div>
                {snapshot.displayName && (
                  <div className="text-sm font-medium text-foreground">
                    <bdi>{snapshot.displayName}</bdi>
                  </div>
                )}
                <p className="max-w-prose text-sm whitespace-pre-line text-muted-foreground">
                  {(snapshot.biography && <bdi>{snapshot.biography}</bdi>) ||
                    (isLoading
                      ? isAr
                        ? "جارٍ قراءة البروفايل..."
                        : "Loading profile..."
                      : isAr
                        ? "لا يوجد وصف (Bio)."
                        : "No biography.")}
                </p>
              </div>
            </div>

            <div className="grid grid-cols-[repeat(auto-fit,minmax(110px,1fr))] gap-3">
              {stats.map(
                (stat) =>
                  stat.value !== null && (
                    <V2Stat
                      key={stat.label}
                      label={stat.label}
                      value={
                        isLoading ? (
                          "…"
                        ) : (
                          <Ltr>{stat.value.toLocaleString("en-US")}</Ltr>
                        )
                      }
                    />
                  ),
              )}
            </div>

            {onFetchRelationships && (
              <div className="mt-auto flex flex-wrap items-center justify-between gap-3">
                <span className="text-xs text-muted-foreground">
                  {isAr ? "العلاقات المحفوظة:" : "Saved relationships:"}{" "}
                  <Ltr>{snapshot.relationships.length}</Ltr>
                </span>
                <Button
                  onClick={handleRequestLayer1Fetch}
                  disabled={isLoading}
                  loading={isFetchingRelations}
                  leftIcon={
                    <Users className="h-4 w-4 text-warn" aria-hidden="true" />
                  }
                >
                  {isFetchingRelations
                    ? isAr
                      ? "جارٍ جلب المتابعين..."
                      : "Fetching relationships..."
                    : isAr
                      ? "سحب المتابعين والمتابَعين (~$0.05)"
                      : "Fetch Followers & Following (~$0.05)"}
                </Button>
              </div>
            )}
          </section>

          <section
            className="v2-card flex flex-col gap-4 rounded-2xl p-6"
            data-testid="v2-free-monitor-panel"
          >
            <div className="flex items-start justify-between gap-3">
              <div>
                <h3 className="flex items-center gap-2 text-sm font-semibold text-foreground">
                  <Activity className="h-4 w-4 text-ring" aria-hidden="true" />
                  {isAr ? "مراقب الحساب" : "Account monitor"}
                </h3>
                <p className="mt-1 text-xs text-muted-foreground">
                  {isAr
                    ? "فحص دوري مجاني ($0) بدون API مدفوع."
                    : "Free ($0) periodic check, no paid API."}
                </p>
              </div>
              <V2Switch
                label={isAr ? "تفعيل المراقبة" : "Enable Monitor"}
                checked={monitorEnabled}
                onChange={() => void handleToggleMonitor(!monitorEnabled)}
              />
            </div>

            <div className="flex flex-col gap-2">
              <span className="text-xs text-muted-foreground">
                {isAr ? "الفاصل بين الفحوصات (دقيقة)" : "Check every (minutes)"}
              </span>
              <V2Segmented
                label={isAr ? "الفاصل بين الفحوصات" : "Check interval"}
                value={rangeKey}
                onChange={(key) =>
                  void handleToggleMonitor(monitorEnabled, key)
                }
                options={MONITOR_RANGES.map((rng) => ({
                  id: rng.key,
                  label: <Ltr>{rng.key}</Ltr>,
                }))}
                className="flex gap-1.5 [&>button]:px-1"
              />
            </div>

            {monitorEnabled && (
              <p className="text-xs text-ice">
                {isAr
                  ? `الفحص القادم خلال ${nextDelayMin} دقيقة`
                  : `Next check in ${nextDelayMin} min`}
              </p>
            )}

            {monitorError && <V2Notice tone="danger">{monitorError}</V2Notice>}

            <div className="mt-auto flex flex-col gap-3">
              {lastDiff && (
                <div className="flex flex-wrap gap-1.5">
                  {changes.length > 0 ? (
                    changes.map((change, i) => (
                      <V2Badge key={i} tone="accent">
                        {change}
                      </V2Badge>
                    ))
                  ) : (
                    <V2Badge>
                      {isAr ? "لا توجد تغييرات جديدة" : "No changes detected"}
                    </V2Badge>
                  )}
                </div>
              )}
              {lastCheckedAt && (
                <span className="text-2xs text-muted-foreground">
                  {isAr ? "آخر فحص:" : "Last checked:"}{" "}
                  {formatLocalizedDate(lastCheckedAt, locale)}
                </span>
              )}
              <Button
                onClick={() => void handleRunMonitorCheckNow()}
                disabled={checkingMonitor}
                leftIcon={
                  <RefreshCw
                    className={cn("h-4 w-4", checkingMonitor && "animate-spin")}
                    aria-hidden="true"
                  />
                }
              >
                {checkingMonitor
                  ? isAr
                    ? "جارٍ الفحص..."
                    : "Checking..."
                  : isAr
                    ? "فحص التغييرات الآن ($0)"
                    : "Check Changes Now ($0)"}
              </Button>
            </div>
          </section>
        </div>

        <section className="v2-card flex flex-1 flex-col gap-4 rounded-2xl p-6">
          <div>
            <h3 className="text-sm font-semibold text-foreground">
              {copy.v2Flow.recentMediaHeading}{" "}
              <span className="font-normal text-muted-foreground">
                (<Ltr>{snapshot.stories.length}</Ltr>)
              </span>
            </h3>
            <p className="mt-1 text-xs text-muted-foreground">
              {isAr
                ? "الستوريات الحية تتطلب تسجيل دخول أو مزود ستوريات مثل HikerAPI. المنشورات العامة تظهر هنا."
                : "Live Stories need a login or a story provider such as HikerAPI. Public posts appear here."}
            </p>
          </div>
          {snapshot.stories.length === 0 ? (
            <V2Empty
              className="p-2"
              busy={isLoading}
              icon={<ImageOff />}
              title={
                isLoading
                  ? isAr
                    ? "جارٍ فحص المنشورات والوسائط العامة"
                    : "Checking recent public posts and media"
                  : isAr
                    ? "لا توجد منشورات عامة في هذه اللقطة"
                    : "No public posts in this snapshot"
              }
            />
          ) : (
            <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
              {snapshot.stories.map((st) => (
                <figure
                  key={st.id}
                  className="v2-inset flex flex-col overflow-hidden"
                >
                  {st.thumbnailUrl || st.mediaUrl ? (
                    <img
                      src={st.thumbnailUrl ?? st.mediaUrl ?? ""}
                      alt=""
                      loading="lazy"
                      className="aspect-[4/5] w-full bg-inset object-cover"
                    />
                  ) : (
                    <div className="flex aspect-[4/5] items-center justify-center text-muted-foreground">
                      <ImageOff className="h-6 w-6" aria-hidden="true" />
                    </div>
                  )}
                  <figcaption className="flex items-center justify-between gap-2 px-3 py-2 text-2xs text-muted-foreground">
                    <span className="font-medium text-foreground">
                      {st.mediaType === "video"
                        ? isAr
                          ? "فيديو"
                          : "Video"
                        : isAr
                          ? "صورة"
                          : "Image"}
                    </span>
                    <span className="truncate">
                      {st.takenAt && formatLocalizedDate(st.takenAt, locale)}
                    </span>
                  </figcaption>
                </figure>
              ))}
            </div>
          )}
        </section>
      </div>

      <div className="v2-card flex shrink-0 flex-wrap items-center justify-between gap-4 rounded-xl py-2.5 ps-4 pe-2.5">
        <div role="status" className="flex min-w-60 flex-1 items-center gap-3">
          <StatusIcon
            className={cn(
              "h-5 w-5 shrink-0",
              status.tone,
              busy && "animate-spin",
            )}
            aria-hidden="true"
          />
          <span className="text-sm text-foreground">{status.text}</span>
          {busy && <V2Progress className="max-w-52" />}
        </div>
        <Button
          variant="primary"
          className="px-7"
          onClick={onNext}
          disabled={isLoading}
        >
          {copy.v2Flow.nextButton}
        </Button>
      </div>

      <CostConfirmModal
        open={costModalDetails !== null}
        locale={locale}
        details={costModalDetails}
        onCancel={() => {
          setCostModalDetails(null);
          setPendingPaidProfile(false);
        }}
        onConfirm={() => {
          const isProfileUpgrade = pendingPaidProfile;
          setCostModalDetails(null);
          setPendingPaidProfile(false);
          if (isProfileUpgrade) {
            onFetchFullProfilePaid?.();
          } else {
            onFetchRelationships?.();
          }
        }}
      />
    </div>
  );
}

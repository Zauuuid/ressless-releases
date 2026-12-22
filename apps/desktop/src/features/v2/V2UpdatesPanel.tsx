import { useCallback, useEffect, useState } from "react";
import { ChevronDown, Download, RefreshCw } from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { formatLocalizedDate } from "../../i18n";
import {
  desktopApi,
  type GithubReleaseDto,
  type UpdateProgressDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { MarkdownContent } from "../../shared/ui/MarkdownContent";
import { cn } from "../../shared/ui/cn";
import { formatFriendlyError } from "../../shared/validation/errorMessages";
import { V2Badge, V2Notice, V2Progress } from "./V2Ui";

const toMb = (bytes: number) => (bytes / (1024 * 1024)).toFixed(1);

interface V2UpdatesPanelProps {
  locale: SupportedLocale;
  appVersion: string;
  /** Checks for releases and listens to progress only while visible. */
  active: boolean;
}

export function V2UpdatesPanel({
  locale,
  appVersion,
  active,
}: V2UpdatesPanelProps) {
  const isAr = locale === "ar";
  // null until a check succeeds, so "up to date" is never claimed on a guess
  const [releases, setReleases] = useState<GithubReleaseDto[] | null>(null);
  const [checkingReleases, setCheckingReleases] = useState(false);
  const [installingTag, setInstallingTag] = useState<string | null>(null);
  const [showPreviousReleases, setShowPreviousReleases] = useState(false);
  const [updatesNotice, setUpdatesNotice] = useState<string | null>(null);
  const [updatesError, setUpdatesError] = useState<string | null>(null);
  const [updateProgress, setUpdateProgress] =
    useState<UpdateProgressDto | null>(null);

  const handleCheckReleases = useCallback(async () => {
    setCheckingReleases(true);
    setUpdatesError(null);
    setUpdatesNotice(null);
    try {
      const list = await desktopApi.checkGithubReleases(
        "Zauuuid/ressless-releases",
        appVersion,
      );
      setReleases(list);
      if (list.length === 0) {
        setUpdatesNotice(
          isAr
            ? "لم يتم العثور على إصدارات منشورة بعد."
            : "No published releases found yet.",
        );
      }
    } catch (err) {
      setUpdatesError(formatFriendlyError(err, locale));
    } finally {
      setCheckingReleases(false);
    }
  }, [appVersion, isAr, locale]);

  useEffect(() => {
    if (active) void handleCheckReleases();
  }, [active, handleCheckReleases]);

  useEffect(() => {
    if (!active) return;
    let unlisten: (() => void) | undefined;
    let listening = true;
    void desktopApi
      .onUpdateProgress((evt) => {
        if (listening) setUpdateProgress(evt);
      })
      .then((fn) => {
        if (listening) unlisten = fn;
        else fn();
      });
    return () => {
      listening = false;
      unlisten?.();
    };
  }, [active]);

  const handleInstallRelease = async (rel: GithubReleaseDto) => {
    if (!rel.installerUrl || !rel.installerName) return;
    setInstallingTag(rel.tagName);
    setUpdatesError(null);
    setUpdatesNotice(null);
    setUpdateProgress({
      stage: "downloading",
      tagName: rel.tagName,
      downloadedBytes: 0,
      totalBytes: rel.installerSizeBytes ?? null,
      percent: 0,
    });
    try {
      await desktopApi.downloadAndLaunchRelease(
        rel.installerUrl,
        rel.installerName,
        rel.expectedSha256 ?? null,
        rel.tagName,
      );
      setUpdatesNotice(
        isAr
          ? `تم تنزيل ${rel.tagName} والتحقق من سلامته. جارٍ التثبيت وإعادة التشغيل تلقائياً...`
          : `Downloaded and verified ${rel.tagName}. Installing and relaunching...`,
      );
    } catch (err) {
      setUpdateProgress(null);
      setUpdatesError(formatFriendlyError(err, locale));
    } finally {
      setInstallingTag(null);
    }
  };

  const newerReleases = (releases ?? []).filter(
    (r) => r.isNewer && !r.isCurrent && !r.prerelease,
  );
  const olderReleases = (releases ?? []).filter(
    (r) => !r.isNewer && !r.isCurrent,
  );
  const newest = newerReleases[0];

  const installButton = (rel: GithubReleaseDto, label: string, main = false) =>
    rel.installerUrl &&
    rel.installerName && (
      <Button
        variant={main ? "primary" : "secondary"}
        onClick={() => void handleInstallRelease(rel)}
        disabled={installingTag === rel.tagName}
        leftIcon={<Download className="h-4 w-4" aria-hidden="true" />}
      >
        {installingTag === rel.tagName
          ? isAr
            ? "جارٍ التنزيل..."
            : "Downloading..."
          : label}
      </Button>
    );

  const releaseCard = (rel: GithubReleaseDto) => (
    <article
      key={rel.tagName}
      className={cn(
        "flex flex-col gap-3 rounded-xl p-4",
        rel.isNewer ? "v2-tint" : "v2-inset",
      )}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          {rel.isNewer && (
            <V2Badge tone="accent">
              {isAr ? "تحديث جديد متاح" : "New Release"}
            </V2Badge>
          )}
          <Ltr className="font-mono-code text-sm font-medium text-foreground">
            {rel.isNewer ? `v${appVersion} → ${rel.tagName}` : rel.tagName}
          </Ltr>
          {rel.name && rel.name !== rel.tagName && (
            <span dir="auto" className="text-xs text-muted-foreground">
              {rel.name}
            </span>
          )}
        </div>
        {installButton(
          rel,
          rel.isNewer
            ? isAr
              ? "تحديث الآن"
              : "Update Now"
            : isAr
              ? "تثبيت هذا الإصدار"
              : "Install Version",
        )}
      </div>
      {rel.body && <MarkdownContent content={rel.body} />}
      <div className="flex flex-wrap items-center gap-3 border-t border-line pt-2.5 text-2xs text-muted-foreground">
        {rel.installerName && (
          <Ltr className="font-mono-code">{rel.installerName}</Ltr>
        )}
        {rel.installerSizeBytes != null && (
          <Ltr className="font-mono-code">
            {toMb(rel.installerSizeBytes)} MB
          </Ltr>
        )}
        {rel.publishedAt && (
          <span>{formatLocalizedDate(rel.publishedAt, locale)}</span>
        )}
      </div>
    </article>
  );

  const progressText = () => {
    switch (updateProgress?.stage) {
      case "verifying":
        return isAr ? "جارٍ التحقق من سلامة الملف..." : "Verifying the file...";
      case "installing":
      case "relaunching":
        return isAr
          ? "جارٍ التثبيت وإعادة تشغيل التطبيق..."
          : "Installing and relaunching RessLess...";
      default:
        return isAr ? "جارٍ تنزيل التحديث..." : "Downloading the update...";
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-lg font-semibold text-foreground">
            {isAr ? "التحديثات والإصدارات" : "Releases & Updates"}
          </h3>
          <div className="mt-1.5 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
            {isAr ? "الإصدار المثبت:" : "Installed:"}
            <V2Badge tone="accent">
              <Ltr className="font-mono-code">v{appVersion}</Ltr>
            </V2Badge>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {newest &&
            installButton(
              newest,
              isAr
                ? `تحديث للأحدث (${newest.tagName})`
                : `Update to Latest (${newest.tagName})`,
              true,
            )}
          <Button
            variant={newest ? "secondary" : "primary"}
            onClick={() => void handleCheckReleases()}
            disabled={checkingReleases}
            leftIcon={
              <RefreshCw
                className={cn("h-4 w-4", checkingReleases && "animate-spin")}
                aria-hidden="true"
              />
            }
          >
            {checkingReleases
              ? isAr
                ? "جارٍ الفحص..."
                : "Checking..."
              : isAr
                ? "فحص التحديثات"
                : "Check Updates"}
          </Button>
        </div>
      </div>

      {updateProgress && (
        <div
          className="v2-inset flex flex-col gap-2.5 p-4"
          data-testid="v2-inapp-update-progress"
        >
          <div className="flex items-center justify-between gap-2 text-xs font-medium text-foreground">
            <span role="status">{progressText()}</span>
            <Ltr className="font-mono-code text-ice">
              {updateProgress.percent}%
            </Ltr>
          </div>
          <V2Progress percent={updateProgress.percent} />
          {updateProgress.totalBytes && (
            <Ltr className="font-mono-code text-2xs text-muted-foreground">
              {toMb(updateProgress.downloadedBytes)} /{" "}
              {toMb(updateProgress.totalBytes)} MB
            </Ltr>
          )}
        </div>
      )}
      {updatesNotice && <V2Notice>{updatesNotice}</V2Notice>}
      {updatesError && <V2Notice tone="danger">{updatesError}</V2Notice>}

      {newerReleases.map(releaseCard)}
      {releases !== null &&
        releases.length > 0 &&
        !newest &&
        !checkingReleases &&
        !updatesError && (
          <V2Notice>
            {isAr
              ? "أنت على أحدث إصدار منشور. أي تحديث جديد سيظهر هنا."
              : "You are on the latest published release. New updates will appear here."}
          </V2Notice>
        )}

      {olderReleases.length > 0 && (
        <>
          <Button
            aria-expanded={showPreviousReleases}
            onClick={() => setShowPreviousReleases((prev) => !prev)}
            className="justify-between"
            rightIcon={
              <ChevronDown
                className={cn(
                  "h-4 w-4 transition-transform",
                  showPreviousReleases && "rotate-180",
                )}
                aria-hidden="true"
              />
            }
          >
            {isAr
              ? `الإصدارات السابقة (${olderReleases.length})`
              : `Previous Versions (${olderReleases.length})`}
          </Button>
          {showPreviousReleases && olderReleases.map(releaseCard)}
        </>
      )}
    </div>
  );
}

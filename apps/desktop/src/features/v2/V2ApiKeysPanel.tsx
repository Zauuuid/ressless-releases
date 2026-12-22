import { useCallback, useEffect, useState } from "react";
import { CheckCircle2, RefreshCw, Trash2 } from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { formatLocalizedDate } from "../../i18n";
import {
  desktopApi,
  type ApifyQuotaSnapshotDto,
  type ProviderApiKeyStatusDto,
  type ProviderUsageSummaryDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Input } from "../../shared/ui/Input";
import { cn } from "../../shared/ui/cn";
import { formatFriendlyError } from "../../shared/validation/errorMessages";
import { validateApiKey } from "../../shared/validation/inputValidation";
import { V2Badge, V2Notice, V2Progress, V2Stat, V2Switch } from "./V2Ui";

type Provider = "apify" | "hikerapi" | "lamatok";

const PROVIDERS: {
  id: Provider;
  statusKey: keyof ProviderApiKeyStatusDto;
  title: string;
  inputLabel: string;
  placeholder: string;
  removeAr: string;
  removeEn: string;
}[] = [
  {
    id: "apify",
    statusKey: "apifyConfigured",
    title: "Apify (Instagram + TikTok)",
    inputLabel: "Apify API Token",
    placeholder: "apify_api_...",
    removeAr: "حذف مفتاح Apify",
    removeEn: "Remove Apify token",
  },
  {
    id: "hikerapi",
    statusKey: "hikerapiConfigured",
    title: "HikerAPI (Instagram)",
    inputLabel: "HikerAPI Access Key",
    placeholder: "x-access-key (HikerAPI)",
    removeAr: "حذف مفتاح HikerAPI",
    removeEn: "Remove HikerAPI key",
  },
  {
    id: "lamatok",
    statusKey: "lamatokConfigured",
    title: "LamaTok (TikTok)",
    inputLabel: "LamaTok Access Key",
    placeholder: "x-access-key (LamaTok)",
    removeAr: "حذف مفتاح LamaTok",
    removeEn: "Remove LamaTok key",
  },
];

export function V2ApiKeysPanel({ locale }: { locale: SupportedLocale }) {
  const isAr = locale === "ar";
  const [keyStatus, setKeyStatus] = useState<ProviderApiKeyStatusDto>({
    hikerapiConfigured: false,
    lamatokConfigured: false,
    apifyConfigured: false,
  });
  const [keyInputs, setKeyInputs] = useState<Record<Provider, string>>({
    apify: "",
    hikerapi: "",
    lamatok: "",
  });
  const [apifyQuota, setApifyQuota] = useState<ApifyQuotaSnapshotDto | null>(
    null,
  );
  const [loadingQuota, setLoadingQuota] = useState(false);
  const [usageSummary, setUsageSummary] =
    useState<ProviderUsageSummaryDto | null>(null);
  const [guestEnabled, setGuestEnabled] = useState(true);
  const [keyNotice, setKeyNotice] = useState<string | null>(null);
  const [keyError, setKeyError] = useState<string | null>(null);

  const refreshUsage = useCallback(async () => {
    try {
      const summary = await desktopApi.getProviderUsageSummary();
      setUsageSummary(summary);
    } catch {
      // Ignore in browser fallback
    }
  }, []);

  const refreshApifyQuota = useCallback(async () => {
    setLoadingQuota(true);
    setKeyError(null);
    try {
      const q = await desktopApi.getApifyQuota();
      setApifyQuota(q);
    } catch (err) {
      setKeyError(formatFriendlyError(err, locale));
    } finally {
      setLoadingQuota(false);
    }
  }, [locale]);

  useEffect(() => {
    void desktopApi
      .getProviderApiKeyStatus()
      .then((status) => {
        setKeyStatus(status);
        if (status.apifyConfigured) {
          void refreshApifyQuota();
        }
      })
      .catch(() => {
        // Ignore in browser fallback
      });
    void desktopApi
      .getAppSetting("public_guest_enabled")
      .then((val) => {
        if (val === "false") setGuestEnabled(false);
      })
      .catch(() => {
        // Ignore in browser fallback
      });
    void refreshUsage();
  }, [refreshApifyQuota, refreshUsage]);

  const handleToggleGuest = async () => {
    const next = !guestEnabled;
    setGuestEnabled(next);
    try {
      await desktopApi.setAppSetting(
        "public_guest_enabled",
        next ? "true" : "false",
      );
    } catch {
      // Ignore in browser fallback
    }
  };

  const handleSaveKey = async (provider: Provider) => {
    const validation = validateApiKey(keyInputs[provider]);
    if (!validation.ok) {
      setKeyNotice(null);
      setKeyError(isAr ? validation.messageAr : validation.messageEn);
      return;
    }
    setKeyError(null);
    setKeyNotice(null);
    try {
      const next = await desktopApi.setProviderApiKey(
        provider,
        validation.normalized,
      );
      setKeyStatus(next);
      setKeyInputs((prev) => ({ ...prev, [provider]: "" }));
      if (provider === "apify") void refreshApifyQuota();
      setKeyNotice(
        isAr
          ? "تم حفظ المفتاح بأمان في مدير بيانات Windows."
          : "API key saved securely in Windows Credential Manager.",
      );
    } catch (err) {
      setKeyError(formatFriendlyError(err, locale));
    }
  };

  const handleDeleteKey = async (provider: Provider) => {
    setKeyError(null);
    setKeyNotice(null);
    try {
      const next = await desktopApi.deleteProviderApiKey(provider);
      setKeyStatus(next);
      if (provider === "apify") setApifyQuota(null);
      setKeyNotice(isAr ? "تم حذف المفتاح." : "API key removed.");
    } catch (err) {
      setKeyError(formatFriendlyError(err, locale));
    }
  };

  const handleClearCache = async () => {
    setKeyError(null);
    try {
      const cleared = await desktopApi.clearProviderCache();
      setKeyNotice(
        isAr
          ? `تم مسح ${cleared} سجل من الكاش المحلي.`
          : `Cleared ${cleared} cached responses.`,
      );
      await refreshUsage();
    } catch (err) {
      setKeyError(formatFriendlyError(err, locale));
    }
  };

  const usd = (n: number) => <Ltr>${n.toFixed(2)}</Ltr>;

  const quotaPanel = keyStatus.apifyConfigured && (
    <div className="flex flex-col gap-3 border-t border-line pt-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-medium text-ice">
          {isAr ? "رصيد Apify" : "Apify credit"}
        </span>
        <Button
          size="sm"
          variant="ghost"
          onClick={() => void refreshApifyQuota()}
          disabled={loadingQuota}
          leftIcon={
            <RefreshCw
              className={cn("h-3.5 w-3.5", loadingQuota && "animate-spin")}
              aria-hidden="true"
            />
          }
        >
          {isAr ? "تحديث الرصيد" : "Refresh Quota"}
        </Button>
      </div>
      {apifyQuota && (
        <>
          <div className="grid grid-cols-3 gap-2">
            <V2Stat
              label={isAr ? "المستخدم" : "Used"}
              value={usd(apifyQuota.monthlyUsageUsd)}
            />
            <V2Stat
              label={isAr ? "الحد الشهري" : "Monthly Limit"}
              value={usd(apifyQuota.maxMonthlyUsageUsd)}
            />
            <V2Stat
              accent
              label={isAr ? "المتبقي" : "Remaining"}
              value={usd(apifyQuota.remainingUsd)}
            />
          </div>
          <V2Progress
            percent={
              apifyQuota.maxMonthlyUsageUsd > 0
                ? (apifyQuota.monthlyUsageUsd / apifyQuota.maxMonthlyUsageUsd) *
                  100
                : 0
            }
          />
          {apifyQuota.cycleEndAt && (
            <span className="text-2xs text-muted-foreground">
              {isAr ? "نهاية الدورة:" : "Cycle ends:"}{" "}
              {formatLocalizedDate(apifyQuota.cycleEndAt, locale)}
            </span>
          )}
        </>
      )}
    </div>
  );

  return (
    <div className="flex flex-col gap-4">
      <div>
        <h3 className="text-lg font-semibold text-foreground">
          {isAr ? "مفاتيح مزوّدي البيانات" : "Data provider keys"}
        </h3>
        <p className="mt-1 text-xs text-muted-foreground">
          {isAr
            ? "تُحفظ المفاتيح مشفّرة في مدير بيانات اعتماد Windows، ولا تُكتب أبداً في ملفات نصية."
            : "Keys are stored encrypted in Windows Credential Manager and never saved in plaintext."}
        </p>
      </div>

      {keyNotice && <V2Notice>{keyNotice}</V2Notice>}
      {keyError && <V2Notice tone="danger">{keyError}</V2Notice>}

      <div className="v2-inset flex items-center justify-between gap-4 p-4">
        <div>
          <div className="flex items-center gap-2 text-sm font-medium text-foreground">
            {isAr ? "وضع الضيف العام" : "Public Guest Lookup"}
            <V2Badge tone="accent">{isAr ? "مجاني" : "Free"}</V2Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            {isAr
              ? "يجرّب جلب البروفايل العام مجاناً وبدون حساب شخصي أولاً، ويقترح Apify عند الحاجة فقط."
              : "Tries the free public profile lookup first, with no personal login, and suggests Apify only when needed."}
          </p>
        </div>
        <V2Switch
          label={isAr ? "وضع الضيف العام" : "Public Guest Lookup"}
          checked={guestEnabled}
          onChange={() => void handleToggleGuest()}
        />
      </div>

      {PROVIDERS.map((p) => {
        const configured = keyStatus[p.statusKey];
        return (
          <div key={p.id} className="v2-inset flex flex-col gap-3 p-4">
            <div className="flex items-center justify-between gap-2">
              <span className="text-sm font-medium text-foreground">
                <Ltr>{p.title}</Ltr>
              </span>
              <V2Badge tone={configured ? "accent" : "neutral"}>
                {configured && (
                  <CheckCircle2 className="h-3 w-3" aria-hidden="true" />
                )}
                {configured
                  ? isAr
                    ? "مُضاف"
                    : "Configured"
                  : isAr
                    ? "غير مُضاف"
                    : "Not set"}
              </V2Badge>
            </div>
            <div className="flex gap-2">
              <Input
                type="password"
                dir="ltr"
                autoComplete="off"
                value={keyInputs[p.id]}
                onChange={(e) =>
                  setKeyInputs((prev) => ({ ...prev, [p.id]: e.target.value }))
                }
                placeholder={p.placeholder}
                aria-label={p.inputLabel}
                containerClassName="flex-1"
                className="font-mono-code"
              />
              <Button
                variant="primary"
                onClick={() => void handleSaveKey(p.id)}
                disabled={!keyInputs[p.id].trim()}
              >
                {isAr ? "حفظ" : "Save"}
              </Button>
              {configured && (
                <Button
                  variant="icon"
                  onClick={() => void handleDeleteKey(p.id)}
                  aria-label={isAr ? p.removeAr : p.removeEn}
                  title={isAr ? p.removeAr : p.removeEn}
                  className="hover:bg-danger/10 hover:text-danger"
                >
                  <Trash2 className="h-4 w-4" aria-hidden="true" />
                </Button>
              )}
            </div>
            {p.id === "apify" && quotaPanel}
          </div>
        );
      })}

      <div className="v2-inset flex flex-col gap-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-sm font-medium text-foreground">
            {isAr ? "سجل الطلبات" : "Request log"}
          </span>
          <div className="flex gap-1">
            <Button
              size="sm"
              variant="ghost"
              onClick={() => void refreshUsage()}
            >
              {isAr ? "تحديث" : "Refresh"}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              className="text-danger hover:bg-danger/10 hover:text-danger"
              onClick={() => void handleClearCache()}
            >
              {isAr ? "مسح المحفوظ مؤقتاً" : "Clear Cache"}
            </Button>
          </div>
        </div>
        {usageSummary && (
          <>
            <div className="grid grid-cols-3 gap-2">
              <V2Stat
                label={isAr ? "طلبات مرسلة" : "Live Requests"}
                value={usageSummary.totalLiveRequests}
              />
              <V2Stat
                accent
                label={isAr ? "وفّرها الكاش" : "Saved by cache"}
                value={usageSummary.totalCacheHits}
              />
              <V2Stat
                label={isAr ? "عناصر مجلوبة" : "Items Fetched"}
                value={usageSummary.totalItemsFetched}
              />
            </div>
            {usageSummary.recentLogs.length > 0 && (
              <ul className="flex max-h-44 flex-col gap-1 overflow-y-auto">
                {usageSummary.recentLogs.slice(0, 8).map((log) => (
                  <li
                    key={log.id}
                    className="flex items-center justify-between gap-2 rounded-md bg-fill px-3 py-2 text-2xs"
                  >
                    <span
                      dir="ltr"
                      className="font-mono-code flex min-w-0 flex-wrap gap-x-2 text-foreground"
                    >
                      <span>{log.provider}</span>
                      <span className="text-muted-foreground">
                        {log.platform}/{log.endpoint}
                      </span>
                      {log.targetHandle && (
                        <span className="text-ice">@{log.targetHandle}</span>
                      )}
                    </span>
                    <V2Badge tone={log.cacheHit ? "accent" : "warn"}>
                      {log.cacheHit
                        ? isAr
                          ? "محفوظ"
                          : "Cached"
                        : isAr
                          ? "حي"
                          : "Live"}
                    </V2Badge>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </div>
    </div>
  );
}

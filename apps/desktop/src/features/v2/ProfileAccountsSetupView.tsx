import { useState, type FormEvent } from "react";
import { Check, Lock, Plus, Search, ShieldCheck, Trash2 } from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import {
  desktopApi,
  type PlatformAccountSearchResultDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Input } from "../../shared/ui/Input";
import { cn } from "../../shared/ui/cn";
import {
  formatFriendlyError,
  parsePaidFallbackRequired,
} from "../../shared/validation/errorMessages";
import {
  validateProfileName,
  validateSocialHandle,
} from "../../shared/validation/inputValidation";
import { CostConfirmModal, type CostConfirmDetails } from "./CostConfirmModal";
import { V2ContextMenu } from "./V2ContextMenu";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { V2Badge, V2Header, V2Notice, V2Segmented } from "./V2Ui";
import {
  normalizeHandle,
  pickAvatarInitial,
  pickProfileAvatarUrl,
} from "./v2Data";
import type { V2Platform, V2SocialAccount } from "./v2Types";

interface ProfileAccountsSetupViewProps {
  copy: LocaleMessages;
  initialName?: string;
  initialAccounts?: V2SocialAccount[];
  onBack: () => void;
  onNext: (name: string, accounts: V2SocialAccount[]) => void;
}

export function ProfileAccountsSetupView({
  copy,
  initialName = "",
  initialAccounts = [],
  onBack,
  onNext,
}: ProfileAccountsSetupViewProps) {
  const [name, setName] = useState(initialName);
  const [nameError, setNameError] = useState<string | null>(null);
  const [platform, setPlatform] = useState<V2Platform>("instagram");
  const [handleInput, setHandleInput] = useState("");
  const [accounts, setAccounts] = useState<V2SocialAccount[]>(initialAccounts);
  const [searchResults, setSearchResults] = useState<
    PlatformAccountSearchResultDto[]
  >([]);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [pendingPaidSearch, setPendingPaidSearch] = useState<{
    platform: V2Platform;
    normalizedHandle: string;
    details: CostConfirmDetails;
  } | null>(null);
  const [menuState, setMenuState] = useState<{
    x: number;
    y: number;
    accountId: string;
  } | null>(null);

  const isAr = copy.dir === "rtl";
  const locale = isAr ? "ar" : "en";
  const syncedAvatarUrl = pickProfileAvatarUrl(accounts);
  const avatarInitial = pickAvatarInitial(name, accounts);

  const addResolvedAccount = (
    username: string,
    extra?: Partial<V2SocialAccount>,
  ) => {
    const cleaned = normalizeHandle(username);
    if (!cleaned) return;
    const exists = accounts.some(
      (a) =>
        a.platform === platform &&
        a.handle.toLowerCase() === cleaned.toLowerCase(),
    );
    if (exists) {
      setHandleInput("");
      setSearchResults([]);
      return;
    }

    const nextAccount: V2SocialAccount = {
      id: `v2-acc-${Date.now()}-${accounts.length}`,
      platform,
      handle: cleaned,
      isPrimaryAvatar: accounts.length === 0,
      ...extra,
    };
    setAccounts((prev) => [...prev, nextAccount]);
    setHandleInput("");
    setSearchResults([]);
    setSearchError(null);
  };

  const handleAddAccount = async (e: FormEvent) => {
    e.preventDefault();
    const validation = validateSocialHandle(platform, handleInput);
    if (!validation.ok) {
      setSearchError(isAr ? validation.messageAr : validation.messageEn);
      return;
    }
    setSearchError(null);
    setSearching(true);
    try {
      const results = await desktopApi.searchPlatformAccounts(
        platform,
        validation.normalized,
        false,
      );
      const item = results[0];
      if (item) {
        addResolvedAccount(item.username, {
          platformAccountId: item.platformAccountId ?? undefined,
          displayName: item.displayName ?? undefined,
          avatarUrl: item.avatarUrl ?? undefined,
        });
      } else {
        addResolvedAccount(validation.normalized);
      }
    } catch (err) {
      // The handle is still added; no paid lookup happens here.
      addResolvedAccount(validation.normalized);
      const why = String(err).includes("guest_login_wall")
        ? isAr
          ? "المنصة ما تعطي بياناته بدون تسجيل دخول حالياً."
          : "The platform is not sharing it without a login right now."
        : formatFriendlyError(err, locale);
      setSearchError(
        isAr
          ? `انضاف الحساب بدون صورة، وتقدر تكمل عادي. ${why}`
          : `Account added without a picture; you can continue. ${why}`,
      );
    } finally {
      setSearching(false);
    }
  };

  const executeSearch = async (
    targetPlatform: V2Platform,
    normalizedHandle: string,
    allowPaidFallback: boolean,
  ) => {
    setSearching(true);
    setSearchError(null);
    setSearchResults([]);
    try {
      const results = await desktopApi.searchPlatformAccounts(
        targetPlatform,
        normalizedHandle,
        allowPaidFallback,
      );
      if (results.length === 0) {
        setSearchError(
          isAr
            ? "لم يتم العثور على الحساب أو قد يكون محذوفاً."
            : "Account was not found or may be unavailable.",
        );
      } else {
        setSearchResults(results);
      }
    } catch (err) {
      const paidInfo = !allowPaidFallback
        ? parsePaidFallbackRequired(err)
        : null;
      if (paidInfo) {
        const quota = await desktopApi.getApifyQuota().catch(() => null);
        setPendingPaidSearch({
          platform: targetPlatform,
          normalizedHandle,
          details: {
            actionTitle: isAr
              ? "بحث الحساب (مزود مدفوع)"
              : "Account Search (Paid Fallback)",
            targetHandle: normalizedHandle,
            provider: paidInfo.provider,
            estimatedRequests: 1,
            estimatedUsd: paidInfo.estimatedUsd,
            remainingUsd: quota?.remainingUsd ?? null,
            reasonNote: isAr
              ? "الوضع المجاني ($0) غير متاح لهذا الطلب. يمكنك المتابعة باستخدام الرصيد المدفوع."
              : "Free Public Guest ($0) is unavailable for this request. Confirm to use paid provider credits.",
          },
        });
      } else {
        setSearchError(formatFriendlyError(err, locale));
      }
    } finally {
      setSearching(false);
    }
  };

  const handleLookupProfile = async () => {
    const validation = validateSocialHandle(platform, handleInput);
    if (!validation.ok) {
      setSearchError(isAr ? validation.messageAr : validation.messageEn);
      setSearchResults([]);
      return;
    }
    await executeSearch(platform, validation.normalized, false);
  };

  const handleSetPrimaryAvatar = (accountId: string) => {
    setAccounts((prev) =>
      prev.map((a) => ({ ...a, isPrimaryAvatar: a.id === accountId })),
    );
  };

  const handleRemoveAccount = (accountId: string) => {
    setAccounts((prev) => {
      const filtered = prev.filter((a) => a.id !== accountId);
      if (filtered.length > 0 && !filtered.some((a) => a.isPrimaryAvatar)) {
        filtered[0] = { ...filtered[0], isPrimaryAvatar: true };
      }
      return filtered;
    });
  };

  const handleProceed = () => {
    const nameCheck = validateProfileName(name);
    if (!nameCheck.ok) {
      setNameError(isAr ? nameCheck.messageAr : nameCheck.messageEn);
      return;
    }
    if (accounts.length === 0) return;
    setNameError(null);
    onNext(nameCheck.normalized, accounts);
  };

  const canProceed = name.trim().length > 0 && accounts.length > 0;

  return (
    <div
      className="flex h-full w-full flex-col gap-5 overflow-y-auto p-6"
      data-testid="v2-profile-setup"
    >
      <V2Header copy={copy} title={copy.v2Flow.setupTitle} onBack={onBack} />

      <div className="v2-card flex w-full flex-col gap-6 rounded-2xl p-7">
        <div className="flex items-center gap-5">
          <V2ProfileAvatar
            avatarUrl={syncedAvatarUrl}
            initial={avatarInitial}
            tint="var(--accent)"
            alt={name || avatarInitial}
            sizeClass="h-24 w-24 rounded-xl"
            textClass="font-display text-4xl font-bold text-foreground"
          />
          <Input
            id="v2-profile-name"
            size="lg"
            label={copy.v2Flow.profileNameLabel}
            hint={copy.v2Flow.avatarSyncNote}
            error={nameError ?? undefined}
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              if (nameError) setNameError(null);
            }}
            placeholder={copy.v2Flow.profileNamePlaceholder}
            containerClassName="flex-1"
          />
        </div>

        <form onSubmit={handleAddAccount} className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2.5">
            <V2Segmented
              label={isAr ? "المنصة" : "Platform"}
              value={platform}
              onChange={(next) => {
                setPlatform(next);
                setSearchResults([]);
                setSearchError(null);
              }}
              options={[
                { id: "instagram", label: "Instagram" },
                { id: "tiktok", label: "TikTok" },
              ]}
            />
            <Input
              dir="ltr"
              value={handleInput}
              onChange={(e) => {
                setHandleInput(e.target.value);
                if (searchError) setSearchError(null);
              }}
              placeholder={copy.v2Flow.addAccountPlaceholder}
              aria-label={copy.v2Flow.addAccountPlaceholder}
              containerClassName="min-w-52 flex-1"
              className="font-mono-code"
            />
            <Button
              data-testid="v2-lookup-account-btn"
              onClick={() => void handleLookupProfile()}
              disabled={!handleInput.trim()}
              loading={searching}
              leftIcon={<Search className="h-4 w-4" aria-hidden="true" />}
            >
              {isAr ? "فحص الحساب" : "Lookup Profile"}
            </Button>
            <Button
              type="submit"
              variant="primary"
              leftIcon={<Plus className="h-4 w-4" aria-hidden="true" />}
            >
              {copy.v2Flow.addAccountButton}
            </Button>
          </div>

          {searchError && <V2Notice tone="danger">{searchError}</V2Notice>}

          {searchResults.map((item) => (
            <button
              key={`${item.platform}-${item.username}`}
              type="button"
              onClick={() =>
                addResolvedAccount(item.username, {
                  platformAccountId: item.platformAccountId,
                  displayName: item.displayName,
                  avatarUrl: item.avatarUrl,
                })
              }
              className="v2-choice flex cursor-pointer items-center justify-between gap-3 rounded-xl px-4 py-3 text-start"
            >
              <span className="flex items-center gap-3">
                <V2ProfileAvatar
                  avatarUrl={item.avatarUrl}
                  initial={item.username.slice(0, 1).toUpperCase()}
                  tint="var(--accent)"
                  alt={item.username}
                  sizeClass="h-11 w-11"
                  textClass="text-sm font-medium text-foreground"
                />
                <span className="flex flex-col">
                  <span className="font-mono-code flex items-center gap-1.5 text-sm font-medium text-foreground">
                    <Ltr>@{item.username}</Ltr>
                    {item.isVerified && (
                      <ShieldCheck
                        className="h-3.5 w-3.5 text-ring"
                        aria-hidden="true"
                      />
                    )}
                    {item.isPrivate && (
                      <Lock
                        className="h-3.5 w-3.5 text-warn"
                        aria-hidden="true"
                      />
                    )}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {item.displayName ?? ""}
                    {item.followersCount != null && (
                      <>
                        {" "}
                        ·{" "}
                        <Ltr>
                          {item.followersCount.toLocaleString("en-US")}
                        </Ltr>{" "}
                        {copy.v2Flow.followersLabel}
                      </>
                    )}
                  </span>
                </span>
              </span>
              <span className="flex items-center gap-1 text-xs font-medium text-ice">
                <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                {copy.v2Flow.addAccountButton}
              </span>
            </button>
          ))}
        </form>

        <div className="v2-inset flex min-h-24 flex-col gap-3 p-4">
          <span className="text-xs text-muted-foreground">
            {copy.v2Flow.addedAccountsTitle} ({accounts.length})
          </span>
          {accounts.length === 0 && (
            <p className="text-xs text-foreground">
              {isAr
                ? "أضف حساباً واحداً على الأقل للمتابعة."
                : "Add at least one account to continue."}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            {accounts.map((acc) => (
              <div
                key={acc.id}
                onContextMenu={(e) => {
                  e.preventDefault();
                  setMenuState({
                    x: e.clientX,
                    y: e.clientY,
                    accountId: acc.id,
                  });
                }}
                className={cn(
                  "flex items-center gap-2 rounded-full py-1 ps-1.5 pe-1 text-xs",
                  acc.isPrimaryAvatar ? "v2-tint" : "v2-choice",
                )}
              >
                <V2ProfileAvatar
                  avatarUrl={acc.avatarUrl}
                  initial={acc.handle.slice(0, 1).toUpperCase()}
                  tint="var(--accent)"
                  alt={acc.handle}
                  sizeClass="h-7 w-7"
                  textClass="text-2xs font-medium text-foreground"
                />
                <span className="font-mono-code text-foreground">
                  <Ltr>@{acc.handle}</Ltr>
                </span>
                <V2Badge>{acc.platform === "instagram" ? "IG" : "TT"}</V2Badge>
                <button
                  type="button"
                  onClick={() => handleSetPrimaryAvatar(acc.id)}
                  aria-pressed={acc.isPrimaryAvatar}
                  title={copy.v2Flow.setAsAvatar}
                  aria-label={`${copy.v2Flow.setAsAvatar} ${acc.handle}`}
                  className={cn(
                    "flex h-7 w-7 cursor-pointer items-center justify-center rounded-full transition-colors",
                    acc.isPrimaryAvatar
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:bg-fill-strong",
                  )}
                >
                  <Check className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  onClick={() => handleRemoveAccount(acc.id)}
                  title={copy.v2Flow.deleteAccount}
                  aria-label={acc.handle}
                  className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-danger/10 hover:text-danger"
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            ))}
          </div>
        </div>

        <Button
          size="lg"
          variant="primary"
          className="self-end px-8"
          disabled={!canProceed}
          onClick={handleProceed}
        >
          {copy.v2Flow.nextButton}
        </Button>
      </div>

      <CostConfirmModal
        open={pendingPaidSearch !== null}
        locale={locale}
        details={pendingPaidSearch?.details ?? null}
        onCancel={() => setPendingPaidSearch(null)}
        onConfirm={() => {
          if (!pendingPaidSearch) return;
          const { platform: p, normalizedHandle } = pendingPaidSearch;
          setPendingPaidSearch(null);
          void executeSearch(p, normalizedHandle, true);
        }}
      />

      <V2ContextMenu
        open={menuState !== null}
        x={menuState?.x ?? 0}
        y={menuState?.y ?? 0}
        dir={copy.dir}
        items={
          menuState
            ? [
                {
                  id: "set-avatar",
                  label: copy.v2Flow.setAsAvatar,
                  icon: <Check className="h-3.5 w-3.5" aria-hidden="true" />,
                  onSelect: () => handleSetPrimaryAvatar(menuState.accountId),
                },
                {
                  id: "delete-account",
                  label: copy.v2Flow.deleteAccount,
                  icon: <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />,
                  danger: true,
                  onSelect: () => handleRemoveAccount(menuState.accountId),
                },
              ]
            : []
        }
        onClose={() => setMenuState(null)}
      />
    </div>
  );
}

import { useState } from "react";
import {
  BarChart3,
  CheckCircle2,
  Layers,
  LogOut,
  Pencil,
  Play,
  Trash2,
  UserCheck,
} from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { cn } from "../../shared/ui/cn";
import { V2ContextMenu } from "./V2ContextMenu";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { pickProfileAvatarUrl } from "./v2Data";
import type { V2Profile } from "./v2Types";

export type V2InvestigationMode = "personal" | "layers";

interface InvestigationModeViewProps {
  copy: LocaleMessages;
  profile: V2Profile;
  selectedAccountId: string;
  selectedMode: V2InvestigationMode;
  onSelectAccount: (accountId: string) => void;
  onSelectMode: (mode: V2InvestigationMode) => void;
  onDeleteAccount: (accountId: string) => void;
  onEditAccounts: () => void;
  onSwitchProfile: () => void;
  onStartInvestigation: () => void;
  onOpenSavedDashboard?: () => void;
  onOpenSavedLayers?: () => void;
}

function SelectedMark({ active }: { active: boolean }) {
  return active ? (
    <CheckCircle2
      className="h-5 w-5 shrink-0 text-primary"
      aria-hidden="true"
    />
  ) : null;
}

export function InvestigationModeView({
  copy,
  profile,
  selectedAccountId,
  selectedMode,
  onSelectAccount,
  onSelectMode,
  onDeleteAccount,
  onEditAccounts,
  onSwitchProfile,
  onStartInvestigation,
  onOpenSavedDashboard,
  onOpenSavedLayers,
}: InvestigationModeViewProps) {
  const isAr = copy.dir === "rtl";
  const [menuState, setMenuState] = useState<{
    x: number;
    y: number;
    accountId: string;
  } | null>(null);
  const noAccount = profile.accounts.length === 0 || !selectedAccountId;
  const modes = [
    {
      id: "personal" as const,
      icon: UserCheck,
      title: copy.v2Flow.personalModeTitle,
      body: copy.v2Flow.personalModeDesc,
    },
    {
      id: "layers" as const,
      icon: Layers,
      title: copy.v2Flow.layersModeTitle,
      body: copy.v2Flow.layersModeDesc,
    },
  ];

  return (
    <div
      className="relative h-full w-full overflow-y-auto"
      data-testid="v2-select-mode"
    >
      <div
        className="pointer-events-none absolute inset-x-0 top-0 h-80 opacity-80 [mask-image:linear-gradient(#000,transparent)]"
        style={{ backgroundColor: profile.avatarTint }}
        aria-hidden="true"
      />

      <div className="relative flex flex-col gap-7 p-7">
        <div className="flex items-end gap-6">
          <V2ProfileAvatar
            avatarUrl={
              profile.avatarUrl ?? pickProfileAvatarUrl(profile.accounts)
            }
            initial={profile.avatarInitial}
            tint={profile.avatarTint}
            alt={profile.name}
            sizeClass="h-40 w-40 rounded-xl shadow-[0_16px_40px_-12px_rgba(0,0,0,0.6)]"
            textClass="font-display text-6xl font-bold text-foreground"
          />
          <div className="min-w-0 pb-1">
            <h2 className="font-display truncate text-5xl leading-tight font-bold text-foreground">
              <bdi>{profile.name}</bdi>
            </h2>
            <p className="mt-1 text-sm text-foreground/75">
              <Ltr>{profile.accounts.length}</Ltr>{" "}
              {copy.v2Flow.accountsCountSuffix}
            </p>
          </div>
          <Button
            variant="icon"
            className="ms-auto self-start"
            onClick={onSwitchProfile}
            aria-label={copy.v2Flow.switchProfileButton}
            title={copy.v2Flow.switchProfileButton}
          >
            <LogOut className="h-4 w-4 rtl:-scale-x-100" aria-hidden="true" />
          </Button>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <Button
            variant="primary"
            className="px-7"
            disabled={noAccount}
            onClick={onStartInvestigation}
            leftIcon={
              <Play className="h-3.5 w-3.5 fill-current" aria-hidden="true" />
            }
          >
            {copy.v2Flow.startInvestigationButton}
          </Button>
          {onOpenSavedDashboard && (
            <Button
              disabled={noAccount}
              onClick={onOpenSavedDashboard}
              leftIcon={<BarChart3 className="h-4 w-4" aria-hidden="true" />}
            >
              {isAr ? "لوحة البيانات المحفوظة ($0)" : "Saved Dashboard ($0)"}
            </Button>
          )}
          {onOpenSavedLayers && (
            <Button
              disabled={noAccount}
              onClick={onOpenSavedLayers}
              leftIcon={<Layers className="h-4 w-4" aria-hidden="true" />}
            >
              {isAr ? "نتائج LAYERS المحفوظة ($0)" : "Saved LAYERS ($0)"}
            </Button>
          )}
          <Button
            className="ms-auto"
            onClick={onEditAccounts}
            leftIcon={<Pencil className="h-4 w-4" aria-hidden="true" />}
          >
            {copy.v2Flow.editAccountsButton}
          </Button>
        </div>

        <section className="flex flex-col gap-3">
          <h3 className="text-base font-semibold text-foreground">
            {copy.v2Flow.chooseModeHeading}
          </h3>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {modes.map(({ id, icon: Icon, title, body }) => {
              const active = selectedMode === id;
              return (
                <button
                  key={id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => onSelectMode(id)}
                  className={cn(
                    "flex cursor-pointer items-start gap-4 rounded-xl p-4 text-start",
                    active ? "v2-tint" : "v2-choice",
                  )}
                >
                  <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-sm bg-fill-strong text-ice">
                    <Icon className="h-5 w-5" aria-hidden="true" />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block text-base font-semibold text-foreground">
                      {title}
                    </span>
                    <span className="mt-1 block text-sm text-muted-foreground">
                      {body}
                    </span>
                  </span>
                  <SelectedMark active={active} />
                </button>
              );
            })}
          </div>
        </section>

        <section className="flex flex-col gap-3">
          <h3 className="text-base font-semibold text-foreground">
            {copy.v2Flow.selectAccountHeading}
          </h3>
          <div className="v2-card flex flex-col rounded-xl p-1.5">
            {profile.accounts.map((acc) => {
              const active = acc.id === selectedAccountId;
              return (
                <button
                  key={acc.id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => onSelectAccount(acc.id)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setMenuState({
                      x: e.clientX,
                      y: e.clientY,
                      accountId: acc.id,
                    });
                  }}
                  className={cn(
                    "flex cursor-pointer items-center gap-4 rounded-md p-2 pe-4 text-start transition-colors",
                    active ? "bg-fill" : "hover:bg-fill",
                  )}
                >
                  <V2ProfileAvatar
                    avatarUrl={acc.avatarUrl}
                    initial={acc.handle.slice(0, 1).toUpperCase()}
                    tint={profile.avatarTint}
                    alt=""
                    sizeClass="h-12 w-12 rounded-sm"
                    textClass="font-display text-base font-semibold text-foreground"
                  />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-base font-medium text-foreground">
                      <Ltr>@{acc.handle}</Ltr>
                    </span>
                    <span className="block text-sm text-muted-foreground">
                      {acc.platform === "instagram" ? "Instagram" : "TikTok"}
                    </span>
                  </span>
                  <SelectedMark active={active} />
                </button>
              );
            })}
          </div>
        </section>
      </div>

      <V2ContextMenu
        open={menuState !== null}
        x={menuState?.x ?? 0}
        y={menuState?.y ?? 0}
        dir={copy.dir}
        items={
          menuState
            ? [
                {
                  id: "delete-account",
                  label: copy.v2Flow.deleteAccount,
                  icon: <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />,
                  danger: true,
                  onSelect: () => onDeleteAccount(menuState.accountId),
                },
              ]
            : []
        }
        onClose={() => setMenuState(null)}
      />
    </div>
  );
}

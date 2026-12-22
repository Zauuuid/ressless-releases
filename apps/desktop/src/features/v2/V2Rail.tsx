import type { ReactNode } from "react";
import { Download, Home, Languages, Settings } from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import { cn } from "../../shared/ui/cn";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { pickProfileAvatarUrl } from "./v2Data";
import type { V2Profile } from "./v2Types";

interface V2RailProps {
  copy: LocaleMessages;
  profiles: V2Profile[];
  /** The open profile, or null on the profiles page. */
  currentProfileId: string | null;
  homeActive: boolean;
  onHome: () => void;
  onSelectProfile: (profileId: string) => void;
  onOpenUpdates?: () => void;
  onOpenSettings?: () => void;
  onToggleLocale?: () => void;
}

function RailButton({
  label,
  active = false,
  onClick,
  children,
}: {
  label: string;
  active?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-current={active ? "page" : undefined}
      title={label}
      onClick={onClick}
      className={cn(
        "flex h-10 w-12 shrink-0 cursor-pointer items-center justify-center rounded-sm transition-colors [&>svg]:h-5 [&>svg]:w-5",
        active
          ? "bg-fill text-foreground"
          : "text-muted-foreground hover:bg-inset hover:text-foreground",
      )}
    >
      {children}
    </button>
  );
}

/** Always in the same place: pages first, then every profile one click away. */
export function V2Rail({
  copy,
  profiles,
  currentProfileId,
  homeActive,
  onHome,
  onSelectProfile,
  onOpenUpdates,
  onOpenSettings,
  onToggleLocale,
}: V2RailProps) {
  const isAr = copy.dir === "rtl";
  return (
    <nav
      aria-label={isAr ? "التنقل الرئيسي" : "Main navigation"}
      className="v2-frame-text flex w-[66px] shrink-0 flex-col items-center gap-1.5 pb-3"
    >
      <RailButton
        label={copy.v2Flow.profilesTitle}
        active={homeActive}
        onClick={onHome}
      >
        <Home aria-hidden="true" />
      </RailButton>
      {onOpenUpdates && (
        <RailButton
          label={isAr ? "التحقق من التحديثات" : "Check for updates"}
          onClick={onOpenUpdates}
        >
          <Download aria-hidden="true" />
        </RailButton>
      )}
      {onOpenSettings && (
        <RailButton label={copy.nav.settings} onClick={onOpenSettings}>
          <Settings aria-hidden="true" />
        </RailButton>
      )}

      {profiles.length > 0 && (
        <>
          <span
            className="my-1.5 h-px w-7 shrink-0 bg-line"
            aria-hidden="true"
          />
          <div className="flex min-h-0 flex-col items-center gap-1.5 overflow-y-auto p-1 [scrollbar-width:none]">
            {profiles.map((profile) => {
              const active = profile.id === currentProfileId;
              const label = `${copy.v2Flow.openProfile}: ${profile.name}`;
              return (
                <button
                  key={profile.id}
                  type="button"
                  aria-label={label}
                  aria-current={active ? "page" : undefined}
                  title={profile.name}
                  onClick={() => onSelectProfile(profile.id)}
                  className={cn(
                    "shrink-0 cursor-pointer rounded-sm transition-[opacity,box-shadow]",
                    active
                      ? "ring-2 ring-foreground"
                      : "opacity-75 hover:opacity-100",
                  )}
                >
                  <V2ProfileAvatar
                    avatarUrl={
                      profile.avatarUrl ??
                      pickProfileAvatarUrl(profile.accounts)
                    }
                    initial={profile.avatarInitial}
                    tint={profile.avatarTint}
                    alt=""
                    sizeClass="h-11 w-11 rounded-sm"
                    textClass="font-display text-base font-semibold text-foreground"
                  />
                </button>
              );
            })}
          </div>
        </>
      )}

      {onToggleLocale && (
        <button
          type="button"
          onClick={onToggleLocale}
          aria-label={copy.switchLanguageLabel}
          className="mt-auto flex w-[58px] shrink-0 cursor-pointer flex-col items-center gap-1 rounded-sm py-2 text-2xs text-muted-foreground transition-colors hover:bg-inset hover:text-foreground"
        >
          <Languages className="h-5 w-5" aria-hidden="true" />
          <span>{isAr ? "English" : "العربية"}</span>
        </button>
      )}
    </nav>
  );
}

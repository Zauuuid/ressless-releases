import { useId, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  Info,
  LogOut,
  X,
} from "lucide-react";
import { motion } from "framer-motion";
import type { LocaleMessages } from "../../i18n/types";
import { darwinSprings } from "../../shared/ui/animation-config";
import { Button } from "../../shared/ui/Button";
import { cn } from "../../shared/ui/cn";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { pickProfileAvatarUrl } from "./v2Data";
import type { V2Profile } from "./v2Types";

type Tone = "neutral" | "accent" | "warn" | "danger";

const toneClasses: Record<Tone, string> = {
  neutral: "bg-fill text-muted-foreground",
  accent: "bg-ring/12 text-ice",
  warn: "bg-warn/12 text-warn",
  danger: "bg-danger/12 text-danger",
};

export function V2Badge({
  tone = "neutral",
  className,
  children,
}: {
  tone?: Tone;
  className?: string;
  children: ReactNode;
}) {
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-2xs font-medium",
        toneClasses[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

/** Inline message. Pass `onDismiss` + `className` to float it as a toast. */
export function V2Notice({
  tone = "accent",
  actions,
  onDismiss,
  dismissLabel,
  className,
  children,
}: {
  tone?: Tone;
  actions?: ReactNode;
  onDismiss?: () => void;
  dismissLabel?: string;
  className?: string;
  children: ReactNode;
}) {
  const Icon = tone === "warn" || tone === "danger" ? AlertTriangle : Info;
  return (
    <div
      role={tone === "danger" ? "alert" : "status"}
      className={cn(
        "flex flex-wrap items-center justify-between gap-3 rounded-xl px-4 py-3 text-xs",
        toneClasses[tone],
        className,
      )}
    >
      <div className="flex min-w-0 flex-1 basis-64 items-start gap-2.5">
        <Icon className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
        <span className="min-w-0 [overflow-wrap:anywhere]">{children}</span>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
      {onDismiss && (
        <Button
          variant="icon"
          size="sm"
          onClick={onDismiss}
          aria-label={dismissLabel}
        >
          <X className="h-4 w-4" aria-hidden="true" />
        </Button>
      )}
    </div>
  );
}

/** One choice out of a few: tabs, filters and ranges all look the same. */
export function V2Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  className,
}: {
  label: string;
  value: T;
  options: { id: T; label: ReactNode }[];
  onChange: (id: T) => void;
  className?: string;
}) {
  const pillId = useId();
  return (
    <div
      role="group"
      aria-label={label}
      className={cn("inline-flex max-w-full flex-wrap gap-2", className)}
    >
      {options.map((opt) => {
        const active = opt.id === value;
        return (
          <button
            key={opt.id}
            type="button"
            aria-pressed={active}
            onClick={() => onChange(opt.id)}
            className={cn(
              "relative h-9 flex-auto cursor-pointer whitespace-nowrap rounded-md bg-fill px-4 text-sm font-medium transition-colors",
              active
                ? "text-primary-foreground"
                : "text-foreground hover:bg-fill-strong",
            )}
          >
            {active && (
              <motion.span
                layoutId={pillId}
                transition={darwinSprings.snappy}
                className="absolute inset-0 rounded-md bg-primary"
                aria-hidden="true"
              />
            )}
            <span className="relative">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}

export function V2Switch({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: () => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={onChange}
      className={cn(
        "flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full p-0.5 transition-colors",
        checked ? "justify-end bg-primary" : "justify-start bg-fill-strong",
      )}
    >
      <motion.span
        layout
        transition={darwinSprings.snappy}
        className={cn(
          "h-5 w-5 rounded-full",
          checked ? "bg-primary-foreground" : "bg-muted-foreground",
        )}
      />
    </button>
  );
}

export function V2Stat({
  label,
  value,
  accent = false,
}: {
  label: string;
  value: ReactNode;
  accent?: boolean;
}) {
  return (
    <div
      className={cn(
        "min-w-0 rounded-xl px-4 py-3",
        accent ? "bg-ring/12" : "bg-fill",
      )}
    >
      <div className="text-2xs text-muted-foreground">{label}</div>
      <div
        className={cn(
          "font-display truncate text-xl font-semibold",
          accent ? "text-ice" : "text-foreground",
        )}
      >
        {value}
      </div>
    </div>
  );
}

/** Shared look for "nothing here" and "still loading". */
export function V2Empty({
  icon,
  title,
  hint,
  busy = false,
  className,
}: {
  icon: ReactNode;
  title: string;
  hint?: string;
  busy?: boolean;
  className?: string;
}) {
  return (
    <div
      role="status"
      aria-busy={busy || undefined}
      className={cn(
        "flex flex-1 flex-col items-center justify-center gap-2 p-8 text-center",
        className,
      )}
    >
      <div
        className={cn(
          "mb-1 flex h-12 w-12 items-center justify-center rounded-xl bg-fill text-ice [&>svg]:h-5 [&>svg]:w-5",
          busy && "skeleton-shimmer",
        )}
        aria-hidden="true"
      >
        {icon}
      </div>
      <p className="text-sm font-medium text-foreground">{title}</p>
      {hint && <p className="max-w-md text-xs text-muted-foreground">{hint}</p>}
      {busy && <V2Progress className="mt-2 w-48" />}
    </div>
  );
}

/** Without `percent` it only says "working", never a made-up number. */
export function V2Progress({
  percent,
  className,
}: {
  percent?: number;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "h-1.5 w-full overflow-hidden rounded-full bg-fill-strong",
        className,
      )}
    >
      <div
        className={cn(
          "h-full rounded-full bg-primary",
          percent === undefined
            ? "v2-progress-indeterminate"
            : "transition-[width] duration-200",
        )}
        style={
          percent === undefined
            ? undefined
            : { width: `${Math.max(0, Math.min(100, percent))}%` }
        }
      />
    </div>
  );
}

/** Display heading: the last word carries the accent colour. */
export function V2Title({
  children: text,
  className,
}: {
  children: string;
  className?: string;
}) {
  const at = text.lastIndexOf(" ") + 1;
  return (
    <h2
      className={cn(
        "font-display text-2xl leading-snug font-semibold text-foreground",
        className,
      )}
    >
      {at > 0 ? (
        <>
          {text.slice(0, at)}
          <span className="text-primary">{text.slice(at)}</span>
        </>
      ) : (
        text
      )}
    </h2>
  );
}

/** Same top bar on every screen: back, who, where, actions. */
export function V2Header({
  copy,
  title,
  subtitle,
  profile,
  onBack,
  onExit,
  actions,
}: {
  copy: LocaleMessages;
  title: string;
  subtitle?: ReactNode;
  profile?: V2Profile;
  onBack?: () => void;
  onExit?: () => void;
  actions?: ReactNode;
}) {
  const BackIcon = copy.dir === "rtl" ? ArrowRight : ArrowLeft;
  return (
    <div className="flex shrink-0 flex-wrap items-center justify-between gap-3">
      <div className="flex min-w-0 items-center gap-3">
        {onBack && (
          <Button
            variant="icon"
            onClick={onBack}
            aria-label={copy.v2Flow.backButton}
            title={copy.v2Flow.backButton}
          >
            <BackIcon className="h-5 w-5" aria-hidden="true" />
          </Button>
        )}
        {profile && (
          <V2ProfileAvatar
            avatarUrl={
              profile.avatarUrl ?? pickProfileAvatarUrl(profile.accounts)
            }
            initial={profile.avatarInitial}
            tint={profile.avatarTint}
            alt={profile.name}
            sizeClass="h-12 w-12 rounded-md"
            textClass="font-display text-lg font-semibold text-foreground"
          />
        )}
        <div className="min-w-0">
          <V2Title className="truncate">{title}</V2Title>
          {subtitle && (
            <div className="truncate text-sm text-muted-foreground">
              {subtitle}
            </div>
          )}
        </div>
      </div>
      {(actions || onExit) && (
        <div className="flex flex-wrap items-center gap-2">
          {actions}
          {onExit && (
            <Button
              variant="icon"
              onClick={onExit}
              aria-label={copy.v2Flow.switchProfileButton}
              title={copy.v2Flow.switchProfileButton}
            >
              <LogOut className="h-4 w-4 rtl:-scale-x-100" aria-hidden="true" />
            </Button>
          )}
        </div>
      )}
    </div>
  );
}

import { useEffect, useState } from "react";
import {
  ArrowUpRight,
  BookOpen,
  Database,
  Info,
  KeyRound,
  Languages,
  MessageCircle,
  Palette,
  X,
} from "lucide-react";
import type { ColorMode } from "../../config/brand.config";
import { appConfig, type SupportedLocale } from "../../config/app.config";
import type { LocaleMessages } from "../../i18n/types";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { ResslessLogo } from "../../shared/brand/ResslessMark";
import { cn } from "../../shared/ui/cn";
import { V2ApiKeysPanel } from "./V2ApiKeysPanel";
import { V2Segmented } from "./V2Ui";
import { V2UpdatesPanel } from "./V2UpdatesPanel";

export type SettingsTab =
  "language" | "appearance" | "api-keys" | "updates" | "storage" | "about";

type NavItem = { label: string; icon: typeof Languages } & (
  { id: SettingsTab } | { href: string }
);

interface V2SettingsViewProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  appVersion: string;
  /** Unknown until the local core answers. */
  dbSchemaVersion?: number;
  initialTab?: SettingsTab;
  /** Tag of a newer published release, if one was found. */
  newerVersion?: string;
  colorMode: ColorMode;
  onChangeColorMode: (mode: ColorMode) => void;
  backdropMotion: boolean;
  onChangeBackdropMotion: (on: boolean) => void;
  onToggleLocale: () => void;
  onClose: () => void;
}

export function V2SettingsView({
  copy,
  locale,
  appVersion,
  dbSchemaVersion,
  initialTab = "language",
  newerVersion,
  colorMode,
  onChangeColorMode,
  backdropMotion,
  onChangeBackdropMotion,
  onToggleLocale,
  onClose,
}: V2SettingsViewProps) {
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const isAr = locale === "ar";

  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);

  const languageLabel = isAr ? "اللغة" : "Language";
  const appearanceLabel = isAr ? "المظهر" : "Appearance";
  const groups: { label: string; items: NavItem[] }[] = [
    {
      label: isAr ? "الواجهة" : "Interface",
      items: [
        { id: "language", label: languageLabel, icon: Languages },
        { id: "appearance", label: appearanceLabel, icon: Palette },
      ],
    },
    {
      label: isAr ? "البيانات" : "Data",
      items: [
        {
          id: "api-keys",
          label: isAr ? "مفاتيح الـ API" : "API Keys",
          icon: KeyRound,
        },
        {
          id: "storage",
          label: isAr ? "التخزين والخصوصية" : "Storage & Privacy",
          icon: Database,
        },
      ],
    },
    {
      label: isAr ? "المساعدة" : "Help",
      items: [
        {
          href: appConfig.docsUrl,
          label: isAr ? "دليل الاستخدام" : "Docs",
          icon: BookOpen,
        },
        {
          href: appConfig.supportUrl,
          label: isAr ? "الدعم" : "Support",
          icon: MessageCircle,
        },
        { id: "about", label: isAr ? "حول التطبيق" : "About", icon: Info },
      ],
    },
  ];

  const itemClass = (active: boolean) =>
    cn(
      "flex h-9 shrink-0 cursor-pointer items-center gap-3 rounded-sm px-3 text-start text-sm font-medium transition-colors",
      active
        ? "bg-fill text-foreground"
        : "text-muted-foreground hover:bg-inset hover:text-foreground",
    );

  return (
    <div
      dir={copy.dir}
      className="flex h-[min(720px,calc(100vh-72px))] gap-2"
      data-testid="v2-settings-view"
    >
      <nav
        aria-label={copy.nav.settings}
        className="flex w-56 shrink-0 flex-col gap-2 p-2"
      >
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto">
          {groups.map((group) => (
            <div
              key={group.label}
              role="group"
              aria-label={group.label}
              className="flex flex-col gap-0.5"
            >
              <span
                aria-hidden="true"
                className="px-3 pt-1 pb-1.5 text-xs font-medium text-muted-foreground"
              >
                {group.label}
              </span>
              {group.items.map((item) => {
                const Icon = item.icon;
                if ("href" in item) {
                  return (
                    <a
                      key={item.href}
                      href={item.href}
                      target="_blank"
                      rel="noreferrer noopener"
                      className={itemClass(false)}
                    >
                      <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                      {item.label}
                      <ArrowUpRight
                        className="ms-auto h-3.5 w-3.5 shrink-0 rtl:-scale-x-100"
                        aria-hidden="true"
                      />
                    </a>
                  );
                }
                const active = activeTab === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-current={active ? "page" : undefined}
                    onClick={() => setActiveTab(item.id)}
                    className={itemClass(active)}
                  >
                    <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                    {item.label}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
        {/* Everything about versions lives behind this one button */}
        <button
          type="button"
          aria-current={activeTab === "updates" ? "page" : undefined}
          onClick={() => setActiveTab("updates")}
          className={cn(
            "flex shrink-0 cursor-pointer flex-col gap-1.5 rounded-md px-3 py-2.5 text-start transition-colors",
            newerVersion
              ? "v2-tint"
              : activeTab === "updates"
                ? "bg-fill"
                : "bg-inset hover:bg-fill",
          )}
        >
          <span className="flex w-full items-center justify-between gap-2">
            <ResslessLogo size="sm" />
            <Ltr className="text-2xs text-muted-foreground">v{appVersion}</Ltr>
          </span>
          <span
            className={cn(
              "text-2xs",
              newerVersion ? "font-medium text-ice" : "text-muted-foreground",
            )}
          >
            {newerVersion ? (
              <>
                {isAr ? "تحديث جديد متاح: " : "New update available: "}
                <Ltr>{newerVersion}</Ltr>
              </>
            ) : isAr ? (
              "التحديثات والإصدارات"
            ) : (
              "Releases & Updates"
            )}
          </span>
        </button>
      </nav>

      <div className="v2-card relative min-w-0 flex-1 rounded-xl">
        <Button
          variant="icon"
          size="sm"
          onClick={onClose}
          aria-label={copy.windowControls.closeLabel}
          className="absolute end-3 top-3 z-10"
        >
          <X className="h-4 w-4" aria-hidden="true" />
        </Button>
        <section className="h-full overflow-y-auto p-6 pe-14">
          {activeTab === "language" && (
            <div className="flex flex-col gap-5">
              <h3 className="text-lg font-semibold text-foreground">
                {languageLabel}
              </h3>
              <div className="v2-inset flex flex-wrap items-center justify-between gap-4 p-4">
                <div>
                  <h4 className="text-sm font-medium text-foreground">
                    {copy.settings.languageLabel}
                  </h4>
                  <p className="mt-0.5 text-xs text-muted-foreground">
                    {isAr
                      ? "تتغير لغة الواجهة واتجاهها فوراً."
                      : "Interface language and direction change instantly."}
                  </p>
                </div>
                <V2Segmented
                  label={copy.settings.languageLabel}
                  value={locale}
                  onChange={(next) => {
                    if (next !== locale) onToggleLocale();
                  }}
                  options={[
                    { id: "ar", label: "العربية" },
                    { id: "en", label: "English" },
                  ]}
                />
              </div>
            </div>
          )}

          {activeTab === "appearance" && (
            <div className="flex flex-col gap-5">
              <h3 className="text-lg font-semibold text-foreground">
                {appearanceLabel}
              </h3>
              <div className="v2-inset flex flex-wrap items-center justify-between gap-4 p-4">
                <div>
                  <h4 className="text-sm font-medium text-foreground">
                    {isAr ? "الوضع" : "Theme"}
                  </h4>
                  <p className="mt-0.5 text-xs text-muted-foreground">
                    {isAr
                      ? "يتغير فوراً ويبقى بعد إعادة التشغيل."
                      : "Changes instantly and stays after a restart."}
                  </p>
                </div>
                <V2Segmented
                  label={isAr ? "الوضع" : "Theme"}
                  value={colorMode}
                  onChange={onChangeColorMode}
                  options={[
                    { id: "dark", label: isAr ? "داكن" : "Dark" },
                    { id: "light", label: isAr ? "فاتح" : "Light" },
                  ]}
                />
              </div>
              <div className="v2-inset flex flex-wrap items-center justify-between gap-4 p-4">
                <div>
                  <h4 className="text-sm font-medium text-foreground">
                    {isAr ? "حركة الخلفية" : "Background motion"}
                  </h4>
                  <p className="mt-0.5 text-xs text-muted-foreground">
                    {isAr
                      ? "خلفية الصفحة الرئيسية. اختر «ثابتة» لو تفضّلها بدون حركة."
                      : "Home page background. Choose Still if you prefer no motion."}
                  </p>
                </div>
                <V2Segmented
                  label={isAr ? "حركة الخلفية" : "Background motion"}
                  value={backdropMotion ? "on" : "off"}
                  onChange={(next) => onChangeBackdropMotion(next === "on")}
                  options={[
                    { id: "on", label: isAr ? "متحركة" : "Moving" },
                    { id: "off", label: isAr ? "ثابتة" : "Still" },
                  ]}
                />
              </div>
              <p className="px-1 text-xs text-muted-foreground">
                {copy.settings.zoomHint}
              </p>
            </div>
          )}

          {/* Both stay mounted so typed keys and a running download survive */}
          <div hidden={activeTab !== "api-keys"}>
            <V2ApiKeysPanel locale={locale} />
          </div>
          <div hidden={activeTab !== "updates"}>
            <V2UpdatesPanel
              locale={locale}
              appVersion={appVersion}
              active={activeTab === "updates"}
            />
          </div>

          {activeTab === "storage" && (
            <div className="flex flex-col gap-3">
              {[
                [copy.storage.canonicalTitle, copy.storage.canonicalBody],
                [copy.storage.privacyTitle, copy.storage.privacyBody],
              ].map(([title, body]) => (
                <div key={title} className="v2-inset p-4">
                  <h3 className="text-sm font-semibold text-foreground">
                    {title}
                  </h3>
                  <p className="mt-1.5 max-w-prose text-sm text-muted-foreground">
                    {body}
                  </p>
                </div>
              ))}
            </div>
          )}

          {activeTab === "about" && (
            <div className="flex flex-col items-start gap-4">
              <ResslessLogo size="lg" />
              <p className="max-w-prose text-sm text-muted-foreground">
                {copy.subtitle}
              </p>
              <Ltr className="font-mono-code text-xs text-ice">
                v{appVersion}
                {dbSchemaVersion !== undefined && ` · DB v${dbSchemaVersion}`}
              </Ltr>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import {
  Database,
  Info,
  KeyRound,
  Languages,
  PackageCheck,
  X,
} from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import type { LocaleMessages } from "../../i18n/types";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { ResslessLogo } from "../../shared/brand/ResslessMark";
import { cn } from "../../shared/ui/cn";
import { V2ApiKeysPanel } from "./V2ApiKeysPanel";
import { V2Segmented } from "./V2Ui";
import { V2UpdatesPanel } from "./V2UpdatesPanel";

type SettingsTab = "general" | "api-keys" | "updates" | "storage" | "about";

interface V2SettingsViewProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  appVersion: string;
  /** Unknown until the local core answers. */
  dbSchemaVersion?: number;
  initialTab?: SettingsTab;
  onToggleLocale: () => void;
  onClose: () => void;
}

export function V2SettingsView({
  copy,
  locale,
  appVersion,
  dbSchemaVersion,
  initialTab = "general",
  onToggleLocale,
  onClose,
}: V2SettingsViewProps) {
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const isAr = locale === "ar";

  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);

  const categories: {
    id: SettingsTab;
    label: string;
    icon: typeof Languages;
  }[] = [
    {
      id: "general",
      label: isAr ? "عام واللغة" : "General & Language",
      icon: Languages,
    },
    {
      id: "api-keys",
      label: isAr ? "مفاتيح الـ API" : "API Keys",
      icon: KeyRound,
    },
    {
      id: "updates",
      label: isAr ? "التحديثات والإصدارات" : "Releases & Updates",
      icon: PackageCheck,
    },
    {
      id: "storage",
      label: isAr ? "التخزين والخصوصية" : "Storage & Privacy",
      icon: Database,
    },
    { id: "about", label: isAr ? "حول التطبيق" : "About", icon: Info },
  ];

  return (
    <div
      dir={copy.dir}
      className="flex h-[min(720px,calc(100vh-72px))] gap-2"
      data-testid="v2-settings-view"
    >
      <nav
        aria-label={copy.nav.settings}
        className="flex w-56 shrink-0 flex-col gap-1 p-2"
      >
        <span className="px-3 pt-2 pb-3 text-xs font-medium text-muted-foreground">
          {copy.nav.settings}
        </span>
        {categories.map((cat) => {
          const Icon = cat.icon;
          const active = activeTab === cat.id;
          return (
            <button
              key={cat.id}
              type="button"
              aria-current={active ? "page" : undefined}
              onClick={() => setActiveTab(cat.id)}
              className={cn(
                "flex h-10 cursor-pointer items-center gap-3 rounded-sm px-3 text-start text-sm font-medium transition-colors",
                active
                  ? "bg-fill text-foreground"
                  : "text-muted-foreground hover:bg-inset hover:text-foreground",
              )}
            >
              <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
              {cat.label}
            </button>
          );
        })}
        <div className="mt-auto flex items-center justify-between gap-2 rounded-md bg-inset px-3 py-2.5">
          <ResslessLogo size="sm" />
          <Ltr className="text-2xs text-muted-foreground">v{appVersion}</Ltr>
        </div>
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
          {activeTab === "general" && (
            <div className="flex flex-col gap-5">
              <h3 className="text-lg font-semibold text-foreground">
                {categories[0].label}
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

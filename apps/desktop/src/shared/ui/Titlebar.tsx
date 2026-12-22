import { useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Languages, Minus, Moon, Palette, Square, Sun, X } from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import {
  brandConfig,
  themePresets,
  type ThemeId,
} from "../../config/brand.config";
import type { LocaleMessages } from "../../i18n/types";
import { isTauriRuntime } from "../api/desktopApi";
import { ResslessLogo } from "../brand/ResslessMark";
import { Button } from "./Button";
import { Popover } from "./Surface";
import { cn } from "./cn";
import type { NavSection } from "./IconRail";

interface TitlebarProps {
  copy: LocaleMessages;
  locale: SupportedLocale;
  activeSection: NavSection;
  themeId: ThemeId;
  windowOpacity: number;
  onToggleLocale: () => void;
  onChangeTheme: (theme: ThemeId) => void;
  onChangeOpacity: (opacity: number) => void;
}

export function Titlebar({
  copy,
  locale,
  activeSection,
  themeId,
  windowOpacity,
  onToggleLocale,
  onChangeTheme,
  onChangeOpacity,
}: TitlebarProps) {
  const [studioOpen, setStudioOpen] = useState(false);
  const inTauri = isTauriRuntime();
  const isLightMode = themePresets[themeId].mode === "light";

  const sectionLabels: Record<NavSection, string> = {
    investigations: copy.nav.investigations,
    workspace: copy.nav.workspace,
    layers: copy.nav.layers,
    history: copy.nav.history,
    storage: copy.nav.storage,
    settings: copy.nav.settings,
  };

  const handleToggleLightDark = () => {
    onChangeTheme(isLightMode ? "ressless-dark" : "ressless-light");
  };

  const handleMinimize = () => {
    if (!inTauri) return;
    void getCurrentWindow().minimize();
  };

  const handleToggleMaximize = () => {
    if (!inTauri) return;
    void getCurrentWindow().toggleMaximize();
  };

  const handleClose = () => {
    if (!inTauri) return;
    void getCurrentWindow().close();
  };

  return (
    <header className="relative z-[var(--z-titlebar)] flex h-[var(--titlebar-height)] shrink-0 items-center justify-between gap-[var(--space-3)] border-b border-[var(--sidebar-border)] bg-[var(--chrome-bg)] px-[var(--space-4)] backdrop-blur-[var(--blur-md)]">
      {/* Start: Brand & Active Section */}
      <div
        data-tauri-drag-region
        className="flex items-center gap-[var(--space-3)] select-none"
      >
        <h1 className="m-0 flex items-center">
          <ResslessLogo size="sm" />
        </h1>
        <span className="type-caption text-[var(--muted-foreground)] opacity-45">
          /
        </span>
        <span className="type-label text-[var(--chart-4)]">
          {sectionLabels[activeSection]}
        </span>
      </div>

      {/* Center Drag Region */}
      <div data-tauri-drag-region className="h-full min-w-[24px] flex-1" />

      {/* End: Light/Dark Toggle, Appearance Studio, Language, Native Window Controls */}
      <div className="flex items-center gap-[var(--space-2)]">
        <Button
          variant="icon"
          size="sm"
          onClick={handleToggleLightDark}
          aria-label={
            isLightMode
              ? copy.settings.darkModeLabel
              : copy.settings.lightModeLabel
          }
          title={
            isLightMode
              ? copy.settings.darkModeLabel
              : copy.settings.lightModeLabel
          }
        >
          {isLightMode ? (
            <Moon
              className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
              aria-hidden="true"
            />
          ) : (
            <Sun
              className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
              aria-hidden="true"
            />
          )}
        </Button>

        <div className="relative">
          <Button
            variant={studioOpen ? "secondary" : "ghost"}
            size="sm"
            onClick={() => setStudioOpen((o) => !o)}
            aria-expanded={studioOpen}
            aria-label={copy.windowControls.themeStudioLabel}
            leftIcon={
              <Palette
                className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
                aria-hidden="true"
              />
            }
          >
            <span className="hidden sm:inline">
              {copy.windowControls.themeStudioLabel}
            </span>
          </Button>

          {studioOpen && (
            <Popover
              ariaLabel={copy.windowControls.themeStudioLabel}
              className="absolute end-0 top-[calc(var(--control-h-sm)+var(--space-2))]"
            >
              <div className="grid gap-[var(--space-2)]">
                <span className="type-label text-[var(--foreground)]">
                  {copy.settings.themeLabel}
                </span>
                <div className="grid grid-cols-2 gap-[var(--space-2)]">
                  {(Object.keys(themePresets) as ThemeId[]).map((id) => {
                    const preset = themePresets[id];
                    const selected = themeId === id;
                    return (
                      <button
                        key={id}
                        type="button"
                        onClick={() => onChangeTheme(id)}
                        aria-label={
                          locale === "ar" ? preset.nameAr : preset.nameEn
                        }
                        className={cn(
                          "flex items-center gap-[var(--space-2)] rounded-[var(--radius-sm)] border px-[var(--space-2)] py-[var(--space-2)] text-xs font-medium cursor-pointer transition-colors",
                          selected
                            ? "border-[var(--primary)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                            : "border-[var(--border)] bg-[var(--secondary)] text-[var(--muted-foreground)] hover:text-[var(--foreground)]",
                        )}
                      >
                        <span
                          className="h-3 w-3 shrink-0 rounded-full border border-white/20"
                          style={{ backgroundColor: preset.swatch }}
                          aria-hidden="true"
                        />
                        <span className="truncate">
                          {locale === "ar" ? preset.nameAr : preset.nameEn}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="grid gap-[var(--space-2)] border-t border-[var(--border)] pt-[var(--space-3)]">
                <div className="flex items-center justify-between">
                  <span className="type-caption text-[var(--muted-foreground)]">
                    {copy.settings.transparencyLabel}
                  </span>
                  <span className="type-metadata font-mono-code text-[var(--chart-4)]">
                    {Math.round(windowOpacity * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  aria-label={copy.settings.transparencyLabel}
                  min={brandConfig.minWindowOpacity}
                  max={brandConfig.maxWindowOpacity}
                  step={0.01}
                  value={windowOpacity}
                  onChange={(e) => onChangeOpacity(Number(e.target.value))}
                  className="w-full accent-[var(--primary)] cursor-pointer"
                />
              </div>
            </Popover>
          )}
        </div>

        <Button
          variant="outline"
          size="sm"
          onClick={onToggleLocale}
          aria-label={copy.switchLanguageLabel}
          leftIcon={
            <Languages
              className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
              aria-hidden="true"
            />
          }
        >
          <span>{copy.switchLanguageLabel}</span>
        </Button>

        {/* Native OS Window Controls */}
        <div className="ms-[var(--space-1)] flex items-center gap-[var(--space-1)] border-s border-[var(--sidebar-border)] ps-[var(--space-2)]">
          <Button
            variant="icon"
            size="sm"
            onClick={handleMinimize}
            aria-label={copy.windowControls.minimizeLabel}
          >
            <Minus className="h-3.5 w-3.5" aria-hidden="true" />
          </Button>
          <Button
            variant="icon"
            size="sm"
            onClick={handleToggleMaximize}
            aria-label={copy.windowControls.maximizeLabel}
          >
            <Square className="h-3 w-3" aria-hidden="true" />
          </Button>
          <Button
            variant="icon"
            size="sm"
            onClick={handleClose}
            aria-label={copy.windowControls.closeLabel}
            className="hover:bg-[var(--destructive)] hover:text-[var(--destructive-foreground)]"
          >
            <X className="h-3.5 w-3.5" aria-hidden="true" />
          </Button>
        </div>
      </div>
    </header>
  );
}

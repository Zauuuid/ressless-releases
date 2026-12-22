import {
  Languages,
  Palette,
  SlidersHorizontal,
  Sparkles,
  Type,
} from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import {
  brandConfig,
  themePresets,
  type ThemeId,
} from "../../config/brand.config";
import type { LocaleMessages } from "../../i18n/messages";
import { Button, Select, Surface } from "../../shared/ui";
import { cn } from "../../shared/ui/cn";

interface SettingsViewProps {
  copy: LocaleMessages["settings"];
  locale: SupportedLocale;
  switchLanguageLabel: string;
  themeId: ThemeId;
  windowOpacity: number;
  textScale: number;
  reducedMotion: boolean;
  onToggleLocale: () => void;
  onChangeTheme: (theme: ThemeId) => void;
  onChangeOpacity: (opacity: number) => void;
  onChangeTextScale: (scale: number) => void;
  onToggleReducedMotion: (enabled: boolean) => void;
}

export function SettingsView({
  copy,
  locale,
  switchLanguageLabel,
  themeId,
  windowOpacity,
  textScale,
  reducedMotion,
  onToggleLocale,
  onChangeTheme,
  onChangeOpacity,
  onChangeTextScale,
  onToggleReducedMotion,
}: SettingsViewProps) {
  return (
    <Surface variant="standard" padding="md" ariaLabel={copy.heading}>
      <h2 className="type-page-title m-0 text-[var(--foreground)]">
        {copy.heading}
      </h2>

      {/* Theme Picker */}
      <div className="spatial-inset grid gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-4)]">
        <div className="flex items-center gap-[var(--space-2)]">
          <Palette
            className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
            aria-hidden="true"
          />
          <strong className="type-subheading text-[var(--foreground)]">
            {copy.themeLabel}
          </strong>
        </div>
        <div className="flex flex-wrap gap-[var(--space-2)]">
          {(Object.keys(themePresets) as ThemeId[]).map((id) => {
            const preset = themePresets[id];
            const selected = themeId === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => onChangeTheme(id)}
                className={cn(
                  "type-label inline-flex items-center gap-[var(--space-2)] rounded-[var(--radius-full)] border px-[var(--space-3)] py-[var(--space-2)] cursor-pointer",
                  "transition-[background-color,border-color,color] duration-[var(--duration-fast)] ease-[var(--ease-standard)]",
                  selected
                    ? "border-[var(--primary)] bg-[var(--accent)] text-[var(--accent-foreground)]"
                    : "border-[var(--border)] bg-[var(--secondary)] text-[var(--muted-foreground)] hover:border-[var(--border-strong)] hover:text-[var(--foreground)]",
                )}
              >
                <span
                  className="h-3 w-3 rounded-full border border-white/20"
                  style={{ backgroundColor: preset.swatch }}
                  aria-hidden="true"
                />
                <span>{locale === "ar" ? preset.nameAr : preset.nameEn}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Live Window Transparency Slider */}
      <div className="spatial-inset grid gap-[var(--space-2)] rounded-[var(--radius-md)] p-[var(--space-4)]">
        <div className="flex items-center justify-between gap-[var(--space-3)]">
          <label
            htmlFor="settings-opacity-slider"
            className="type-subheading flex items-center gap-[var(--space-2)] text-[var(--foreground)]"
          >
            <SlidersHorizontal
              className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <span>{copy.transparencyLabel}</span>
          </label>
          <span className="type-metadata font-mono-code text-[var(--chart-4)]">
            {Math.round(windowOpacity * 100)}%
          </span>
        </div>
        <input
          id="settings-opacity-slider"
          type="range"
          min={brandConfig.minWindowOpacity}
          max={brandConfig.maxWindowOpacity}
          step={0.01}
          value={windowOpacity}
          onChange={(e) => onChangeOpacity(Number(e.target.value))}
          className="w-full accent-[var(--primary)] cursor-pointer"
        />
      </div>

      <div className="spatial-inset flex flex-wrap items-center justify-between gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-4)]">
        <div className="flex items-center gap-[var(--space-2)]">
          <Languages
            className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
            aria-hidden="true"
          />
          <div>
            <strong className="type-subheading block text-[var(--foreground)]">
              {copy.languageLabel}
            </strong>
            <div className="type-metadata text-[var(--muted-foreground)]">
              {locale.toUpperCase()}
            </div>
          </div>
        </div>
        <Button variant="secondary" size="sm" onClick={onToggleLocale}>
          {switchLanguageLabel}
        </Button>
      </div>

      <div className="spatial-inset grid gap-[var(--space-2)] rounded-[var(--radius-md)] p-[var(--space-4)]">
        <div className="flex flex-wrap items-center justify-between gap-[var(--space-3)]">
          <label
            className="type-subheading flex items-center gap-[var(--space-2)] text-[var(--foreground)]"
            htmlFor="text-scale-select"
          >
            <Type
              className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <span>{copy.textScaleLabel}</span>
          </label>
          <Select
            id="text-scale-select"
            size="sm"
            containerClassName="w-auto"
            value={textScale}
            onChange={(e) => onChangeTextScale(Number(e.target.value))}
          >
            {brandConfig.typography.allowedScales.map((scale) => (
              <option key={scale} value={scale}>
                {Math.round(scale * 100)}%
              </option>
            ))}
          </Select>
        </div>
        <p className="type-caption m-0 text-[var(--muted-foreground)]">
          {copy.zoomHint}
        </p>
      </div>

      <div className="spatial-inset flex flex-wrap items-center justify-between gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-4)]">
        <div className="flex items-center gap-[var(--space-2)]">
          <Sparkles
            className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
            aria-hidden="true"
          />
          <div>
            <strong className="type-subheading block text-[var(--foreground)]">
              {copy.reducedMotionLabel}
            </strong>
            <p className="type-caption m-0 text-[var(--muted-foreground)]">
              {copy.reducedMotionHint}
            </p>
          </div>
        </div>
        <input
          type="checkbox"
          aria-label={copy.reducedMotionLabel}
          checked={reducedMotion}
          onChange={(e) => onToggleReducedMotion(e.target.checked)}
          className="h-4 w-4 accent-[var(--primary)] cursor-pointer"
        />
      </div>

      <p className="type-caption m-0 text-[var(--muted-foreground)]">
        {copy.savedNotice}
      </p>
    </Surface>
  );
}

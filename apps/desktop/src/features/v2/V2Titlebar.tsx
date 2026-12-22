import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import { isTauriRuntime } from "../../shared/api/desktopApi";
import { ResslessMark } from "../../shared/brand/ResslessMark";

interface V2TitlebarProps {
  copy: LocaleMessages;
  stepLabel?: string;
}

const controlClass =
  "flex h-8 w-10 cursor-pointer items-center justify-center rounded-sm text-muted-foreground transition-colors hover:bg-fill hover:text-foreground";

export function V2Titlebar({ copy, stepLabel }: V2TitlebarProps) {
  return (
    <header
      data-tauri-drag-region
      className="v2-frame-text relative z-[var(--z-titlebar)] flex h-11 shrink-0 items-center select-none"
    >
      <div
        data-tauri-drag-region
        className="flex w-[66px] shrink-0 justify-center"
      >
        <ResslessMark size="md" className="pointer-events-none" />
      </div>
      <span
        data-tauri-drag-region
        className="min-w-0 flex-1 truncate text-xs text-muted-foreground"
      >
        {stepLabel}
      </span>

      {isTauriRuntime() && (
        <div className="flex items-center pe-2">
          <button
            type="button"
            onClick={() => void getCurrentWindow().minimize()}
            aria-label={copy.windowControls.minimizeLabel}
            className={controlClass}
          >
            <Minus className="h-4 w-4" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().toggleMaximize()}
            aria-label={copy.windowControls.maximizeLabel}
            className={controlClass}
          >
            <Square className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={() => void getCurrentWindow().close()}
            aria-label={copy.windowControls.closeLabel}
            className={`${controlClass} hover:bg-[var(--destructive)] hover:text-white!`}
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>
      )}
    </header>
  );
}

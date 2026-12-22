import { useState } from "react";
import { motion } from "framer-motion";
import {
  Compass,
  FolderSearch,
  HardDrive,
  History,
  Layers,
  Settings,
} from "lucide-react";
import { brandConfig } from "../../config/brand.config";
import type { LocaleMessages } from "../../i18n/types";
import { darwinSprings } from "./animation-config";
import { Surface } from "./Surface";
import { cn } from "./cn";

export type NavSection =
  | "investigations"
  | "workspace"
  | "layers"
  | "history"
  | "storage"
  | "settings";

interface IconRailProps {
  copy: LocaleMessages;
  activeSection: NavSection;
  onSelectSection: (section: NavSection) => void;
}

/**
 * Compact desktop navigation rail using dedicated Sidebar tokens (#111111 / #1e1e1e / #4f6c56).
 * Active selection uses neutral elevated surface + restrained primary green edge pill.
 */
export function IconRail({
  copy,
  activeSection,
  onSelectSection,
}: IconRailProps) {
  const [hoveredId, setHoveredId] = useState<NavSection | null>(null);

  const navItems: {
    id: NavSection;
    label: string;
    Icon: typeof FolderSearch;
  }[] = [
    {
      id: "investigations",
      label: copy.nav.investigations,
      Icon: FolderSearch,
    },
    { id: "workspace", label: copy.nav.workspace, Icon: Compass },
    { id: "layers", label: copy.nav.layers, Icon: Layers },
    { id: "history", label: copy.nav.history, Icon: History },
    { id: "storage", label: copy.nav.storage, Icon: HardDrive },
    { id: "settings", label: copy.nav.settings, Icon: Settings },
  ];

  return (
    <aside
      aria-label={brandConfig.appName}
      className="relative z-[var(--z-rail)] flex shrink-0 items-center justify-center border-b border-[var(--sidebar-border)] bg-[var(--sidebar)] px-[var(--space-3)] py-[var(--space-2)] md:w-[var(--rail-width)] md:flex-col md:justify-start md:border-b-0 md:border-e md:px-0 md:py-[var(--space-4)]"
    >
      <nav aria-label={brandConfig.appName}>
        <ul className="m-0 flex list-none flex-row items-center gap-[var(--space-2)] p-0 md:flex-col">
          {navItems.map(({ id, label, Icon }) => {
            const isActive = activeSection === id;
            const showTooltip = hoveredId === id;

            return (
              <li
                key={id}
                className="relative flex items-center justify-center"
              >
                {/* Restrained primary green edge indicator */}
                {isActive && (
                  <motion.span
                    layoutId="rail-edge-pill"
                    transition={darwinSprings.snappy}
                    aria-hidden="true"
                    className="hidden md:block absolute -start-[var(--space-3)] h-6 w-1 rounded-e-full bg-[var(--sidebar-primary)]"
                  />
                )}

                <button
                  type="button"
                  aria-label={label}
                  aria-current={isActive ? "page" : undefined}
                  onClick={() => onSelectSection(id)}
                  onMouseEnter={() => setHoveredId(id)}
                  onMouseLeave={() => setHoveredId(null)}
                  onFocus={() => setHoveredId(id)}
                  onBlur={() => setHoveredId(null)}
                  className={cn(
                    "relative flex h-[var(--nav-item-size)] w-[var(--nav-item-size)] items-center justify-center rounded-[var(--radius-md)] border cursor-pointer",
                    "transition-[background-color,border-color,color] duration-[var(--duration-fast)] ease-[var(--ease-standard)]",
                    "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--sidebar-ring)]",
                    isActive
                      ? "border-[var(--primary)]/50 bg-[var(--sidebar-accent)] text-[var(--sidebar-accent-foreground)] shadow-[var(--elevation-1)]"
                      : "border-transparent bg-transparent text-[var(--sidebar-foreground)]/65 hover:border-[var(--border)] hover:bg-[var(--sidebar-accent)] hover:text-[var(--sidebar-accent-foreground)]",
                  )}
                >
                  <Icon
                    size={brandConfig.icons.md}
                    strokeWidth={brandConfig.icons.strokeWidth}
                    aria-hidden="true"
                  />
                </button>

                {showTooltip && (
                  <div
                    role="tooltip"
                    className="pointer-events-none hidden md:block absolute start-[calc(var(--nav-item-size)+var(--space-4))] z-[var(--z-tooltip)] whitespace-nowrap"
                  >
                    <Surface
                      as="div"
                      variant="popover"
                      padding="sm"
                      className="px-[var(--space-3)] py-[var(--space-1)]"
                    >
                      <span className="type-label text-[var(--popover-foreground)]">
                        {label}
                      </span>
                    </Surface>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      </nav>
    </aside>
  );
}

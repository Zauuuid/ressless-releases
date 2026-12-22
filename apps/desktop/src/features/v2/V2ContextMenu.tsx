import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cn } from "../../shared/ui/cn";

export interface V2ContextMenuItem {
  id: string;
  label: string;
  icon?: ReactNode;
  danger?: boolean;
  onSelect: () => void;
}

interface V2ContextMenuProps {
  open: boolean;
  x: number;
  y: number;
  dir: "rtl" | "ltr";
  items: V2ContextMenuItem[];
  onClose: () => void;
}

const MENU_WIDTH = 270;
const ITEM_HEIGHT = 40;
const MENU_PADDING = 16;
const VIEWPORT_MARGIN = 8;

export function V2ContextMenu({
  open,
  x,
  y,
  dir,
  items,
  onClose,
}: V2ContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);

  // Keyboard users land in the menu and go back to where they were.
  useEffect(() => {
    if (!open) return;
    const opener = document.activeElement as HTMLElement | null;
    menuRef.current?.querySelector("button")?.focus();
    return () => opener?.focus?.();
  }, [open]);

  useEffect(() => {
    if (!open) return;

    const handleMouseDown = (e: MouseEvent) => {
      if (e.button === 2) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('[data-testid="v2-context-menu"]')) return;
      onClose();
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
        return;
      }
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      e.preventDefault();
      const items = [
        ...(menuRef.current?.querySelectorAll<HTMLButtonElement>("button") ??
          []),
      ];
      const at = items.indexOf(document.activeElement as HTMLButtonElement);
      const step = e.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    };

    const handleClose = () => {
      onClose();
    };

    window.addEventListener("mousedown", handleMouseDown);
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("scroll", handleClose, true);
    window.addEventListener("resize", handleClose);
    window.addEventListener("blur", handleClose);

    return () => {
      window.removeEventListener("mousedown", handleMouseDown);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("scroll", handleClose, true);
      window.removeEventListener("resize", handleClose);
      window.removeEventListener("blur", handleClose);
    };
  }, [open, onClose]);

  if (!open || items.length === 0) return null;

  const estimatedHeight = items.length * ITEM_HEIGHT + MENU_PADDING;
  const maxLeft = Math.max(
    VIEWPORT_MARGIN,
    window.innerWidth - MENU_WIDTH - VIEWPORT_MARGIN,
  );
  const maxTop = Math.max(
    VIEWPORT_MARGIN,
    window.innerHeight - estimatedHeight - VIEWPORT_MARGIN,
  );
  const left = Math.min(Math.max(VIEWPORT_MARGIN, x), maxLeft);
  const top = Math.min(Math.max(VIEWPORT_MARGIN, y), maxTop);

  const menuNode = (
    <div
      ref={menuRef}
      role="menu"
      dir={dir}
      data-testid="v2-context-menu"
      style={{ left, top, width: MENU_WIDTH }}
      onContextMenu={(e) => e.preventDefault()}
      className="v2-theme fixed z-[var(--z-popover)] rounded-xl border border-line-strong bg-[var(--modal-bg)] p-1.5 text-foreground shadow-[var(--elevation-4)] backdrop-blur-xl"
    >
      <div className="flex flex-col gap-0.5">
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            role="menuitem"
            onClick={(e) => {
              e.stopPropagation();
              item.onSelect();
              onClose();
            }}
            className={cn(
              "flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-3 py-2 text-start text-xs font-medium transition",
              item.danger
                ? "text-danger hover:bg-danger/15"
                : "hover:bg-fill-strong",
            )}
          >
            {item.icon && <span className="shrink-0">{item.icon}</span>}
            <span className="truncate">{item.label}</span>
          </button>
        ))}
      </div>
    </div>
  );

  if (typeof document !== "undefined") {
    return createPortal(menuNode, document.body);
  }
  return menuNode;
}

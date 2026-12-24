import { useRef, useState, type ReactNode } from "react";

import { menuAskedFromKeys } from "./menuKeys";
import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";
import { useKeptOnScreen, type MenuAt } from "./useKeptOnScreen";

const closesOnTab = (onClose: () => void) => (event: React.KeyboardEvent) => {
  if (event.key !== "Tab") return;
  event.preventDefault();
  onClose();
};

interface MenuPanelProps {
  label: string;
  at: MenuAt;
  className: string;
  onClose(): void;
  children: ReactNode;
}

export function MenuPanel({ label, at, className, onClose, children }: MenuPanelProps) {
  const menu = useRef<HTMLDivElement>(null);
  const place = useKeptOnScreen(menu, at);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={label}
      className={className}
      style={{ position: "fixed", left: place.left, top: place.top }}
      onKeyDown={(event) => {
        movesBetweenItems(event);
        closesOnTab(onClose)(event);
        event.stopPropagation();
      }}
      onMouseDown={(event) => event.stopPropagation()}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      {children}
    </div>
  );
}

export function useMenuOpener(isRenaming: boolean, anchor: string) {
  const [at, setAt] = useState<MenuAt | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  return {
    at,
    openAtPointer(event: React.MouseEvent<HTMLElement>) {
      if (isRenaming) return;
      event.preventDefault();
      opener.current = null;
      setAt({ x: event.clientX, y: event.clientY });
    },
    openFromKeys(event: React.KeyboardEvent<HTMLElement>) {
      if (isRenaming) return;
      const asked = menuAskedFromKeys(event, () => event.currentTarget.querySelector(anchor));
      if (asked === null) return;
      opener.current = event.target as HTMLElement;
      setAt(asked);
    },
    close() {
      setAt(null);
      opener.current?.focus();
    },
  };
}

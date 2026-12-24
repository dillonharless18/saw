import { useRef } from "react";

import { movesBetweenItems, useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "./menuFocus";
import { useKeptOnScreen, type MenuAt } from "./useKeptOnScreen";

export interface CustomizeMenuProps {
  at: MenuAt;
  label: string;
  item: string;
  onCustomize(): void;
  onClose(): void;
}

export function CustomizeMenu({ at, label, item, onCustomize, onClose }: CustomizeMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const place = useKeptOnScreen(menu, at);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={label}
      className="clip-menu"
      style={{ position: "fixed", left: place.left, top: place.top }}
      onKeyDown={(event) => {
        movesBetweenItems(event);
        if (event.key === "Tab") {
          event.preventDefault();
          onClose();
        }
        event.stopPropagation();
      }}
      onMouseDown={(event) => event.stopPropagation()}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onCustomize();
        }}
      >
        {item}
      </button>
    </div>
  );
}

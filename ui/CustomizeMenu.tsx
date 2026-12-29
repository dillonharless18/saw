import { MenuPanel } from "./MenuPanel";
import type { MenuAt } from "./useKeptOnScreen";

export interface CustomizeMenuProps {
  at: MenuAt;
  label: string;
  item: string;
  onCustomize(): void;
  onClose(): void;
}

export function CustomizeMenu({ at, label, item, onCustomize, onClose }: CustomizeMenuProps) {
  return (
    <MenuPanel label={label} at={at} className="clip-menu" onClose={onClose}>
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
    </MenuPanel>
  );
}

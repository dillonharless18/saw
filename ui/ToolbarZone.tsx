import type { ReactNode } from "react";

export function ToolbarZone({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={name} className="toolbar-zone">
      {children}
    </div>
  );
}

export function ToolbarSlot({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={name} className="toolbar-slot">
      {children}
    </div>
  );
}

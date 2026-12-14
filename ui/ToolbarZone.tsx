import type { ReactNode } from "react";

interface Named {
  name: string;
  children: ReactNode;
}

const toolbarGroup =
  (className: string) =>
  ({ name, children }: Named) => (
    <div role="group" aria-label={name} className={className}>
      {children}
    </div>
  );

export const ToolbarZone = toolbarGroup("toolbar-zone");

export const ToolbarSlot = toolbarGroup("toolbar-slot");

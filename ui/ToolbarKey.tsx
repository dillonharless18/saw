import { TOOLBAR_KEYS, type ToolbarCommand } from "./appKeys";

export function ToolbarKey({ command }: { command: ToolbarCommand }) {
  return (
    <span className="toolbar-key" aria-hidden="true">
      {TOOLBAR_KEYS[command]}
    </span>
  );
}

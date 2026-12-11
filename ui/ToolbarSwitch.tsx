import { TOOLBAR_KEYS, withKey, type ToolbarCommand } from "./appKeys";
import { ToolbarKey } from "./ToolbarKey";

export interface SwitchWords {
  label: string;
  whenOn: string;
  whenOff: string;
  command?: ToolbarCommand;
}

const titleOf = (words: SwitchWords, on: boolean) => {
  const title = on ? words.whenOn : words.whenOff;
  return words.command ? withKey(title, words.command) : title;
};

export function ToolbarSwitch({ words, on, onToggle }: { words: SwitchWords; on: boolean; onToggle: () => void }) {
  const { command } = words;
  return (
    <button
      type="button"
      className="quiet toolbar-switch"
      aria-pressed={on}
      aria-keyshortcuts={command && TOOLBAR_KEYS[command]}
      title={titleOf(words, on)}
      onClick={onToggle}
    >
      {words.label}
      {command && <ToolbarKey command={command} />}
    </button>
  );
}

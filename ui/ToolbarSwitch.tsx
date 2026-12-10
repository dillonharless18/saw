export interface SwitchWords {
  label: string;
  whenOn: string;
  whenOff: string;
}

export function ToolbarSwitch({ words, on, onToggle }: { words: SwitchWords; on: boolean; onToggle: () => void }) {
  return (
    <button type="button" className="quiet toolbar-switch" aria-pressed={on} title={on ? words.whenOn : words.whenOff} onClick={onToggle}>
      {words.label}
    </button>
  );
}

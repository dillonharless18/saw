import { SOUNDS_IN_USE_KEY, withKeyNamed } from "../appKeys";
import { Switch } from "../trackMixControls";

export const SOUNDS_IN_USE_NAME = "Show Only Sounds in Use";

function RowsClosingUp() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M5.5 1.5 8 4l2.5-2.5" />
      <path d="M3 6.75h10M3 9.25h10" />
      <path d="M5.5 14.5 8 12l2.5 2.5" />
    </svg>
  );
}

export function SoundsInUseSwitch({ on, onFlip }: { on: boolean; onFlip(): void }) {
  return (
    <div className="sounds-in-use">
      <Switch label={<RowsClosingUp />} fullName={SOUNDS_IN_USE_NAME} on={on} title={withKeyNamed(SOUNDS_IN_USE_NAME, SOUNDS_IN_USE_KEY)} keyShortcut={SOUNDS_IN_USE_KEY} onFlip={onFlip} />
    </div>
  );
}

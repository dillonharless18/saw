import type { KeyboardName } from "./bridge";
import { keyboardLabel, keyboardsTitle } from "./keyboardLabel";

export function KeyboardStatus({ opened }: { opened: readonly KeyboardName[] }) {
  return (
    <p role="status" aria-label="MIDI keyboard" className="muted" style={{ margin: 0 }} title={keyboardsTitle(opened)}>
      {keyboardLabel(opened)}
    </p>
  );
}

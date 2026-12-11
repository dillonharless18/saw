import { useEffect, useState } from "react";

import type { Bridge, MicHeardView } from "./bridge";
import { pitchName } from "./pianoRoll/noteText";

const QUIETEST_DBFS = -60;

export const levelShown = (level: number): number => {
  const decibels = 20 * Math.log10(level);
  return Math.min(1, Math.max(0, (decibels - QUIETEST_DBFS) / -QUIETEST_DBFS));
};

export function MicReadout({ bridge, takeUnderway }: { bridge: Pick<Bridge, "onMicHeard">; takeUnderway: boolean }) {
  const [heard, setHeard] = useState<MicHeardView | null>(null);

  useEffect(() => {
    setHeard(null);
    return takeUnderway ? bridge.onMicHeard(setHeard) : undefined;
  }, [bridge, takeUnderway]);

  if (!takeUnderway || heard === null) return null;
  return (
    <div role="group" aria-label="Mic hears" style={{ display: "flex", alignItems: "center", gap: 6 }}>
      <meter aria-label="Mic level" min={0} max={1} value={levelShown(heard.level)} style={{ width: 64 }} />
      <span role="status" aria-label="Note heard" style={{ minWidth: "3ch", fontVariantNumeric: "tabular-nums" }}>
        {heard.pitch === null ? "" : pitchName(heard.pitch)}
      </span>
    </div>
  );
}

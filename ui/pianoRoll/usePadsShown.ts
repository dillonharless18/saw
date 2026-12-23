import { useMemo, useState } from "react";

import { padsShown, rowsKeptAfter, type RowsAsked, type RowsKept } from "./padsInUse";

export function usePadsShown<P extends { pitch: number }>(pads: readonly P[] | null, { on, trackId, pitchesHit }: Omit<RowsAsked, "padPitches">): readonly P[] | null {
  const [kept, setKept] = useState<RowsKept | null>(null);
  const padPitches = useMemo(() => pads?.map((pad) => pad.pitch) ?? null, [pads]);
  const keptNow = useMemo(() => (padPitches ? rowsKeptAfter(kept, { on, trackId, padPitches, pitchesHit }) : null), [kept, on, trackId, padPitches, pitchesHit]);
  if (keptNow !== kept) setKept(keptNow);
  return useMemo(() => pads && padsShown(pads, keptNow), [pads, keptNow]);
}

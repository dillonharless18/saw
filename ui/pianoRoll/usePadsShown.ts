import { useMemo, useState } from "react";

import { padsShown, rowsKeptAfter, type RowsAsked, type RowsKept } from "./padsInUse";

export function usePadsShown<P extends { pitch: number }>(pads: readonly P[] | null, asked: Omit<RowsAsked, "padPitches">): readonly P[] | null {
  const [kept, setKept] = useState<RowsKept | null>(null);
  const keptNow = pads ? rowsKeptAfter(kept, { ...asked, padPitches: pads.map((pad) => pad.pitch) }) : null;
  if (keptNow !== kept) setKept(keptNow);
  return useMemo(() => pads && padsShown(pads, keptNow), [pads, keptNow]);
}

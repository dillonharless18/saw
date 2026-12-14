import { useState } from "react";

import type { NoteView } from "../bridge";
import { samePitchRange, stablePitchRange, type PitchRange } from "./geometry";

export function useSteadyPianoRange(onPads: boolean, notes: readonly NoteView[], home: PitchRange | null): PitchRange {
  const [pianoRange, setPianoRange] = useState<PitchRange>(() => stablePitchRange(null, onPads ? [] : notes, home));
  const [fittedHome, setFittedHome] = useState(home);
  const elsewhere = !samePitchRange(fittedHome, home);
  if (elsewhere) setFittedHome(home);
  const nextRange = onPads ? pianoRange : stablePitchRange(elsewhere ? null : pianoRange, notes, home);
  if (!samePitchRange(nextRange, pianoRange)) setPianoRange(nextRange);
  return pianoRange;
}

import type { Key } from "../voicing/rewrites";
import { degreeOf, hasMinorThird, isDominantChord, isTonicChord, SUPERTONIC } from "./degrees";
import type { PlacedChord } from "./progression";

export type Cadence = { kind: "authentic"; from: PlacedChord; to: PlacedChord } | { kind: "half"; on: PlacedChord };

const TWO_FIVE_ONE = 3;

export function cadenceAtTheEnd(progression: readonly PlacedChord[], key: Key): Cadence | null {
  const last = progression.at(-1);
  const before = progression.at(-2);
  if (!last || !before) return null;
  if (isDominantChord(before.chord, key) && isTonicChord(last.chord, key)) return { kind: "authentic", from: before, to: last };
  if (isDominantChord(last.chord, key) && !isDominantChord(before.chord, key)) return { kind: "half", on: last };
  return null;
}

const isTwo = (placed: PlacedChord, key: Key) => degreeOf(placed.chord, key) === SUPERTONIC && hasMinorThird(placed.chord);

export function twoFiveOnes(progression: readonly PlacedChord[], key: Key): PlacedChord[][] {
  return progression
    .map((_, at) => progression.slice(at, at + TWO_FIVE_ONE))
    .filter((three) => three.length === TWO_FIVE_ONE && isTwo(three[0], key) && isDominantChord(three[1].chord, key) && isTonicChord(three[2].chord, key));
}

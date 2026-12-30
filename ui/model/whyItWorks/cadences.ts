import type { Key } from "../voicing/rewrites";
import { isDominantChord, isDominantSeventh, isTonicChord, isTonicSeventhOrSixth, isTwoSeventh } from "./degrees";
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

export function twoFiveOnes(progression: readonly PlacedChord[], key: Key): PlacedChord[][] {
  return progression
    .map((_, at) => progression.slice(at, at + TWO_FIVE_ONE))
    .filter((three) => three.length === TWO_FIVE_ONE && isTwoSeventh(three[0].chord, key) && isDominantSeventh(three[1].chord, key) && isTonicSeventhOrSixth(three[2].chord, key));
}

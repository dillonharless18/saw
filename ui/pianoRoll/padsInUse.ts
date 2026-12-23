export interface RowsKept {
  trackId: number | null;
  pitches: readonly number[];
}

export interface RowsAsked {
  on: boolean;
  trackId: number | null;
  padPitches: readonly number[];
  pitchesHit: readonly number[];
}

const sameList = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((each, at) => each === b[at]);

function rowsFromScratch({ trackId, padPitches, pitchesHit }: RowsAsked): RowsKept {
  const hit = new Set(pitchesHit);
  const inUse = padPitches.filter((pitch) => hit.has(pitch));
  return { trackId, pitches: inUse.length > 0 ? inUse : padPitches };
}

function rowsWithNewHits(kept: RowsKept, { padPitches, pitchesHit }: RowsAsked): RowsKept {
  const shown = new Set([...kept.pitches, ...pitchesHit]);
  const pitches = padPitches.filter((pitch) => shown.has(pitch));
  return sameList(pitches, kept.pitches) ? kept : { ...kept, pitches };
}

export function rowsKeptAfter(kept: RowsKept | null, asked: RowsAsked): RowsKept | null {
  if (!asked.on) return null;
  return kept && kept.trackId === asked.trackId ? rowsWithNewHits(kept, asked) : rowsFromScratch(asked);
}

export function padsShown<P extends { pitch: number }>(pads: readonly P[], kept: RowsKept | null): readonly P[] {
  return kept ? pads.filter((pad) => kept.pitches.includes(pad.pitch)) : pads;
}

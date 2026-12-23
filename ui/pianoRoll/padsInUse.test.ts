import { describe, expect, it } from "vitest";

import { padsShown, rowsKeptAfter, type RowsAsked } from "./padsInUse";

const KICK = 36;
const RIM = 37;
const SNARE = 38;
const CLOSED_HAT = 42;
const CRASH = 49;
const KIT = [KICK, RIM, SNARE, CLOSED_HAT, CRASH];
const DRUMS = 2;
const MORE_DRUMS = 3;

const pad = (pitch: number) => ({ pitch, name: `pad ${pitch}` });
const KIT_PADS = KIT.map(pad);

const asked = (more: Partial<RowsAsked>): RowsAsked => ({ on: true, trackId: DRUMS, padPitches: KIT, pitchesHit: [], ...more });

const shownAfter = (...steps: Partial<RowsAsked>[]) => {
  const kept = steps.reduce<ReturnType<typeof rowsKeptAfter>>((soFar, step) => rowsKeptAfter(soFar, asked(step)), null);
  return padsShown(KIT_PADS, kept).map((each) => each.pitch);
};

describe("Show Only Sounds in Use", () => {
  it("off, every pad has its row", () => {
    expect(shownAfter({ on: false, pitchesHit: [KICK] })).toEqual(KIT);
  });

  it("on, only the pads with a hit have a row, in the kit's order", () => {
    expect(shownAfter({ pitchesHit: [CLOSED_HAT, KICK, KICK] })).toEqual([KICK, CLOSED_HAT]);
  });

  it("a drum track with no hits shows every row, so the editor is never empty", () => {
    expect(shownAfter({ pitchesHit: [] })).toEqual(KIT);
  });

  it("a hit arriving on a hidden pad gives it its row, in its place", () => {
    expect(shownAfter({ pitchesHit: [KICK, CRASH] }, { pitchesHit: [KICK, CRASH, SNARE] })).toEqual([KICK, SNARE, CRASH]);
  });

  it("a row stays when its last hit goes, so the rows do not jump while you edit", () => {
    expect(shownAfter({ pitchesHit: [KICK, SNARE] }, { pitchesHit: [KICK] })).toEqual([KICK, SNARE]);
  });

  it("the first hit drawn on an empty drum track leaves every row where it was", () => {
    expect(shownAfter({ pitchesHit: [] }, { pitchesHit: [SNARE] })).toEqual(KIT);
  });

  it("switching it off and on again works the rows out afresh", () => {
    expect(shownAfter({ pitchesHit: [KICK, SNARE] }, { on: false, pitchesHit: [KICK] }, { pitchesHit: [KICK] })).toEqual([KICK]);
  });

  it("showing another drum track works the rows out for that track", () => {
    expect(shownAfter({ pitchesHit: [KICK, SNARE] }, { trackId: MORE_DRUMS, pitchesHit: [CRASH] })).toEqual([CRASH]);
  });

  it("a hit off the kit's pads adds no row", () => {
    expect(shownAfter({ pitchesHit: [KICK, 60] })).toEqual([KICK]);
  });

  it("keeps the same rows object while nothing changes, so nothing is drawn again", () => {
    const kept = rowsKeptAfter(null, asked({ pitchesHit: [KICK] }));
    expect(rowsKeptAfter(kept, asked({ pitchesHit: [KICK] }))).toBe(kept);
  });

  it("hands back the very pad list it was given while every pad shows", () => {
    expect(padsShown(KIT_PADS, null)).toBe(KIT_PADS);
  });
});

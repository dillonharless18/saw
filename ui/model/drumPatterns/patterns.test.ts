import { describe, expect, it } from "vitest";

import { patternHits, PATTERN_IDS, type PadWord, type PatternId, type Struck } from "./patterns";

const FOUR_FOUR = { numerator: 4, denominator: 4 };
const BAR = 3840;
const SIXTEENTH = 240;

const struck = (id: PatternId, bars: number): Struck[] => {
  const written = patternHits(id, bars, FOUR_FOUR);
  if ("refusal" in written) throw new Error(written.refusal);
  return written.request;
};

const inTheBar = (tick: number) => tick % BAR;
const onStep = (step: number) => (step - 1) * SIXTEENTH;
const barOf = (tick: number) => Math.floor(tick / BAR) + 1;

const heard = (id: PatternId, pad: PadWord, bar = 1, bars = bar) =>
  struck(id, bars)
    .filter((hit) => hit.pad === pad && barOf(hit.tick) === bar)
    .map((hit) => [inTheBar(hit.tick), hit.velocity]);

const at = (velocity: number, ...steps: number[]) => steps.map((step) => [onStep(step), velocity]);
const one = (step: number, velocity: number) => [onStep(step), velocity];

describe("four on the floor, as Future Music's classic house lesson programs it", () => {
  it("has a kick and a closed hat on every beat, an open hat between them and a clap on 2 and 4", () => {
    expect(heard("four_on_the_floor", "kick")).toEqual(at(100, 1, 5, 9, 13));
    expect(heard("four_on_the_floor", "closed-hat")).toEqual(at(100, 1, 5, 9, 13));
    expect(heard("four_on_the_floor", "open-hat")).toEqual(at(100, 3, 7, 11, 15));
    expect(heard("four_on_the_floor", "clap")).toEqual(at(100, 5, 13));
    expect(new Set(struck("four_on_the_floor", 1).map((hit) => hit.pad))).toEqual(new Set(["kick", "closed-hat", "open-hat", "clap"]));
  });
});

describe("dembow, as Future Music's reggaeton lesson programs it", () => {
  it("has a kick on every beat, the snare on 4 7 10 12 15, a clap doubling the 4 and a hat on the beats", () => {
    expect(heard("dembow", "kick")).toEqual(at(100, 1, 5, 9, 13));
    expect(heard("dembow", "snare")).toEqual(at(100, 4, 7, 10, 12, 15));
    expect(heard("dembow", "clap")).toEqual(at(100, 4));
    expect(heard("dembow", "closed-hat")).toEqual(at(100, 1, 5, 9, 13));
    expect(new Set(struck("dembow", 1).map((hit) => hit.pad))).toEqual(new Set(["kick", "snare", "clap", "closed-hat"]));
  });
});

describe("one drop, as Computer Music's lesson programs it", () => {
  const SWUNG_AND = Math.round((2 * 480 * 66) / 100);

  it("leaves beat 1 empty and puts the kick and the snare (for the sidestick) together on beat 3", () => {
    expect(heard("one_drop", "kick")).toEqual(at(127, 9));
    expect(heard("one_drop", "snare")).toEqual(at(127, 9));
  });

  it("plays the hats on every 8th but the first, swung at 66 %, with an open hat leading into the next bar", () => {
    const swung = (beat: number) => (beat - 1) * 960 + SWUNG_AND;
    expect(heard("one_drop", "closed-hat")).toEqual([
      [swung(1), 90],
      one(5, 120),
      [swung(2), 90],
      one(9, 120),
      [swung(3), 90],
      one(13, 120),
    ]);
    expect(heard("one_drop", "open-hat")).toEqual([[swung(4), 100]]);
  });
});

describe("boom bap, as Attack Magazine's 90s boom bap lesson programs it", () => {
  const LATE = Math.round((2 * 480 * 57) / 100) - 480;
  const late = (step: number, velocity: number) => [onStep(step) + LATE, velocity];

  it("has a four-bar kick with soft hits between, the 8th 'ands' swung at 57 %", () => {
    expect(heard("boom_bap", "kick", 1, 4)).toEqual([one(1, 110), one(6, 57), one(10, 14), late(11, 116)]);
    expect(heard("boom_bap", "kick", 2, 4)).toEqual([late(3, 110), late(11, 110)]);
    expect(heard("boom_bap", "kick", 3, 4)).toEqual([late(3, 110), late(11, 116)]);
    expect(heard("boom_bap", "kick", 4, 4)).toEqual([late(3, 110), one(10, 47), late(11, 116), late(15, 47)]);
  });

  it("has the snare on 2 and 4 with a ghost before bars 3 and 1, and a clap on 4", () => {
    for (const bar of [1, 3]) expect(heard("boom_bap", "snare", bar, 4)).toEqual(at(76, 5, 13));
    for (const bar of [2, 4]) expect(heard("boom_bap", "snare", bar, 4)).toEqual([one(5, 76), one(13, 76), one(16, 22)]);
    for (const bar of [1, 2, 3, 4]) expect(heard("boom_bap", "clap", bar, 4)).toEqual(at(76, 13));
  });

  it("has straight 8th hats, loud on the beat and soft between, and an open hat on beat 4 of bars 2 and 4", () => {
    const hats = [one(1, 107), one(3, 41), one(5, 107), one(7, 51), one(9, 107), one(11, 41), one(13, 107), one(15, 23)];
    for (const bar of [1, 3]) expect(heard("boom_bap", "closed-hat", bar, 4)).toEqual(hats);
    for (const bar of [2, 4]) expect(heard("boom_bap", "closed-hat", bar, 4)).toEqual(hats.filter(([tick]) => tick !== onStep(13)));
    for (const bar of [2, 4]) expect(heard("boom_bap", "open-hat", bar, 4)).toEqual(at(107, 13));
    for (const bar of [1, 3]) expect(heard("boom_bap", "open-hat", bar, 4)).toEqual([]);
  });
});

describe("trap hats, as Future Music's hip-hop, trap and grime lesson programs them", () => {
  it("lays 8th hats over a half-time kick and snare, with 16ths ending bar 1", () => {
    expect(heard("trap_hats", "kick", 1, 2)).toEqual(at(100, 1, 7, 13));
    expect(heard("trap_hats", "snare", 1, 2)).toEqual(at(100, 9));
    expect(heard("trap_hats", "closed-hat", 1, 2)).toEqual(at(100, 1, 3, 5, 7, 9, 11, 13, 15, 16));
  });

  it("ends bar 2 with a roll of four 32nds and two 16ths, its triplet written as one 8th", () => {
    expect(heard("trap_hats", "kick", 2, 2)).toEqual(at(100, 5));
    expect(heard("trap_hats", "snare", 2, 2)).toEqual(at(100, 9));
    expect(heard("trap_hats", "closed-hat", 2, 2)).toEqual(at(100, 1, 3, 5, 7, 9, 11, 13, 13.5, 14, 14.5, 15, 16));
  });

  it("writes each hit of the roll a 32nd long, so none runs into the next, and every other hit a 16th long", () => {
    const roll = struck("trap_hats", 2).filter((hit) => barOf(hit.tick) === 2 && hit.pad === "closed-hat" && inTheBar(hit.tick) >= onStep(13));
    expect(roll.map((hit) => [inTheBar(hit.tick), hit.lengthTicks])).toEqual([
      [onStep(13), SIXTEENTH / 2],
      [onStep(13.5), SIXTEENTH / 2],
      [onStep(14), SIXTEENTH / 2],
      [onStep(14.5), SIXTEENTH / 2],
      [onStep(15), SIXTEENTH],
      [onStep(16), SIXTEENTH],
    ]);
    expect(struck("dembow", 1).every((hit) => hit.lengthTicks === SIXTEENTH)).toBe(true);
  });
});

describe("a pattern over the bars asked for", () => {
  it("repeats from its first bar and stops at the last bar asked for", () => {
    const fiveBars = struck("boom_bap", 5);
    expect(Math.max(...fiveBars.map((hit) => hit.tick))).toBeLessThan(5 * BAR);
    expect(fiveBars.filter((hit) => barOf(hit.tick) === 5)).toEqual(struck("boom_bap", 1).map((hit) => ({ ...hit, tick: hit.tick + 4 * BAR })));
  });

  it("puts the hits in time order", () => {
    for (const id of PATTERN_IDS) {
      const ticks = struck(id, 4).map((hit) => hit.tick);
      expect(ticks).toEqual([...ticks].sort((one, other) => one - other));
    }
  });

  it("is refused, with words, in a meter it doesn't fit", () => {
    expect(patternHits("dembow", 4, { numerator: 6, denominator: 8 })).toEqual({
      refusal: "dembow is a pattern of 4/4 bars, and this song is in 6/8, where it doesn't fit. Change the time signature to 4/4 first, or write the beat note by note.",
    });
    for (const meter of [
      { numerator: 3, denominator: 4 },
      { numerator: 7, denominator: 8 },
      { numerator: 2, denominator: 2 },
    ]) {
      for (const id of PATTERN_IDS) expect(patternHits(id, 1, meter)).toHaveProperty("refusal");
    }
  });
});

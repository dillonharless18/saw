import { describe, expect, it } from "vitest";

import { takeHitsPlaced, takeHitShownName, takeWords } from "./takeToFix";

const hit = (seconds: number, unclear: boolean) => ({ seconds, pad: "kick", sound: null, colour: null, unclear });

describe("the take on the teaching screen", () => {
  it("says how many hits are unclear, or that every hit matches", () => {
    expect(takeWords([hit(0, true), hit(0.2, false)])).toMatch(/^1 hit didn't clearly match a sound and has a dashed edge\. Drag a hit/);
    expect(takeWords([hit(0, true), hit(0.2, true), hit(0.4, false)])).toMatch(/^2 of 3 hits didn't clearly match a sound and have a dashed edge\./);
    expect(takeWords([hit(0, false)])).toMatch(/^Every hit matches a sound now\./);
  });

  it("says what closing the window will ask, and never that anything lands", () => {
    for (const hits of [[hit(0, true)], [hit(0, false)], [hit(0, true), hit(0.2, true)]]) {
      expect(takeWords(hits)).toMatch(/When you close this window, SAW asks whether to apply what you taught to this take\.$/);
      expect(takeWords(hits)).not.toMatch(/\bland/i);
    }
  });

  it("places each hit after a short lead and leaves room after the last", () => {
    const { hits, length } = takeHitsPlaced([hit(0, false), hit(1, true)]);
    expect(hits.map((each) => [each.hit, each.seconds])).toEqual([
      [0, 0.15],
      [1, 1.15],
    ]);
    expect(length).toBeCloseTo(1.5);
  });

  it("names a hit by its place, its drum and whether it is unclear", () => {
    expect(takeHitShownName({ hit: 0, pad: "open hat", unclear: true })).toBe("Hit 1, Open hat, unclear");
  });
});

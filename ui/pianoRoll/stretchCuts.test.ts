import { describe, expect, it } from "vitest";

import { insideOf, outsideOf } from "./stretchCuts";

const stretches = [
  { from: 0, to: 40, over: "row" },
  { from: 40, to: 100, over: "cycle" },
];

describe("cutting a word's stretches where something lies over them", () => {
  it("keeps what lies inside the spans, each part with its own ground", () => {
    expect(insideOf(stretches, [{ from: 30, to: 60 }])).toEqual([
      { from: 30, to: 40, over: "row" },
      { from: 40, to: 60, over: "cycle" },
    ]);
  });

  it("keeps what lies outside the spans, so the two halves cover the word once", () => {
    expect(outsideOf(stretches, [{ from: 30, to: 60 }, { from: 80, to: 90 }])).toEqual([
      { from: 0, to: 30, over: "row" },
      { from: 60, to: 80, over: "cycle" },
      { from: 90, to: 100, over: "cycle" },
    ]);
  });

  it("counts spans that overlap each other once", () => {
    const spans = [{ from: 50, to: 70 }, { from: 10, to: 60 }];
    expect(insideOf(stretches, spans)).toEqual([
      { from: 10, to: 40, over: "row" },
      { from: 40, to: 70, over: "cycle" },
    ]);
    expect(outsideOf(stretches, spans)).toEqual([
      { from: 0, to: 10, over: "row" },
      { from: 70, to: 100, over: "cycle" },
    ]);
  });

  it("leaves a stretch no span reaches as it is", () => {
    expect(outsideOf(stretches, [{ from: 200, to: 300 }])).toEqual(stretches);
    expect(insideOf(stretches, [{ from: 200, to: 300 }])).toEqual([]);
  });
});

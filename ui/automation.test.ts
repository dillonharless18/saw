import { describe, expect, it } from "vitest";

import { curveValueAt, followed } from "./automation";

const BAR = 3_840;
const RAMP = [
  { tick: BAR, value: 0 },
  { tick: 3 * BAR, value: 1 },
];

describe("a curve's value at a tick", () => {
  it("is none with no points", () => {
    expect(curveValueAt([], BAR)).toBeNull();
  });

  it("is the one point's value everywhere", () => {
    expect([0, BAR, 9 * BAR].map((tick) => curveValueAt([{ tick: BAR, value: 0.4 }], tick))).toEqual([0.4, 0.4, 0.4]);
  });

  it("is flat at the first point's value before it and the last's after it", () => {
    expect(curveValueAt(RAMP, 0)).toBe(0);
    expect(curveValueAt(RAMP, 8 * BAR)).toBe(1);
  });

  it("ramps straight between neighbouring points", () => {
    expect(curveValueAt(RAMP, 2 * BAR)).toBe(0.5);
    expect(curveValueAt(RAMP, BAR + BAR / 2)).toBe(0.25);
  });

  it("is a point's own value at its tick", () => {
    const steps = [
      { tick: 0, value: 10 },
      { tick: BAR, value: 90 },
      { tick: 2 * BAR, value: 30 },
    ];
    expect(steps.map(({ tick }) => curveValueAt(steps, tick))).toEqual([10, 90, 30]);
  });
});

describe("a slider's value where a curve may set it", () => {
  it("is the slider's own with no curve", () => {
    expect(followed(0.7, [], 2 * BAR)).toEqual({ value: 0.7, byCurve: false });
  });

  it("is the curve's at the tick while it has one", () => {
    expect(followed(0.7, RAMP, 2 * BAR)).toEqual({ value: 0.5, byCurve: true });
  });
});

import { describe, expect, it } from "vitest";

import { curveValueAt } from "./automation";
import { LANES, bendDragged, bentPreview, curveLine, dragPreview, rampAt, rampBent, rampStraightened, yOfValue } from "./automationLane";
import { copiedFrom, shifted } from "./laneSelection";

const BAR = 3_840;
const axis = { startTick: 0, endTick: 4 * BAR, width: 400 };
const HEIGHT = 40;
const first = (tick: number) => ({ tick, which: "first" as const });

const rampBentBy = (bend: number) => [
  { tick: BAR, value: 0, bend },
  { tick: 3 * BAR, value: 1 },
];

describe("a bent ramp's value", () => {
  it("bows above the straight line when bent up and below when bent down, and is the line when straight", () => {
    expect(curveValueAt(rampBentBy(0), 2 * BAR)).toBe(0.5);
    expect(curveValueAt(rampBentBy(1), 2 * BAR)).toBeCloseTo(0.99609, 4);
    expect(curveValueAt(rampBentBy(-1), 2 * BAR)).toBeCloseTo(0.00391, 4);
    expect(curveValueAt(rampBentBy(0.5), 2 * BAR)).toBeCloseTo(0.8592, 3);
  });

  it("bows up on a falling ramp too, so up is always up", () => {
    const falling = [
      { tick: BAR, value: 1, bend: 1 },
      { tick: 3 * BAR, value: 0 },
    ];
    expect(curveValueAt(falling, 2 * BAR)).toBeCloseTo(0.99609, 4);
    expect(curveValueAt(falling, 1.5 * BAR)).toBeCloseTo(1, 3);
  });

  it("still starts and ends at its points", () => {
    expect([BAR, 3 * BAR].map((tick) => curveValueAt(rampBentBy(0.7), tick))).toEqual([0, 1]);
  });
});

const lineOf = (bend: number) => curveLine(rampBentBy(bend), axis, LANES.volume, HEIGHT);

describe("a bent ramp's picture", () => {
  it("is drawn through the bent values, not as a straight line", () => {
    const drawn = lineOf(0.6).filter(({ x }) => x > 100 && x < 300);

    expect(drawn.length).toBeGreaterThan(8);
    for (const { x, y } of drawn) {
      expect(y).toBeCloseTo(yOfValue(curveValueAt(rampBentBy(0.6), (x / axis.width) * axis.endTick) ?? 0, LANES.volume, HEIGHT), 6);
    }
    expect(drawn.every(({ x, y }) => y < HEIGHT - ((x - 100) / 200) * HEIGHT)).toBe(true);
  });

  it("is drawn as before when straight", () => {
    expect(lineOf(0)).toEqual([
      { x: 0, y: HEIGHT },
      { x: 100, y: HEIGHT },
      { x: 300, y: 0 },
      { x: 400, y: 0 },
    ]);
  });
});

describe("finding the ramp under the pointer", () => {
  const straight = rampBentBy(0);

  it("finds the ramp whose drawn line is within a few pixels, named by the point it leaves", () => {
    expect(rampAt(straight, { x: 200, y: 20 }, axis, LANES.volume, HEIGHT)).toEqual(first(BAR));
    expect(rampAt(straight, { x: 200, y: 24 }, axis, LANES.volume, HEIGHT)).toEqual(first(BAR));
  });

  it("finds no ramp away from the line, before the first point or after the last", () => {
    expect(rampAt(straight, { x: 200, y: 35 }, axis, LANES.volume, HEIGHT)).toBeNull();
    expect(rampAt(straight, { x: 50, y: HEIGHT }, axis, LANES.volume, HEIGHT)).toBeNull();
    expect(rampAt(straight, { x: 350, y: 0 }, axis, LANES.volume, HEIGHT)).toBeNull();
  });

  it("follows the bent line, not the straight one", () => {
    const bent = rampBentBy(1);
    const y = yOfValue(curveValueAt(bent, 2 * BAR) ?? 0, LANES.volume, HEIGHT);

    expect(rampAt(bent, { x: 200, y }, axis, LANES.volume, HEIGHT)).toEqual(first(BAR));
    expect(rampAt(bent, { x: 200, y: 20 }, axis, LANES.volume, HEIGHT)).toBeNull();
  });

  it("finds the ramp into a jump's first point, named by the point before it, and the one out by the jump's second", () => {
    const jump = [
      { tick: BAR, value: 0 },
      { tick: 2 * BAR, value: 1 },
      { tick: 2 * BAR, value: 0 },
      { tick: 3 * BAR, value: 1 },
    ];

    expect(rampAt(jump, { x: 150, y: 20 }, axis, LANES.volume, HEIGHT)).toEqual(first(BAR));
    expect(rampAt(jump, { x: 250, y: 20 }, axis, LANES.volume, HEIGHT)).toEqual({ tick: 2 * BAR, which: "second" });
  });
});

describe("bending by dragging", () => {
  it("bends fully up or down over half the lane's height", () => {
    expect(bendDragged(0, 30, 10, HEIGHT)).toBe(1);
    expect(bendDragged(0, 30, 40, HEIGHT)).toBe(-0.5);
    expect(bendDragged(0.5, 30, 25, HEIGHT)).toBe(0.75);
  });

  it("holds the bend from -1 to 1", () => {
    expect(bendDragged(0.5, 30, -100, HEIGHT)).toBe(1);
    expect(bendDragged(-0.5, 0, 100, HEIGHT)).toBe(-1);
  });

  it("sends one bend edit for the ramp, and nothing for no change", () => {
    expect(rampBent(rampBentBy(0), first(BAR), 0.25)).toEqual({ type: "bend", tick: BAR, which: "first", bend: 0.25 });
    expect(rampBent(rampBentBy(0.25), first(BAR), 0.25)).toBeNull();
  });

  it("shows the curve bent while dragging", () => {
    expect(bentPreview(rampBentBy(0), first(BAR), 0.4)).toEqual(rampBentBy(0.4));
  });
});

describe("straightening", () => {
  it("sends a bend of 0, or nothing for a ramp already straight", () => {
    expect(rampStraightened(rampBentBy(0.3), first(BAR))).toEqual({ type: "bend", tick: BAR, which: "first", bend: 0 });
    expect(rampStraightened(rampBentBy(0), first(BAR))).toBeNull();
  });
});

describe("bent points carried by other edits", () => {
  const three = [
    { tick: BAR, value: 0, bend: 0.5 },
    { tick: 2 * BAR, value: 1, bend: -0.5 },
    { tick: 3 * BAR, value: 0 },
  ];

  it("a dragged point is shown with its bend", () => {
    const { curve } = dragPreview(three, first(BAR), { to: { tick: BAR / 2, value: 0.2 }, onto: null });
    expect(curve[0]).toEqual({ tick: BAR / 2, value: 0.2, bend: 0.5 });
  });

  it("points moved together are shown with their bends", () => {
    const { curve } = shifted(three, [first(BAR), first(2 * BAR)], { byTicks: 10, byValue: 0 });
    expect(curve.map((point) => point.bend ?? 0)).toEqual([0.5, -0.5, 0]);
  });

  it("copies keep the bends between the copied points, and the last one's ramp out is left straight", () => {
    expect(copiedFrom(three, [first(BAR), first(2 * BAR)], LANES.volume)?.points).toEqual([
      { tick: 0, value: 0, bend: 0.5 },
      { tick: BAR, value: 1 },
    ]);
  });
});

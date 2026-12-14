import { describe, expect, it } from "vitest";

import { MOST_POINTS, curveValueAt } from "./automation";
import { LANES, valueAtY, written, yOfValue } from "./automationLane";
import type { CurvePoint } from "./bridge";
import { THIN_PX, drawingSent, drawnOver, drawnTo, lineDrawn, shapeDrawn, strokeExtended, strokeStarted, thinned, type Pen, type Stroke } from "./laneDrawing";

const BAR = 3840;
const HEIGHT = 48;
const axis = { startTick: 0, endTick: 4 * BAR, width: 400 };
const kind = LANES.volume;
const scale = { axis, kind, height: HEIGHT };
const TICKS_PER_PX = (4 * BAR) / 400;

const sampleAt = (x: number, y: number): CurvePoint => ({ tick: Math.round(x * TICKS_PER_PX), value: valueAtY(y, kind, HEIGHT) });

const strokeThrough = (samples: readonly CurvePoint[]): Stroke => samples.slice(1).reduce(strokeExtended, strokeStarted(samples[0]));

const waveY = (x: number) => HEIGHT / 2 + (HEIGHT / 3) * Math.sin(x / 30);

describe("a freehand drawing", () => {
  it("follows the drag within a small tolerance, with far fewer points than pointer moves", () => {
    const samples = Array.from({ length: 300 }, (_, x) => sampleAt(x + 20, waveY(x + 20)));

    const kept = thinned(strokeThrough(samples).points, scale);

    expect(kept.length).toBeLessThan(samples.length / 5);
    for (const sample of samples) {
      const drawnY = yOfValue(curveValueAt(kept, sample.tick) ?? NaN, kind, HEIGHT);
      expect(Math.abs(drawnY - yOfValue(sample.value, kind, HEIGHT))).toBeLessThanOrEqual(THIN_PX + 0.5);
    }
  });

  it("keeps a straight stroke as its two ends", () => {
    const samples = Array.from({ length: 50 }, (_, x) => sampleAt(100 + x, 10));

    expect(thinned(strokeThrough(samples).points, scale)).toEqual([samples[0], samples[49]]);
  });

  it("paints over what it drew when the drag goes back over it", () => {
    const stroke = strokeThrough([sampleAt(100, 0), sampleAt(110, 0), sampleAt(120, 0), sampleAt(105, HEIGHT)]);

    expect(stroke.points).toEqual([sampleAt(100, 0), sampleAt(105, HEIGHT), sampleAt(120, 0)]);
  });

  it("takes the later value when two samples land on one tick", () => {
    const stroke = strokeThrough([{ tick: BAR, value: 0.2 }, { tick: BAR, value: 0.8 }]);

    expect(stroke.points).toEqual([{ tick: BAR, value: 0.8 }]);
  });
});

describe("a line", () => {
  it("is a straight ramp between press and release, whichever way it was dragged", () => {
    const press = { tick: 2 * BAR, value: 0.9 };
    const release = { tick: BAR, value: 0.1 };

    expect(lineDrawn(press, release)).toEqual([release, press]);
  });

  it("is a jump when press and release share a moment, the press's value first", () => {
    expect(lineDrawn({ tick: BAR, value: 0 }, { tick: BAR, value: 1 })).toEqual([
      { tick: BAR, value: 0 },
      { tick: BAR, value: 1 },
    ]);
  });

  it("is one point when press and release are the same", () => {
    expect(lineDrawn({ tick: BAR, value: 0.5 }, { tick: BAR, value: 0.5 })).toEqual([{ tick: BAR, value: 0.5 }]);
  });
});

describe("drawing with a tool", () => {
  const start = sampleAt(100, 0);
  const penOf = (tool: Pen["tool"]): Pen => ({ tool, shape: "square", cycle: BAR / 4 });

  it("with Line, keeps the stroke as it was and draws press to pointer", () => {
    const stroke = strokeStarted(start);

    expect(drawnTo(penOf("line"), start, stroke, sampleAt(200, HEIGHT), scale)).toEqual({ stroke, points: [start, sampleAt(200, HEIGHT)] });
  });

  it("with Pencil, adds the pointer to the stroke and thins it", () => {
    const { stroke, points } = drawnTo(penOf("pencil"), start, strokeThrough([start, sampleAt(150, 0)]), sampleAt(200, 0), scale);

    expect(stroke.points).toEqual([start, sampleAt(150, 0), sampleAt(200, 0)]);
    expect(points).toEqual([start, sampleAt(200, 0)]);
  });

  it("with Shape, keeps the stroke as it was and draws the picked shape from press to pointer, a cycle per grid step", () => {
    const stroke = strokeStarted(start);
    const press = { tick: BAR, value: 0.5 };
    const at = { tick: 2 * BAR, value: 0.9 };

    expect(drawnTo({ tool: "shape", shape: "triangle", cycle: BAR / 4 }, press, stroke, at, scale)).toEqual({
      stroke,
      points: shapeDrawn("triangle", press, at, BAR / 4, kind),
    });
  });
});

describe("a repeating shape", () => {
  const CYCLE = BAR / 4;
  const press = { tick: BAR, value: 0.5 };
  const twoCyclesOn = (value: number) => ({ tick: BAR + 2 * CYCLE, value });
  const valueAt = (points: readonly CurvePoint[], tick: number) => curveValueAt(points, tick) ?? NaN;

  it("draws a triangle a cycle per grid step, from the press's value up to the pointer's and down as far below", () => {
    expect(shapeDrawn("triangle", press, twoCyclesOn(0.9), CYCLE, kind)).toEqual([
      { tick: BAR, value: 0.5 },
      { tick: BAR + CYCLE / 4, value: 0.9 },
      { tick: BAR + (3 * CYCLE) / 4, value: 0.1 },
      { tick: BAR + CYCLE, value: 0.5 },
      { tick: BAR + (5 * CYCLE) / 4, value: 0.9 },
      { tick: BAR + (7 * CYCLE) / 4, value: 0.1 },
      { tick: BAR + 2 * CYCLE, value: 0.5 },
    ]);
  });

  it("draws a square whose every edge is an instant jump: two points at one moment", () => {
    expect(shapeDrawn("square", press, twoCyclesOn(0.9), CYCLE, kind)).toEqual([
      { tick: BAR, value: 0.9 },
      { tick: BAR + CYCLE / 2, value: 0.9 },
      { tick: BAR + CYCLE / 2, value: 0.1 },
      { tick: BAR + CYCLE, value: 0.1 },
      { tick: BAR + CYCLE, value: 0.9 },
      { tick: BAR + (3 * CYCLE) / 2, value: 0.9 },
      { tick: BAR + (3 * CYCLE) / 2, value: 0.1 },
      { tick: BAR + 2 * CYCLE, value: 0.1 },
    ]);
  });

  it("draws a saw that rises to the pointer's value across each cycle and jumps back down", () => {
    expect(shapeDrawn("saw", press, twoCyclesOn(0.9), CYCLE, kind)).toEqual([
      { tick: BAR, value: 0.1 },
      { tick: BAR + CYCLE, value: 0.9 },
      { tick: BAR + CYCLE, value: 0.1 },
      { tick: BAR + 2 * CYCLE, value: 0.9 },
    ]);
  });

  it("draws a sine a cycle per grid step, peaking at the pointer's value", () => {
    const points = shapeDrawn("sine", press, twoCyclesOn(0.9), CYCLE, kind);

    expect(points[0]).toEqual(press);
    expect(points[points.length - 1]).toEqual({ tick: BAR + 2 * CYCLE, value: 0.5 });
    for (let tick = BAR; tick <= BAR + 2 * CYCLE; tick += CYCLE / 64) {
      expect(Math.abs(valueAt(points, tick) - (0.5 + 0.4 * Math.sin((2 * Math.PI * (tick - BAR)) / CYCLE)))).toBeLessThan(0.015);
    }
    expect(valueAt(points, BAR + CYCLE / 4)).toBe(0.9);
    expect(valueAt(points, BAR + (7 * CYCLE) / 4)).toBe(0.1);
  });

  it("is turned over when dragged down", () => {
    expect(shapeDrawn("triangle", press, twoCyclesOn(0.2), CYCLE, kind).slice(0, 3)).toEqual([
      { tick: BAR, value: 0.5 },
      { tick: BAR + CYCLE / 4, value: 0.2 },
      { tick: BAR + (3 * CYCLE) / 4, value: 0.8 },
    ]);
  });

  it("runs its cycles from the stretch's start when dragged leftwards", () => {
    const leftwards = shapeDrawn("saw", { tick: BAR + 2 * CYCLE, value: 0.5 }, { tick: BAR, value: 0.9 }, CYCLE, kind);

    expect(leftwards).toEqual(shapeDrawn("saw", press, twoCyclesOn(0.9), CYCLE, kind));
  });

  it("ends where the stretch ends, at the shape's value there, part way through a cycle", () => {
    const points = shapeDrawn("triangle", press, { tick: BAR + CYCLE / 2, value: 0.9 }, CYCLE, kind);

    expect(points).toEqual([
      { tick: BAR, value: 0.5 },
      { tick: BAR + CYCLE / 4, value: 0.9 },
      { tick: BAR + CYCLE / 2, value: 0.5 },
    ]);
  });

  it("ends on the jump when the stretch ends half way through a square's cycle", () => {
    expect(shapeDrawn("square", press, { tick: BAR + CYCLE / 2, value: 0.9 }, CYCLE, kind)).toEqual([
      { tick: BAR, value: 0.9 },
      { tick: BAR + CYCLE / 2, value: 0.9 },
      { tick: BAR + CYCLE / 2, value: 0.1 },
    ]);
  });

  it("stays within the lane, flattening peaks that would leave it", () => {
    const points = shapeDrawn("triangle", { tick: BAR, value: 0.8 }, twoCyclesOn(0.4), CYCLE, kind);

    expect(points.slice(0, 3)).toEqual([
      { tick: BAR, value: 0.8 },
      { tick: BAR + CYCLE / 4, value: 0.4 },
      { tick: BAR + (3 * CYCLE) / 4, value: 1 },
    ]);
  });

  it("is a flat line at the press's value when dragged only sideways", () => {
    expect(shapeDrawn("sine", press, twoCyclesOn(0.5), CYCLE, kind)).toEqual([press, twoCyclesOn(0.5)]);
  });

  it("draws nothing when the drag has no width", () => {
    expect(shapeDrawn("square", press, { tick: BAR, value: 0.9 }, CYCLE, kind)).toEqual([]);
  });

  it("never puts more than two points at one moment, however fine the grid", () => {
    const points = shapeDrawn("sine", press, { tick: BAR + 40, value: 0.9 }, 4, kind);
    const perTick = points.reduce((counts, point) => counts.set(point.tick, (counts.get(point.tick) ?? 0) + 1), new Map<number, number>());

    expect(Math.max(...perTick.values())).toBeLessThanOrEqual(2);
    expect(points.map((point) => point.tick)).toEqual([...points.map((point) => point.tick)].sort((a, b) => a - b));
  });
});

describe("what a drawing replaces", () => {
  const curve: CurvePoint[] = [
    { tick: 0, value: 0.1, bend: 0.5 },
    { tick: BAR, value: 0.2 },
    { tick: 2 * BAR, value: 0.3 },
    { tick: 2 * BAR, value: 0.4 },
    { tick: 3 * BAR, value: 0.5 },
  ];

  it("replaces only the points from its first moment to its last, both included", () => {
    const drawn = [
      { tick: BAR, value: 1 },
      { tick: 2 * BAR, value: 0 },
    ];

    expect(drawnOver(curve, drawn)).toEqual([curve[0], ...drawn, curve[4]]);
  });

  it("is refused, saying why, when the curve would hold more points than a curve can", () => {
    const many = Array.from({ length: MOST_POINTS }, (_, tick) => ({ tick: 4 * BAR + tick, value: 0.5 }));

    expect(drawingSent(curve, many)).toEqual({ type: "refused", words: "A curve holds at most 10,000 points. Draw over a shorter stretch, or on a coarser grid." });
    expect(drawingSent([], many)).toEqual(written(many));
  });

  it("is sent as one write, or nothing when nothing was drawn", () => {
    expect(written([{ tick: BAR, value: 1 }])).toEqual({ type: "write", points: [{ tick: BAR, value: 1 }] });
    expect(written([])).toBeNull();
  });
});

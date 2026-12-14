import { describe, expect, it } from "vitest";

import { curveValueAt } from "./automation";
import { LANES, valueAtY, yOfValue } from "./automationLane";
import type { CurvePoint } from "./bridge";
import { THIN_PX, drawingSent, drawnOver, lineDrawn, strokeExtended, strokeStarted, thinned, type Stroke } from "./laneDrawing";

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

  it("is sent as one write, or nothing when nothing was drawn", () => {
    expect(drawingSent([{ tick: BAR, value: 1 }])).toEqual({ type: "write", points: [{ tick: BAR, value: 1 }] });
    expect(drawingSent([])).toBeNull();
  });
});

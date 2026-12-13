import { describe, expect, it } from "vitest";

import { METER_FLOOR_DBFS, meterReading } from "./meterReading";

const TRACK = 3;
const heard = (level: number, clipped = false) => ({ track: TRACK, level, clipped });

describe("what a track's meter reads", () => {
  it("reads silent, with no fill, when the track was not heard", () => {
    expect(meterReading(undefined)).toEqual({ dbfs: METER_FLOOR_DBFS, fill: 0, clipped: false, words: "silent" });
  });

  it("reads a level in whole dBFS, filled along a scale from -60 dBFS to full scale", () => {
    expect(meterReading(heard(1))).toEqual({ dbfs: 0, fill: 1, clipped: false, words: "0 dB" });
    expect(meterReading(heard(0.5))).toEqual({ dbfs: -6, fill: expect.closeTo(0.9, 2), clipped: false, words: "-6 dB" });
    expect(meterReading(heard(0.001)).fill).toBeCloseTo(0);
  });

  it("stays within the scale for a level past full scale or under the floor", () => {
    expect(meterReading(heard(2, true))).toMatchObject({ dbfs: 0, fill: 1 });
    expect(meterReading(heard(0.000_1))).toMatchObject({ dbfs: METER_FLOOR_DBFS, fill: 0 });
  });

  it("reads clipping while the track's clip light is on", () => {
    expect(meterReading(heard(0.25, true))).toMatchObject({ clipped: true, words: "clipping" });
  });
});

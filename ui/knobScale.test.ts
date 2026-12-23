import { describe, expect, it } from "vitest";

import casesTheEngineReadsToo from "../crates/saw-core/src/knob_scale_cases.json";
import { ON_OR_OFF, isStepped, knobReads, knobTyped, positionFine, positionOf, positionStep, valueAt } from "./knobScale";

const plain = { unit: "", least: 0, most: 100, logarithmic: false, valueNames: [] };
const cutoff = { unit: "Hz", least: 20, most: 20000, logarithmic: true, valueNames: [] };
const gain = { unit: "dB", least: -20, most: 40, logarithmic: false, valueNames: [] };
const mix = { ...plain, unit: "%" };
const rate = { unit: "", least: 0, most: 9, logarithmic: false, valueNames: ["Off", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T", "1/8."] };

describe("a knob's position and its value", () => {
  it("is a straight line along a plain knob", () => {
    expect(valueAt(plain, 0.3)).toBeCloseTo(30);
    expect(valueAt(gain, 0.5)).toBeCloseTo(10);
    expect(positionOf(gain, 10)).toBeCloseTo(0.5);
  });

  it("goes evenly through the octaves on a logarithmic knob", () => {
    expect(valueAt(cutoff, 0)).toBeCloseTo(20);
    expect(valueAt(cutoff, 1)).toBeCloseTo(20000);
    expect(valueAt(cutoff, 0.5)).toBeCloseTo(Math.sqrt(20 * 20000));
    expect(positionOf(cutoff, 632.46)).toBeCloseTo(0.5, 4);
  });

  it("is the nearest of a stepped knob's names, its ends the first and last", () => {
    expect(valueAt(rate, 0)).toBe(0);
    expect(valueAt(rate, 4 / 9)).toBe(4);
    expect(valueAt(rate, 4.4 / 9)).toBe(4);
    expect(valueAt(rate, 4.6 / 9)).toBe(5);
    expect(valueAt(rate, 1)).toBe(9);
    expect(positionOf(rate, 4)).toBeCloseTo(4 / 9);
  });

  it("treats a logarithmic knob that reaches zero as a plain one", () => {
    const fromZero = { ...cutoff, least: 0 };
    expect(valueAt(fromZero, 0.5)).toBeCloseTo(10000);
    expect(positionOf(fromZero, 10000)).toBeCloseTo(0.5);
  });

  it("moves a stepped knob one name a step, a whole-number knob one unit, and anything else a hundredth of its travel", () => {
    expect(positionStep(rate)).toBeCloseTo(1 / 9);
    expect(positionStep(plain)).toBeCloseTo(0.01);
    expect(positionStep(gain)).toBeCloseTo(1 / 60);
    expect(positionStep(cutoff)).toBeCloseTo(0.01);
    expect(positionStep({ ...plain, most: 1 })).toBeCloseTo(0.01);
  });

  it("holds a stepped or whole-number knob on its steps, and anything else almost exactly as set", () => {
    expect(positionFine(rate)).toBeCloseTo(1 / 9);
    expect(positionFine(gain)).toBeCloseTo(1 / 60);
    expect(positionFine(cutoff)).toBe(1e-5);
    expect(positionFine({ ...plain, most: 1 })).toBe(1e-5);
  });
});

describe("a knob's value in words", () => {
  it("reads in the knob's own units", () => {
    expect(knobReads(cutoff, 400)).toBe("400 Hz");
    expect(knobReads(cutoff, 1260)).toBe("1.26 kHz");
    expect(knobReads(gain, 12.4)).toBe("12 dB");
    expect(knobReads(mix, 40)).toBe("40%");
    expect(knobReads(plain, 30.2)).toBe("30");
    expect(knobReads(rate, 4)).toBe("1/8");
    expect(knobReads({ ...plain, most: 1, unit: "s" }, 0.256)).toBe("0.26 s");
  });

  it("takes typed values back as a position, with or without the unit", () => {
    expect(knobTyped(cutoff, "400")).toBeCloseTo(positionOf(cutoff, 400));
    expect(knobTyped(cutoff, "400 Hz")).toBeCloseTo(positionOf(cutoff, 400));
    expect(knobTyped(cutoff, "1.2 kHz")).toBeCloseTo(positionOf(cutoff, 1200));
    expect(knobTyped(cutoff, "1.2k")).toBeCloseTo(positionOf(cutoff, 1200));
    expect(knobTyped(gain, "-6 dB")).toBeCloseTo(positionOf(gain, -6));
    expect(knobTyped(mix, "40%")).toBeCloseTo(0.4);
    expect(knobTyped(rate, " 1/8 ")).toBeCloseTo(4 / 9);
    expect(knobTyped(rate, "off")).toBe(0);
  });

  it("refuses what isn't a value, and puts a value off the knob's ends off the lane", () => {
    expect(knobTyped(cutoff, "loud")).toBeNull();
    expect(knobTyped(mix, "5k%")).toBeNull();
    expect(knobTyped(rate, "1/3")).toBeNull();
    expect(knobTyped(cutoff, "0 Hz")).toBeLessThan(0);
    expect(knobTyped(cutoff, "30 kHz")).toBeGreaterThan(1);
  });
});

const shape = { unit: "", least: 1, most: 4, logarithmic: false, valueNames: ["Sine", "Triangle", "Saw", "Square"] };
const bypass = { unit: ON_OR_OFF, least: 0, most: 1, logarithmic: false, valueNames: [] };
const AS_NEAR_AS_A_LANE_SHOWS = 1e-4;
const KINDS_OF_KNOB_TRIED = 9;

describe("a plugin's knob in its lane and in the engine", () => {
  it("is at the same value at every position of the cases the engine's test reads too", () => {
    expect(casesTheEngineReadsToo.length).toBeGreaterThanOrEqual(KINDS_OF_KNOB_TRIED);
    for (const { knob, at } of casesTheEngineReadsToo) {
      for (const [position, units] of at) {
        const drawn = valueAt(knob, position);
        expect(Math.abs(drawn - units), `${JSON.stringify(knob)} at ${position}: ${drawn}, not ${units}`).toBeLessThanOrEqual(Math.max(1, Math.abs(units)) * AS_NEAR_AS_A_LANE_SHOWS);
      }
    }
  });

  it("is at the same position for each value as Claude's curve tool puts it, by the same cases", () => {
    for (const { knob, of } of casesTheEngineReadsToo) {
      for (const [units, position] of of) {
        expect(Math.abs(positionOf(knob, units) - position), `${JSON.stringify(knob)} for ${units}`).toBeLessThanOrEqual(AS_NEAR_AS_A_LANE_SHOWS);
      }
    }
  });

  it("reads and takes off and on for a switch whatever numbers the plugin gives its two ends", () => {
    const loudSwitch = { ...bypass, most: 127 };
    expect([knobReads(loudSwitch, 0), knobReads(loudSwitch, 127)]).toEqual(["off", "on"]);
    expect([knobTyped(loudSwitch, "off"), knobTyped(loudSwitch, "on")]).toEqual([0, 1]);
  });

  it("counts a named knob's steps from its least value, one a name", () => {
    expect([0, 0.4, 0.5, 1].map((position) => valueAt(shape, position))).toEqual([1, 2, 3, 4]);
    expect(positionOf(shape, 3)).toBeCloseTo(2 / 3);
    expect(knobReads(shape, 1)).toBe("Sine");
    expect(knobReads(shape, 4)).toBe("Square");
    expect(knobTyped(shape, "saw")).toBeCloseTo(2 / 3);
    expect(valueAt(shape, knobTyped(shape, "Square")!)).toBe(4);
  });

  it("is off or on for an on-or-off knob, switching at the middle of the lane", () => {
    expect(isStepped(bypass)).toBe(true);
    expect([0, 0.49, 0.5, 1].map((position) => valueAt(bypass, position))).toEqual([0, 0, 1, 1]);
    expect([knobReads(bypass, 0), knobReads(bypass, 1)]).toEqual(["off", "on"]);
    expect(knobTyped(bypass, "On")).toBe(1);
    expect(positionStep(bypass)).toBe(1);
  });
});

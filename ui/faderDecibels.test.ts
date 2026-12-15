import { describe, expect, it } from "vitest";

import { FADER_SCALE, decibelsInWords, decibelsOfTheFader, meterFillOnTheFaderScale, placeOnTheFader, stepsInDecibels } from "./faderDecibels";

describe("a fader's level in decibels", () => {
  it("is 0 dB all the way up, where the track plays as written", () => {
    expect(decibelsOfTheFader(1, 1)).toBe(0);
    expect(decibelsOfTheFader(100, 100)).toBe(0);
  });

  it("falls by 40 dB for each tenth of the travel, as the engine squares the fader into its gain", () => {
    expect(decibelsOfTheFader(0.1, 1)).toBeCloseTo(-40);
    expect(decibelsOfTheFader(0.5, 1)).toBeCloseTo(-12.04);
  });

  it("is silence all the way down", () => {
    expect(decibelsOfTheFader(0, 1)).toBe(-Infinity);
  });
});

describe("a fader's level in words", () => {
  it("is said from the fader's steps, 0 to 100, as both Write and Mix show it", () => {
    expect([100, 50, 0].map(stepsInDecibels)).toEqual(["0.0 dB", "−12.0 dB", "−∞ dB"]);
  });

  it("has one decimal and a true minus sign", () => {
    expect(decibelsInWords(-12.0412)).toBe("−12.0 dB");
    expect(decibelsInWords(0)).toBe("0.0 dB");
  });

  it("says silence as minus infinity", () => {
    expect(decibelsInWords(-Infinity)).toBe("−∞ dB");
  });

  it("never says minus zero", () => {
    expect(decibelsInWords(-0.01)).toBe("0.0 dB");
  });
});

describe("the fader's scale", () => {
  it("marks 0, −10, −20, −40 and −∞ dB, from the top", () => {
    expect(FADER_SCALE.map((mark) => mark.words)).toEqual(["0", "−10", "−20", "−40", "−∞"]);
  });

  it("puts each mark where the fader gives that level, as a share of its travel from the foot", () => {
    expect(placeOnTheFader(0)).toBe(100);
    expect(placeOnTheFader(-40)).toBeCloseTo(10);
    expect(placeOnTheFader(-20)).toBeCloseTo(31.62);
    expect(placeOnTheFader(-Infinity)).toBe(0);
  });
});

describe("an upright meter beside the fader", () => {
  it("fills to the fader's mark for the level it hears, so one scale reads both", () => {
    expect(meterFillOnTheFaderScale({ dbfs: -10, fill: 0.83 })).toBeCloseTo(placeOnTheFader(-10) / 100);
    expect(meterFillOnTheFaderScale({ dbfs: 0, fill: 1 })).toBe(1);
  });

  it("stays empty when it hears nothing", () => {
    expect(meterFillOnTheFaderScale({ dbfs: -60, fill: 0 })).toBe(0);
  });
});

import { describe, expect, it } from "vitest";

import { frequencyInWords, frequencyReadout, hzAtStep, isFrequency, stepOfHz } from "./frequencyScale";

const CUTOFF = { least: 20, most: 20000, unit: "Hz" };

describe("a frequency knob's scale", () => {
  it("runs evenly in octaves from its least to its most in 100 steps", () => {
    expect(hzAtStep(CUTOFF, 0)).toBe(20);
    expect(hzAtStep(CUTOFF, 50)).toBe(632);
    expect(hzAtStep(CUTOFF, 100)).toBe(20000);
    expect(hzAtStep(CUTOFF, 25) / hzAtStep(CUTOFF, 0)).toBeCloseTo(hzAtStep(CUTOFF, 100) / hzAtStep(CUTOFF, 75), 1);
  });

  it("finds the step nearest a frequency, and keeps to its ends", () => {
    expect(stepOfHz(CUTOFF, 632)).toBe(50);
    expect(stepOfHz(CUTOFF, 400)).toBe(43);
    expect(stepOfHz(CUTOFF, 5)).toBe(0);
    expect(stepOfHz(CUTOFF, 40000)).toBe(100);
    expect(hzAtStep(CUTOFF, 140)).toBe(20000);
  });

  it("reads in Hz below a kilohertz and in kHz from there", () => {
    expect(frequencyInWords(20)).toBe("20 Hz");
    expect(frequencyInWords(632.4)).toBe("632 Hz");
    expect(frequencyInWords(999.7)).toBe("1 kHz");
    expect(frequencyInWords(1000)).toBe("1 kHz");
    expect(frequencyInWords(1262)).toBe("1.26 kHz");
    expect(frequencyInWords(12619)).toBe("12.6 kHz");
    expect(frequencyInWords(20000)).toBe("20 kHz");
  });

  it("reads a frequency set elsewhere as it was set, and any other step as that step's", () => {
    const readout = frequencyReadout({ ...CUTOFF, value: 400 });

    expect(readout(43)).toBe("400 Hz");
    expect(readout(44)).toBe(`${hzAtStep(CUTOFF, 44)} Hz`);
  });

  it("is only for a control in hertz that starts above nothing", () => {
    expect(isFrequency(CUTOFF)).toBe(true);
    expect(isFrequency({ ...CUTOFF, least: 0 })).toBe(false);
    expect(isFrequency({ ...CUTOFF, unit: "%" })).toBe(false);
  });
});

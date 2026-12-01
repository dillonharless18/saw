import { describe, expect, it } from "vitest";

import { percentAlong } from "./sliderSteps";

describe("how far along its range a slider stands", () => {
  it("is each step itself, exactly, on a slider from 0 to 100", () => {
    const steps = Array.from({ length: 101 }, (_, step) => step);

    expect(steps.map((step) => percentAlong({ min: 0, max: 100 }, step))).toEqual(steps);
  });

  it("counts from the bottom of a range below zero", () => {
    expect(percentAlong({ min: -100, max: 100 }, -30)).toBe(35);
  });

  it("is nothing on a range with no length", () => {
    expect(percentAlong({ min: 5, max: 5 }, 5)).toBe(0);
  });
});

import { describe, expect, it } from "vitest";

import { KNOB_TRAVEL_PX, percentAlong, stepAfterDrag } from "./sliderSteps";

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

describe("where a knob dragged up or down stands", () => {
  const PAN = { min: -100, max: 100 };

  it("moves the whole range over a drag of the knob's travel, up raising it", () => {
    expect(stepAfterDrag(PAN, 0, KNOB_TRAVEL_PX / 2)).toBe(100);
    expect(stepAfterDrag(PAN, 0, -KNOB_TRAVEL_PX / 2)).toBe(-100);
    expect(stepAfterDrag(PAN, 0, 0)).toBe(0);
  });

  it("starts from where the knob stood and stops at the ends", () => {
    expect(stepAfterDrag(PAN, 50, KNOB_TRAVEL_PX)).toBe(100);
    expect(stepAfterDrag({ min: 0, max: 100 }, 20, -KNOB_TRAVEL_PX)).toBe(0);
  });
});

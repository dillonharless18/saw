import { describe, expect, it } from "vitest";

import { KNOB_TRAVEL_PX, percentAlong, stepAfterDrag, stepUnderPointerUp } from "./sliderSteps";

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

describe("the step under the pointer on an upright fader", () => {
  const FADER = { min: 0, max: 100 };
  const travel = { top: 100, height: 214, endInset: 7 };

  it("is the top of the range at the top of the travel and the bottom at its foot", () => {
    expect(stepUnderPointerUp(FADER, travel, 107)).toBe(100);
    expect(stepUnderPointerUp(FADER, travel, 307)).toBe(0);
    expect(stepUnderPointerUp(FADER, travel, 207)).toBe(50);
  });

  it("stops at the ends when the pointer goes past them", () => {
    expect(stepUnderPointerUp(FADER, travel, 0)).toBe(100);
    expect(stepUnderPointerUp(FADER, travel, 900)).toBe(0);
  });
});

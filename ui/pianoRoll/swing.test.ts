import { describe, expect, it } from "vitest";

import { swingCommand, swingPercentTyped, swingStepName } from "./swing";

const notes = [{ clipId: 1, noteId: 2 }];

describe("swing by hand, worked out", () => {
  it("swings on a 1/8 or 1/16 grid and on no other", () => {
    expect(swingStepName(480)).toBe("1/8");
    expect(swingStepName(240)).toBe("1/16");
    expect(swingStepName(960)).toBeNull();
    expect(swingStepName(120)).toBeNull();
  });

  it("takes a whole percent from 50 to 75", () => {
    expect(swingPercentTyped("60")).toBe(60);
    expect(swingPercentTyped(" 75 ")).toBe(75);
    expect(swingPercentTyped("50")).toBe(50);
    for (const wrong of ["49", "76", "62.5", "", "lots"]) expect(swingPercentTyped(wrong)).toBeNull();
  });

  it("asks the core to swing the selected notes on the grid's step", () => {
    expect(swingCommand(notes, 240, 67)).toEqual({ type: "swingNotes", notes, stepTicks: 240, percent: 67 });
    expect(swingCommand(notes, 960, 67)).toBeNull();
    expect(swingCommand([], 240, 67)).toBeNull();
  });
});

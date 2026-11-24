// The step grid's rules, apart from any screen: which steps a drag covers,
// which of them get a hit, and which hits go.

import { describe, expect, it } from "vitest";

import { asStep, hitsToClear, stepsBetween, stepsToFill } from "./steps";

/** A 1/16 step and a two-bar project, in ticks. */
const STEP = 240;
const LENGTH = 7_680;
const KICK = 36;
const SNARE = 37;
const hit = (pitch: number, startTick: number, durationTicks = STEP) => ({ pitch, startTick, durationTicks });

describe("the steps a drag covers", () => {
  it("is the one step under a click, wherever in the step it lands", () => {
    expect(stepsBetween(250, 250, STEP, LENGTH)).toEqual([240]);
    expect(stepsBetween(479, 479, STEP, LENGTH)).toEqual([240]);
  });

  it("is every step from where it began to where it is, in either direction", () => {
    expect(stepsBetween(250, 900, STEP, LENGTH)).toEqual([240, 480, 720]);
    expect(stepsBetween(900, 250, STEP, LENGTH)).toEqual([240, 480, 720]);
  });

  it("stops at the project's ends", () => {
    expect(stepsBetween(-500, 300, STEP, LENGTH)).toEqual([0, 240]);
    expect(stepsBetween(LENGTH - 100, LENGTH + 2_000, STEP, LENGTH)).toEqual([LENGTH - STEP]);
  });

  it("stops short of a last step that would begin at or past a project's end that is off the grid", () => {
    // A project 3/8 of a beat long has one whole 1/16 and part of another.
    expect(stepsBetween(0, 9_999, STEP, 360)).toEqual([0, 240]);
    expect(stepsBetween(0, 9_999, STEP, 240)).toEqual([0]);
  });
});

describe("the steps a painting drag fills", () => {
  it("is every step covered that has no hit on that pad", () => {
    const notes = [hit(KICK, 480), hit(SNARE, 240)];

    expect(stepsToFill(notes, KICK, [240, 480, 720], STEP)).toEqual([240, 720]);
  });

  it("leaves alone a step that holds a hit between the columns", () => {
    // A hit made on a finer grid, a third of the way into the step at 240.
    expect(stepsToFill([hit(KICK, 320, 80)], KICK, [240, 480], STEP)).toEqual([480]);
  });
});

describe("the hits a clearing drag takes away", () => {
  it("is every hit on that pad that starts in a step covered, on the grid or between its columns", () => {
    const onGrid = hit(KICK, 240);
    const between = hit(KICK, 560, 80);
    const beyond = hit(KICK, 960);
    const otherPad = hit(SNARE, 240);

    expect(hitsToClear([onGrid, between, beyond, otherPad], KICK, [240, 480], STEP)).toEqual([onGrid, between]);
  });
});

describe("a hit as it is drawn", () => {
  it("is one step wide from where it starts, whatever its note's length", () => {
    expect(asStep(hit(KICK, 320, 3_840), STEP)).toEqual(hit(KICK, 320, STEP));
    expect(asStep(hit(KICK, 0, 10), 480)).toEqual(hit(KICK, 0, 480));
  });
});

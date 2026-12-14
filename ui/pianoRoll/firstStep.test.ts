import { describe, expect, it } from "vitest";

import { emptyProject } from "../testing/fakeBridge";
import { low, openProposal } from "../testing/rollFixture";
import { showsFirstStep, type FirstStepRoll } from "./firstStep";

const emptyRoll: FirstStepRoll = { project: emptyProject, onPads: false, audio: false, gestureUnderWay: false };
const proposing = (added: number) => ({
  ...openProposal,
  parts: [{ ...openProposal.parts[0], added: Array.from({ length: added }, (_, i) => ({ pitch: 60, startTick: i * 480, durationTicks: 480, velocity: 100, lyric: "" })) }],
});

describe("when the empty piano roll shows its first step", () => {
  it("shows on a piano roll with no notes", () => {
    expect(showsFirstStep(emptyRoll)).toBe(true);
  });

  it("goes once the track has a note, however it came", () => {
    expect(showsFirstStep({ ...emptyRoll, project: { ...emptyProject, notes: [low] } })).toBe(false);
  });

  it("stays out of the way of notes a proposal adds", () => {
    expect(showsFirstStep({ ...emptyRoll, project: { ...emptyProject, proposal: proposing(2) } })).toBe(false);
  });

  it("still shows under a proposal that adds no notes to this track", () => {
    expect(showsFirstStep({ ...emptyRoll, project: { ...emptyProject, proposal: proposing(0) } })).toBe(true);
  });

  it("hides while a gesture is under way, so it never sits over a note being drawn", () => {
    expect(showsFirstStep({ ...emptyRoll, gestureUnderWay: true })).toBe(false);
  });

  it("is not shown on the drum step grid or an audio lane", () => {
    expect(showsFirstStep({ ...emptyRoll, onPads: true })).toBe(false);
    expect(showsFirstStep({ ...emptyRoll, audio: true })).toBe(false);
  });
});

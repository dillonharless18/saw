import { describe, expect, it } from "vitest";

import type { ClipView, ProposalPart } from "../bridge";
import { clipOverBars } from "../testing/fakeBridge";
import { proposedClips } from "./proposedClips";

const BAR = 3_840;
const LENGTH = 12 * BAR;
const SYNTH = 1;

const bars = (first: number, last: number) => ({ startTick: (first - 1) * BAR, endTick: last * BAR });
const inBar = (bar: number, offset = 0) => ({ pitch: 60, startTick: (bar - 1) * BAR + offset, durationTicks: 480, velocity: 100, lyric: "" });

const part = (range: { startTick: number; endTick: number }, ...noteBars: number[]): ProposalPart => ({
  trackId: SYNTH,
  range,
  removed: [],
  added: noteBars.map((bar) => inBar(bar)),
});

const clipOn = (id: number, first: number, count: number): ClipView => clipOverBars(id, "Verse", first, count, BAR);

const proposed = (clips: ClipView[], parts: ProposalPart[]) => proposedClips(clips, parts, BAR, LENGTH);

describe("the clips a proposal would make", () => {
  it("is the gap inside the part's range, where the part writes a note", () => {
    expect(proposed([clipOn(1, 1, 1)], [part(bars(2, 4), 3)])).toEqual([bars(2, 4)]);
  });

  it("is nothing where the range lies over clips", () => {
    expect(proposed([clipOn(1, 1, 4)], [part(bars(2, 3), 2)])).toEqual([]);
  });

  it("is only the gaps, not the clips between them", () => {
    expect(proposed([clipOn(1, 3, 1)], [part(bars(1, 5), 1, 4)])).toEqual([bars(1, 2), bars(4, 5)]);
  });

  it("leaves out a gap the part writes no note in, as a transform across a gap", () => {
    expect(proposed([clipOn(1, 1, 1), clipOn(2, 4, 1)], [part(bars(1, 4), 1, 4)])).toEqual([]);
  });

  it("keeps a gap whole when a note starts anywhere in it", () => {
    expect(proposed([], [part(bars(9, 12), 12)])).toEqual([bars(9, 12)]);
  });

  it("widens a range that starts and ends inside bars out to their bar lines", () => {
    const range = { startTick: 8 * BAR + 960, endTick: 9 * BAR + 960 };
    expect(proposed([], [{ ...part(range), added: [inBar(9, 960)] }])).toEqual([bars(9, 10)]);
  });

  it("starts after a clip that ends inside a bar, at the next bar line", () => {
    const ragged: ClipView = { ...clipOn(1, 1, 1), endTick: BAR + 960, lengthTicks: BAR + 960 };
    expect(proposed([ragged], [part(bars(1, 4), 3)])).toEqual([bars(3, 4)]);
  });

  it("stops at the project's end", () => {
    expect(proposed([], [part({ startTick: 10 * BAR, endTick: 14 * BAR }, 11)])).toEqual([bars(11, 12)]);
  });

  it("is nothing with no proposal", () => {
    expect(proposed([clipOn(1, 1, 1)], [])).toEqual([]);
  });

  it("known bug 52: bars a write leaves silent over a gap get a clip on accept, but no dashed block", () => {
    expect(proposed([clipOn(1, 3, 1)], [part(bars(1, 5), 1)])).toEqual([bars(1, 2)]);
  });

  it("known bug 52: two stretches joined over one unbroken gap are drawn as one block, where accept makes two clips", () => {
    expect(proposed([], [part(bars(1, 4), 1, 4)])).toEqual([bars(1, 4)]);
  });
});

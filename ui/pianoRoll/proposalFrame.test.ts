import { describe, expect, it } from "vitest";

import type { ProposalPart, ProposalView, ProposedNote } from "../bridge";
import { outsideTheProposal, proposalFrame, proposedNotesOf } from "./proposalFrame";

const BAR = 3_840;
const BEAT = 960;

const note = (pitch: number, startTick: number, durationTicks = BEAT): ProposedNote => ({ pitch, startTick, durationTicks, velocity: 100, lyric: "" });

const part = (added: ProposedNote[], range = { startTick: 0, endTick: 4 * BAR }): ProposalPart => ({ trackId: 1, range, removed: [], added, clips: [] });

const proposalOf = (id: number, parts: ProposalPart[]): ProposalView => ({
  id,
  variations: [],
  pickedForAll: null,
  tracks: [],
  parts,
  hearing: "proposal",
  notApplied: null,
});

describe("the frame a proposal asks for", () => {
  it("is none without a proposal on the showing track", () => {
    expect(proposalFrame(null)).toBeNull();
  });

  it("spans from the first proposed note's start to the last one's end", () => {
    const proposal = proposalOf(3, [part([note(60, 2 * BAR, BEAT), note(79, BAR), note(64, 5 * BAR, 2 * BEAT)])]);
    expect(proposalFrame(proposal)).toEqual({ id: 3, range: { startTick: BAR, endTick: 5 * BAR + 2 * BEAT } });
  });

  it("spans the bars the proposal changes when it only takes notes away", () => {
    const proposal = proposalOf(4, [part([], { startTick: 2 * BAR, endTick: 3 * BAR })]);
    expect(proposalFrame(proposal)).toEqual({ id: 4, range: { startTick: 2 * BAR, endTick: 3 * BAR } });
  });
});

describe("the notes a proposal adds on the showing track", () => {
  it("are none without a proposal", () => {
    expect(proposedNotesOf(null)).toEqual([]);
  });

  it("are its part's added notes", () => {
    const added = [note(79, 0)];
    expect(proposedNotesOf(proposalOf(1, [part(added)]))).toBe(added);
  });
});

describe("the bars dimmed outside a proposal", () => {
  const SONG = 8 * BAR;

  it("are none without a proposal on the showing track", () => {
    expect(outsideTheProposal(null, SONG)).toEqual([]);
    expect(outsideTheProposal(proposalOf(1, []), SONG)).toEqual([]);
  });

  it("are the bars before and after the ones it changes", () => {
    const proposal = proposalOf(1, [part([note(60, 4 * BAR)], { startTick: 4 * BAR, endTick: 6 * BAR })]);
    expect(outsideTheProposal(proposal, SONG)).toEqual([
      { startTick: 0, endTick: 4 * BAR },
      { startTick: 6 * BAR, endTick: SONG },
    ]);
  });

  it("leave out a proposed note that rings past the bars it changes", () => {
    const proposal = proposalOf(1, [part([note(60, 5 * BAR + 3 * BEAT, 2 * BEAT)], { startTick: 4 * BAR, endTick: 6 * BAR })]);
    expect(outsideTheProposal(proposal, SONG)).toEqual([
      { startTick: 0, endTick: 4 * BAR },
      { startTick: 6 * BAR + BEAT, endTick: SONG },
    ]);
  });

  it("are none on a side the proposal reaches to the song's edge", () => {
    const proposal = proposalOf(1, [part([], { startTick: 0, endTick: SONG })]);
    expect(outsideTheProposal(proposal, SONG)).toEqual([]);
  });
});

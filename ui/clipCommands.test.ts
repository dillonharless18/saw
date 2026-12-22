import { describe, expect, it } from "vitest";

import type { AddNote, ClipView, ProjectView } from "./bridge";
import { clipOnTrack, emptyClipOver, noteStep, oneEditOfNotes, splitAtThePlayhead } from "./clipCommands";

const BAR = 3_840;
const VERSE = 4;

describe("a split at the playhead", () => {
  it("is at the bar line at or before the playhead", () => {
    expect(splitAtThePlayhead(VERSE, 8 * BAR, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
    expect(splitAtThePlayhead(VERSE, 8 * BAR + 1, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
    expect(splitAtThePlayhead(VERSE, 9 * BAR - 1, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 9 });
  });

  it("is at bar 1 with the playhead at the start, for the core to refuse", () => {
    expect(splitAtThePlayhead(VERSE, 0, BAR)).toEqual({ type: "splitClip", clipId: VERSE, bar: 1 });
  });
});

const KEYS = 2;
const C4 = 60;
const QUARTER = 960;
const barsOf = (startTick: number, endTick: number): ClipView => ({ id: startTick, name: "", startTick, lengthTicks: endTick - startTick, endTick, offsetTicks: 0, loopEndTick: endTick, kind: "midi", waveform: null, audioReachTick: null, fades: null, crossfade: null });
const PROJECT_END = 16 * BAR;
const verseAndOutro = [barsOf(0, 8 * BAR), barsOf(12 * BAR, 16 * BAR)];
const addAt = (startTick: number, durationTicks = QUARTER): AddNote => ({
  type: "addNote",
  trackId: KEYS,
  pitch: C4,
  startTick,
  durationTicks,
  velocity: 100,
});

describe("the step that adds a note by hand", () => {
  it("is the note alone when a clip holds every tick it plays", () => {
    const add = addAt(7 * BAR);

    expect(noteStep(add, verseAndOutro)).toEqual({ type: "command", command: add });
  });

  it("first fills the gaps over the ticks it plays when it starts where no clip is", () => {
    const add = addAt(9 * BAR);

    expect(noteStep(add, verseAndOutro)).toEqual({
      type: "commands",
      commands: [{ type: "fillGaps", trackId: KEYS, startTick: 9 * BAR, endTick: 9 * BAR + QUARTER }, add],
    });
  });

  it("first fills the gaps when it starts in a clip and plays on into bars with none", () => {
    const add = addAt(7 * BAR, 3 * BAR);

    expect(noteStep(add, verseAndOutro)).toEqual({
      type: "commands",
      commands: [{ type: "fillGaps", trackId: KEYS, startTick: 7 * BAR, endTick: 10 * BAR }, add],
    });
  });

  it("is the note alone when it plays across two clips that meet", () => {
    const add = addAt(7 * BAR, 2 * BAR);

    expect(noteStep(add, [barsOf(8 * BAR, 9 * BAR), barsOf(0, 8 * BAR)])).toEqual({ type: "command", command: add });
  });

  it("fills on a track with no clips at all", () => {
    expect(noteStep(addAt(0), [])).toMatchObject({ type: "commands" });
  });
});

describe("the step that adds several notes by hand as one edit", () => {
  it("is the notes alone when a clip holds every tick they play", () => {
    const adds = [addAt(0), addAt(7 * BAR + 3 * QUARTER)];

    expect(oneEditOfNotes(adds, verseAndOutro, PROJECT_END)).toEqual({ type: "commands", commands: adds });
  });

  it("first fills the gaps over the span from the first note's start to the last one's end when it reaches bars with no clip", () => {
    const adds = [addAt(9 * BAR + QUARTER, 2 * QUARTER), addAt(9 * BAR)];

    expect(oneEditOfNotes(adds, verseAndOutro, PROJECT_END)).toEqual({
      type: "commands",
      commands: [{ type: "fillGaps", trackId: KEYS, startTick: 9 * BAR, endTick: 9 * BAR + 3 * QUARTER }, ...adds],
    });
  });

  it("fills over the whole span when its notes sit in the clips on either side of a gap", () => {
    const adds = [addAt(7 * BAR), addAt(12 * BAR)];

    expect(oneEditOfNotes(adds, verseAndOutro, PROJECT_END)).toEqual({
      type: "commands",
      commands: [{ type: "fillGaps", trackId: KEYS, startTick: 7 * BAR, endTick: 12 * BAR + QUARTER }, ...adds],
    });
  });

  it("is the notes alone when the last one rings on past the end of the project from a clip that reaches it", () => {
    const adds = [addAt(PROJECT_END - QUARTER, 2 * QUARTER)];

    expect(oneEditOfNotes(adds, verseAndOutro, PROJECT_END)).toEqual({ type: "commands", commands: adds });
  });

  it("fills only up to the end of the project", () => {
    const adds = [addAt(9 * BAR, 8 * BAR)];

    expect(oneEditOfNotes(adds, verseAndOutro, PROJECT_END)).toEqual({
      type: "commands",
      commands: [{ type: "fillGaps", trackId: KEYS, startTick: 9 * BAR, endTick: PROJECT_END }, ...adds],
    });
  });

  it("is an empty edit with no fill when there are no notes", () => {
    expect(oneEditOfNotes([], [], PROJECT_END)).toEqual({ type: "commands", commands: [] });
  });
});

describe("an empty clip drawn on a track", () => {
  it("is made over the bars drawn and left for the core to name after its track", () => {
    expect(emptyClipOver(KEYS, { startTick: 8 * BAR, endTick: 12 * BAR })).toEqual({
      type: "createClip",
      trackId: KEYS,
      startTick: 8 * BAR,
      endTick: 12 * BAR,
      name: "",
    });
  });
});

describe("the clip a track holds", () => {
  const verse = { id: 4, startTick: 0 } as ClipView;
  const chorus = { id: 5, startTick: 4 * BAR } as ClipView;
  const song = { tracks: [{ id: 1, clips: [verse] }, { id: 2, clips: [chorus] }] } as Pick<ProjectView, "tracks">;

  it("is found on its own track", () => {
    expect(clipOnTrack(song, 2, 5)).toBe(chorus);
  });

  it("is not found on another track, with no track, with no clip or with no project", () => {
    expect(clipOnTrack(song, 1, 5)).toBeUndefined();
    expect(clipOnTrack(song, null, 5)).toBeUndefined();
    expect(clipOnTrack(song, 1, null)).toBeUndefined();
    expect(clipOnTrack(null, 1, 4)).toBeUndefined();
  });
});

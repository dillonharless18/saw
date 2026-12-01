import { describe, expect, it } from "vitest";

import type { AddNote, ClipView } from "./bridge";
import { noteStep, splitAtThePlayhead } from "./clipCommands";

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
const barsOf = (startTick: number, endTick: number): ClipView => ({ id: startTick, name: "", startTick, lengthTicks: endTick - startTick, endTick, kind: "midi" });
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

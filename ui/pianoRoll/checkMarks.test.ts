import { describe, expect, it } from "vitest";

import type { NoteRef, NoteView, ProjectView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { noteRect, semitoneRows, type Viewport } from "./geometry";
import { markRing, rollPicture } from "./rollPicture";

const BAR = 3_840;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const note = (noteId: number, startTick: number): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch: 60, startTick, durationTicks: 960, velocity: 100, lyric: "la" });
const twoNotes: ProjectView = { ...emptyProject, trackId: 1, notes: [note(1, 0), note(2, 960)] };

const pictureMarking = (marked: readonly NoteRef[]) =>
  rollPicture({ project: twoNotes, behind: [], marked, live: [], vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: BAR }, rows: [], gutter: 0 });

describe("the marks layer", () => {
  it("rings each marked note on the track shown, whichever checker marked it", () => {
    expect(pictureMarking([{ clipId: 1, noteId: 2 }]).marks).toEqual([markRing(noteRect(twoNotes.notes[1], vp))]);
  });

  it("draws nothing for notes that aren't there, and nothing when nothing is marked", () => {
    expect(pictureMarking([{ clipId: 9, noteId: 9 }]).marks).toEqual([]);
    expect(pictureMarking([]).marks).toEqual([]);
  });
});

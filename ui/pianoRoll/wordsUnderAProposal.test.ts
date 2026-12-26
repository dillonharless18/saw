import { describe, expect, it } from "vitest";

import type { LiveNoteView, NoteView, ProjectView, ProposalView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, type Viewport } from "./geometry";
import { rollPicture } from "./rollPicture";

const BAR = 3_840;
const BEAT = 960;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const song: ProjectView = { ...emptyProject, trackId: 1, lengthTicks: 2 * BAR };

const sungNote = (noteId: number, pitch: number, startTick: number, lyric: string): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch, startTick, durationTicks: BEAT, velocity: 100, lyric });
const addedNote = (pitch: number, startTick: number, lyric: string) => ({ pitch, startTick, durationTicks: BEAT, velocity: 100, lyric });

const KEPT_OVER_THE_EDGE = sungNote(1, 60, BAR - BEAT / 2, "far");
const REPLACED = sungNote(2, 62, BAR, "home");
const ALONE = sungNote(3, 64, BAR + 2 * BEAT, "on");
const WORDLESS = sungNote(4, 65, BAR, "");
const NOTES = [KEPT_OVER_THE_EDGE, REPLACED, ALONE, WORDLESS];

const resung = (hearing: "proposal" | "original"): ProposalView => ({
  id: 1,
  variations: [],
  pickedForAll: null,
  tracks: [],
  parts: [
    {
      trackId: 1,
      range: { startTick: BAR, endTick: 2 * BAR },
      removed: [{ clipId: 1, noteId: 2 }],
      added: [addedNote(60, BAR, "near"), addedNote(62, BAR, "here"), addedNote(67, BAR, "new"), addedNote(65, BAR, "say")],
      clips: [],
    },
  ],
  hearing,
  notApplied: null,
});

const pictureOf = (project: ProjectView, live: readonly LiveNoteView[] = []) =>
  rollPicture({ project, behind: [], marked: [], live, vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: 0 }, rows: [], gutter: 0 });

const wordsOf = (picture: ReturnType<typeof pictureOf>) => ({
  notes: picture.notes.map(({ lyric }) => lyric?.text ?? null),
  added: picture.added.map(({ lyric }) => lyric?.text ?? null),
});

describe("a proposed note's word and an original note's word on one spot (bug 598)", () => {
  it("writes only the original's word while Original is pressed, and every word alone on its spot", () => {
    expect(wordsOf(pictureOf({ ...song, notes: NOTES, proposal: resung("original") }))).toEqual({
      notes: ["far", "home", "on", null],
      added: [null, null, "new", "say"],
    });
  });

  it("writes only Claude's word while the proposal is showing, and every word alone on its spot", () => {
    expect(wordsOf(pictureOf({ ...song, notes: NOTES, proposal: resung("proposal") }))).toEqual({
      notes: [null, null, "on", null],
      added: ["near", "here", "new", "say"],
    });
  });

  it("changes nothing but the words: notes, outlines and fills are drawn as they were", () => {
    for (const hearing of ["original", "proposal"] as const) {
      const shown = pictureOf({ ...song, notes: NOTES, proposal: resung(hearing) });
      const withoutWords = pictureOf({ ...song, notes: NOTES.map((note) => ({ ...note, lyric: "" })), proposal: { ...resung(hearing), parts: resung(hearing).parts.map((part) => ({ ...part, added: part.added.map((note) => ({ ...note, lyric: "" })) })) } });
      expect(shown.notes.map(({ lyric: _, ...rest }) => rest)).toEqual(withoutWords.notes.map(({ lyric: _, ...rest }) => rest));
      expect(shown.added.map(({ lyric: _, ...rest }) => rest)).toEqual(withoutWords.added.map(({ lyric: _, ...rest }) => rest));
    }
  });

  it("writes every word once the proposal is decided", () => {
    expect(wordsOf(pictureOf({ ...song, notes: NOTES, proposal: null })).notes).toEqual(["far", "home", "on", null]);
  });
});

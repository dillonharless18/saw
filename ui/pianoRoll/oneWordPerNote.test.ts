import { describe, expect, it } from "vitest";

import type { LiveNoteView, NoteView, ProjectView, ProposalView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, tickToX, type Viewport } from "./geometry";
import { livePaint, rollPicture, velocityAlpha } from "./rollPicture";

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

describe("a word on a note under a live note (bug 577)", () => {
  const sung = sungNote(1, 60, BAR, "la");
  const played: LiveNoteView = { pitch: 60, startTick: BAR + BEAT / 4, durationTicks: BEAT / 2, velocity: 127 };
  const liveShade = `note ${livePaint(played, vp).alpha.toFixed(3)}`;
  const body = `note ${velocityAlpha(100).toFixed(3)}`;
  const layersOf = (stretches: { from: number; to: number; over: { colour: string; alpha: number }[] }[] | undefined) =>
    stretches?.map(({ from, to, over }) => [from, to, over.map(({ colour, alpha }) => `${colour} ${alpha.toFixed(3)}`)]);
  const x = (tick: number) => tickToX(tick, vp);

  it("is written over the live note where it lies, in the ink that reads over the note and the live note, and where it was elsewhere", () => {
    const picture = pictureOf({ ...song, notes: [sung] }, [played]);
    expect(layersOf(picture.notes[0].lyric?.readableOver)).toEqual([
      [x(BAR), x(BAR + BEAT / 4), ["keyWhite 1.000", body]],
      [x(BAR + (3 * BEAT) / 4), x(BAR + BEAT), ["keyWhite 1.000", body]],
    ]);
    expect(layersOf(picture.wordsOverLive[0]?.readableOver)).toEqual([[x(BAR + BEAT / 4), x(BAR + (3 * BEAT) / 4), ["keyWhite 1.000", body, liveShade]]]);
    expect(picture.wordsOverLive[0]?.text).toBe("la");
  });

  it("is written once, where it was, with no live note on its row", () => {
    const picture = pictureOf({ ...song, notes: [sung] }, [{ ...played, pitch: 62 }]);
    expect(layersOf(picture.notes[0].lyric?.readableOver)).toEqual([[x(BAR), x(BAR + BEAT), ["keyWhite 1.000", body]]]);
    expect(picture.wordsOverLive).toEqual([]);
  });

  it("counts a later note on its row under the part written over the live note, as it is painted there too", () => {
    const later = { ...sungNote(2, 60, BAR + BEAT / 2, ""), velocity: 1 };
    const picture = pictureOf({ ...song, notes: [sung, later] }, [played]);
    expect(layersOf(picture.wordsOverLive[0]?.readableOver)).toEqual([
      [x(BAR + BEAT / 4), x(BAR + BEAT / 2), ["keyWhite 1.000", body, liveShade]],
      [x(BAR + BEAT / 2), x(BAR + (3 * BEAT) / 4), ["keyWhite 1.000", body, `note ${velocityAlpha(1).toFixed(3)}`, liveShade]],
    ]);
  });
});

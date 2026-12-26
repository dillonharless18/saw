import { describe, expect, it } from "vitest";

import type { LiveNoteView, NoteView, ProjectView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, tickToX, type Viewport } from "./geometry";
import { livePaint, rollPicture, velocityAlpha } from "./rollPicture";

const BAR = 3_840;
const BEAT = 960;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const song: ProjectView = { ...emptyProject, trackId: 1, lengthTicks: 2 * BAR };

const sungNote = (noteId: number, pitch: number, startTick: number, lyric: string): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch, startTick, durationTicks: BEAT, velocity: 100, lyric });

const pictureOf = (project: ProjectView, live: readonly LiveNoteView[] = []) =>
  rollPicture({ project, behind: [], marked: [], live, vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: 0 }, rows: [], gutter: 0 });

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

  it("is not written again where a later note on its row covers it, so two overlapping notes' words do not meet over a live note", () => {
    const later = { ...sungNote(2, 60, BAR + BEAT / 2, "lo"), velocity: 1 };
    const picture = pictureOf({ ...song, notes: [sung, later] }, [played]);
    expect(picture.wordsOverLive.map(({ text }) => text)).toEqual(["la", "lo"]);
    expect(layersOf(picture.wordsOverLive[0].readableOver)).toEqual([[x(BAR + BEAT / 4), x(BAR + BEAT / 2), ["keyWhite 1.000", body, liveShade]]]);
    expect(layersOf(picture.notes[0].lyric?.readableOver)).toEqual([
      [x(BAR), x(BAR + BEAT / 4), ["keyWhite 1.000", body]],
      [x(BAR + BEAT / 2), x(BAR + BEAT), ["keyWhite 1.000", body]],
    ]);
  });

  it("counts an earlier note on its row under the part written over the live note", () => {
    const earlier = { ...sungNote(2, 60, BAR - BEAT / 2, ""), velocity: 1 };
    const picture = pictureOf({ ...song, notes: [earlier, sung] }, [played]);
    expect(layersOf(picture.wordsOverLive[0]?.readableOver)).toEqual([
      [x(BAR + BEAT / 4), x(BAR + BEAT / 2), ["keyWhite 1.000", `note ${velocityAlpha(1).toFixed(3)}`, body, liveShade]],
      [x(BAR + BEAT / 2), x(BAR + (3 * BEAT) / 4), ["keyWhite 1.000", body, liveShade]],
    ]);
  });
});

import { describe, expect, it } from "vitest";

import type { LiveNoteView, NoteView, ProjectView, ProposalView, RepeatView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, type Viewport } from "./geometry";
import { livePaint, proposedVelocityAlpha, repeatPaint, rollPicture, velocityAlpha, type RollPicture } from "./rollPicture";

const BAR = 3_840;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: BAR, durationTicks: 960, velocity: 100, lyric: "la" };
const repeat = (trackId: number, pitch = 60): RepeatView => ({ clipId: 1, trackId, pitch, startTick: BAR, durationTicks: 960, velocity: 64 });
const played: LiveNoteView = { pitch: 60, startTick: BAR, durationTicks: 960, velocity: 90 };
const addingASungNote: ProposalView = {
  id: 1,
  variations: [],
  pickedForAll: null,
  tracks: [],
  parts: [{ trackId: 1, range: { startTick: BAR, endTick: 2 * BAR }, removed: [], added: [{ pitch: 60, startTick: BAR, durationTicks: 960, velocity: 100, lyric: "la" }], clips: [] }],
  hearing: "proposal",
  notApplied: null,
};

const pictureOf = (project: ProjectView, live: readonly LiveNoteView[] = []) =>
  rollPicture({ project, behind: [], marked: [], live, vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: 2 * BAR }, rows: [], gutter: 0 });

const under = (lyric: RollPicture["notes"][number]["lyric"]) => lyric?.readableOver.map(({ over }) => over.map(({ colour, alpha }) => `${colour} ${alpha.toFixed(3)}`));

const repeatShade = `note ${repeatPaint(repeat(1), vp).alpha.toFixed(3)}`;
const liveShade = `note ${livePaint(played, vp).alpha.toFixed(3)}`;

describe("what the roll paints under a word, besides the ground and the track's notes", () => {
  const song: ProjectView = { ...emptyProject, trackId: 1, lengthTicks: 2 * BAR };

  it("has a repeat of the shown track under a word on a note of its row, at the strength the repeat is drawn", () => {
    const { notes } = pictureOf({ ...song, notes: [sung], repeats: [repeat(1)] });
    expect(under(notes[0].lyric)).toEqual([["keyWhite 1.000", "cycleRegion 1.000", repeatShade, `note ${velocityAlpha(100).toFixed(3)}`]]);
  });

  it("has no repeat under the word that is another track's, or on another row", () => {
    const { notes } = pictureOf({ ...song, notes: [sung], repeats: [repeat(2), repeat(1, 62)] });
    expect(under(notes[0].lyric)).toEqual([["keyWhite 1.000", "cycleRegion 1.000", `note ${velocityAlpha(100).toFixed(3)}`]]);
  });

  it("has a repeat and a live note under a word on a note a proposal would add, both being painted before it", () => {
    const { added } = pictureOf({ ...song, repeats: [repeat(1)], proposal: addingASungNote }, [played]);
    expect(under(added[0].lyric)).toEqual([["keyWhite 1.000", "cycleRegion 1.000", repeatShade, liveShade, `noteProposed ${proposedVelocityAlpha(100).toFixed(3)}`]]);
  });
});

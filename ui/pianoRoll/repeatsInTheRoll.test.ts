import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView, RepeatView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { boxSelection, pressOutcome, type Drag } from "./editing";
import { semitoneRows, type Viewport } from "./geometry";
import { rollPicture, velocityAlpha } from "./rollPicture";

const BAR = 3_840;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const source: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" };
const repeat = (trackId: number): RepeatView => ({ clipId: 1, trackId, pitch: 60, startTick: BAR, durationTicks: 960, velocity: 100 });
const looped: ProjectView = { ...emptyProject, trackId: 1, notes: [source], repeats: [repeat(1), repeat(2)] };
const ON_THE_REPEAT = { x: 400, y: 230 };

const pictureOf = (project: ProjectView) =>
  rollPicture({
    project,
    behind: [],
    marked: [],
    live: [],
    vp,
    playheadTick: 0,
    selection: [],
    drag: null,
    grid: 240,
    cycle: { startTick: 0, endTick: 2 * BAR },
    rows: [],
    gutter: 0,
  });

describe("a loop's repeats in the note area", () => {
  it("are drawn faint, for the track showing only, where the repeat sounds", () => {
    const { repeats, notes } = pictureOf(looped);

    expect(repeats).toHaveLength(1);
    expect(Math.floor(repeats[0].rect.x)).toBe(384);
    expect(repeats[0].alpha).toBeLessThan(velocityAlpha(100) / 2);
    expect(notes).toHaveLength(1);
  });

  it("are never hit by a press: it lands on empty grid", () => {
    expect(pressOutcome(ON_THE_REPEAT, { shift: false, pencil: false }, looped, [], vp, null)).toEqual({ kind: "box" });
    expect(pressOutcome(ON_THE_REPEAT, { shift: true, pencil: false }, looped, [], vp, null)).toEqual({ kind: "box" });
  });

  it("are never box-selected", () => {
    const box: Drag = { kind: "box", origin: { x: 300, y: 0 }, current: { x: 700, y: 480 }, notes: [], additive: false, clicks: 1 };

    expect(boxSelection(box, looped.notes, [], vp)).toEqual([]);
  });
});

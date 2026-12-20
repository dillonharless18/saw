import { describe, expect, it } from "vitest";

import type { ProjectView, ProposalView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, type Viewport } from "./geometry";
import { rollPicture } from "./rollPicture";

const BAR = 3_840;
const SONG = 8 * BAR;
const vp: Viewport = { startTick: 0, endTick: SONG, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 800, height: 480 };

const overBarsFiveToEight: ProposalView = {
  id: 1,
  variations: [],
  pickedForAll: null,
  tracks: [],
  parts: [{ trackId: 1, range: { startTick: 4 * BAR, endTick: SONG }, removed: [], added: [], clips: [] }],
  hearing: "proposal",
  notApplied: null,
};

const pictureOf = (project: ProjectView) =>
  rollPicture({ project, behind: [], marked: [], live: [], vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: SONG }, rows: [], gutter: 0 });

describe("the roll with a proposal open", () => {
  const song: ProjectView = { ...emptyProject, trackId: 1, lengthTicks: SONG };

  it("dims the bars before the proposal's", () => {
    expect(pictureOf({ ...song, proposal: overBarsFiveToEight }).outside).toEqual([
      { colour: "outsideProposal", rect: { x: 0, y: 0, width: 400, height: 480 } },
    ]);
  });

  it("dims nothing once the proposal is decided", () => {
    expect(pictureOf({ ...song, proposal: null }).outside).toEqual([]);
  });
});

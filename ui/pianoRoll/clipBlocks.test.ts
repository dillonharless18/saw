import { describe, expect, it } from "vitest";

import type { ClipView } from "../bridge";
import { clipOverBars } from "../testing/fakeBridge";
import { clipBlocks, clipBlockName, drawnBlock, gapsBetween, overviewBlocks, placedClipName, proposedBlock, repeatBlocks } from "./clipBlocks";

const BAR = 3_840;
const LENGTH = 8 * BAR;
const PX_PER_BAR = 100;
const fittedView = { startTick: 0, endTick: LENGTH, width: 8 * PX_PER_BAR };

const clip = (id: number, firstBar: number, bars: number) => clipOverBars(id, `Clip ${id}`, firstBar, bars, BAR);

const blocksOf = (clips: ClipView[], view = fittedView) => clipBlocks(clips, view, BAR);

describe("a clip's block", () => {
  it("lines up with the bars the clip covers", () => {
    expect(blocksOf([clip(1, 3, 2), clip(2, 7, 2)])).toEqual([
      { id: 1, missing: false, name: "Clip 1", left: 2 * PX_PER_BAR, width: 2 * PX_PER_BAR, firstBar: 3, lastBar: 4 },
      { id: 2, missing: false, name: "Clip 2", left: 6 * PX_PER_BAR, width: 2 * PX_PER_BAR, firstBar: 7, lastBar: 8 },
    ]);
  });

  it("follows the view as it zooms and scrolls", () => {
    const barsTwoToFive = { startTick: BAR, endTick: 5 * BAR, width: 800 };

    expect(blocksOf([clip(1, 3, 2)], barsTwoToFive)).toEqual([{ id: 1, missing: false, name: "Clip 1", left: 200, width: 400, firstBar: 3, lastBar: 4 }]);
  });

  it("is cut where the view ends, and keeps the bars of the whole clip", () => {
    const barsFourToFive = { startTick: 3 * BAR, endTick: 5 * BAR, width: 800 };

    expect(blocksOf([clip(1, 3, 2), clip(2, 5, 2)], barsFourToFive)).toEqual([
      { id: 1, missing: false, name: "Clip 1", left: 0, width: 400, firstBar: 3, lastBar: 4 },
      { id: 2, missing: false, name: "Clip 2", left: 400, width: 400, firstBar: 5, lastBar: 6 },
    ]);
  });

  it("is left out while the clip is wholly out of view", () => {
    const barsOneToTwo = { startTick: 0, endTick: 2 * BAR, width: 800 };

    expect(blocksOf([clip(1, 3, 2)], barsOneToTwo)).toEqual([]);
  });

  it("ends where the clip stops being heard, though the clip runs past it", () => {
    const cutAtTheProjectsEnd = { ...clip(1, 1, 12), endTick: LENGTH };

    expect(blocksOf([cutAtTheProjectsEnd])).toEqual([{ id: 1, missing: false, name: "Clip 1", left: 0, width: 8 * PX_PER_BAR, firstBar: 1, lastBar: 8 }]);
  });

  it("is left out when the clip starts past the project's end", () => {
    const whollyPastTheEnd = { ...clip(1, 10, 1), endTick: 9 * BAR };

    expect(blocksOf([whollyPastTheEnd], { startTick: 0, endTick: 12 * BAR, width: 1200 })).toEqual([]);
  });

  it("covers each bar a clip off the bar lines reaches into", () => {
    const fromBeatTwoOfBarTwo = { id: 1, name: "Verse", startTick: BAR + 960, lengthTicks: BAR, endTick: 2 * BAR + 960, offsetTicks: 0, loopEndTick: 2 * BAR + 960, kind: "midi" as const, waveform: null, audioReachTick: null, fades: null, crossfade: null };

    expect(blocksOf([fromBeatTwoOfBarTwo])[0]).toMatchObject({ firstBar: 2, lastBar: 3 });
  });
});

describe("a clip block's name", () => {
  it("says the clip's name and the bars it covers", () => {
    expect(clipBlockName({ name: "Verse", firstBar: 3, lastBar: 4 })).toBe("Verse, bars 3 to 4");
    expect(clipBlockName({ name: "Verse", firstBar: 5, lastBar: 5 })).toBe("Verse, bar 5");
  });

  it("carries the clip's name", () => {
    expect(blocksOf([{ ...clip(1, 3, 2), name: "Chorus" }])[0]).toMatchObject({ name: "Chorus" });
  });
});

describe("an audio clip whose file is missing", () => {
  const missing = { ...clip(1, 3, 2), name: "Vox", kind: "missingAudio" as const };

  it("is a missing block, and so are its repeats", () => {
    expect(blocksOf([missing])[0]).toMatchObject({ missing: true });
    expect(repeatBlocks([{ ...missing, loopEndTick: 8 * BAR }], { startTick: 0, endTick: LENGTH, width: 1200 }, BAR)[0]).toMatchObject({ missing: true });
  });

  it("is named as missing, where one whose audio is there is not", () => {
    expect(placedClipName(blocksOf([missing])[0])).toBe("Vox, bars 3 to 4: its audio file is missing");
    expect(placedClipName(blocksOf([{ ...missing, kind: "audio" }])[0])).toBe("Vox, bars 3 to 4");
  });
});

describe("the gaps between a track's clips", () => {
  it("are the bars of the project no clip covers, in order, whatever order the clips come in", () => {
    expect(gapsBetween([clip(2, 6, 1), clip(1, 3, 2)], LENGTH)).toEqual([
      { startTick: 0, endTick: 2 * BAR },
      { startTick: 4 * BAR, endTick: 5 * BAR },
      { startTick: 6 * BAR, endTick: LENGTH },
    ]);
  });

  it("are none when the clips cover the project, touching end to start", () => {
    expect(gapsBetween([clip(1, 1, 4), clip(2, 5, 4)], LENGTH)).toEqual([]);
  });

  it("are the whole project when the track has no clips", () => {
    expect(gapsBetween([], LENGTH)).toEqual([{ startTick: 0, endTick: LENGTH }]);
  });

  it("leave out a loop's repeats, which no clip may be made over", () => {
    const loopedToBar4 = { ...clip(1, 1, 2), loopEndTick: 4 * BAR };

    expect(gapsBetween([loopedToBar4, clip(2, 7, 2)], LENGTH)).toEqual([{ startTick: 4 * BAR, endTick: 6 * BAR }]);
  });

  it("stop at the project's end, past which a clip may reach", () => {
    expect(gapsBetween([clip(1, 1, 2), clip(2, 8, 4)], LENGTH)).toEqual([{ startTick: 2 * BAR, endTick: 7 * BAR }]);
  });
});

describe("the block of a clip being drawn", () => {
  it("lines up with the bars drawn and is named as a new clip", () => {
    const drawn = drawnBlock({ startTick: 2 * BAR, endTick: 4 * BAR }, fittedView, BAR);

    expect(drawn).toEqual({ name: "New clip", left: 2 * PX_PER_BAR, width: 2 * PX_PER_BAR, firstBar: 3, lastBar: 4 });
    expect(drawn && clipBlockName(drawn)).toBe("New clip, bars 3 to 4");
  });

  it("is left out while the bars drawn are out of view", () => {
    expect(drawnBlock({ startTick: 2 * BAR, endTick: 4 * BAR }, { startTick: 5 * BAR, endTick: 7 * BAR, width: 800 }, BAR)).toBeNull();
  });
});

describe("the block of a clip a proposal would make", () => {
  it("lines up with the bars of the gap and is named as a proposed clip", () => {
    const proposed = proposedBlock({ startTick: 4 * BAR, endTick: 6 * BAR }, fittedView, BAR);

    expect(proposed).toEqual({ name: "Proposed clip", left: 4 * PX_PER_BAR, width: 2 * PX_PER_BAR, firstBar: 5, lastBar: 6 });
    expect(proposed && clipBlockName(proposed)).toBe("Proposed clip, bars 5 to 6");
  });
});

describe("a clip's block in the overview", () => {
  const WHOLE_PROJECT_IN_PERCENT = 100;
  const PERCENT_PER_BAR = WHOLE_PROJECT_IN_PERCENT / (LENGTH / BAR);

  it("spans the share of the whole project that its bars take", () => {
    expect(overviewBlocks([clip(1, 1, 2), clip(2, 5, 4)], LENGTH, BAR)).toEqual([
      { id: 1, missing: false, name: "Clip 1", left: 0, width: 2 * PERCENT_PER_BAR, firstBar: 1, lastBar: 2 },
      { id: 2, missing: false, name: "Clip 2", left: 4 * PERCENT_PER_BAR, width: 4 * PERCENT_PER_BAR, firstBar: 5, lastBar: 8 },
    ]);
  });

  it("is cut at the project's end", () => {
    expect(overviewBlocks([clip(1, 7, 4), clip(2, 9, 1)], LENGTH, BAR)).toEqual([
      { id: 1, missing: false, name: "Clip 1", left: 6 * PERCENT_PER_BAR, width: 2 * PERCENT_PER_BAR, firstBar: 7, lastBar: 10 },
    ]);
  });
});

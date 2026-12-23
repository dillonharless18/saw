import { describe, expect, it } from "vitest";

import { padRows, pitchToY, rowHeight, semitoneRows, type Rows, type Viewport } from "./geometry";
import { gridHeightFor, LEAST_PAD_ROW_HEIGHT, rowsBandOf, rowsOverflow, scrollTopAtTheFoot, scrollTopShowing, wheelGoesTo } from "./rowScroll";

const SHORT_EDITOR_HEIGHT = 260;
const kitOf = (pads: number): Rows => padRows(Array.from({ length: pads }, (_, place) => ({ pitch: 36 + place })));
const EIGHT = kitOf(8);
const THIRTEEN = kitOf(13);
const TWENTY_THREE = kitOf(23);

const viewportOf = (rows: Rows, frameHeight: number): Viewport => ({
  startTick: 0,
  endTick: 3_840,
  rows,
  width: 768,
  height: gridHeightFor(rows, frameHeight),
});

const rowsFrom = (rows: Rows) => (rows.kind === "pads" ? rows.padPitches : []);

describe("how tall the step grid is", () => {
  it("eight pads share a short editor's height, as they always did", () => {
    expect(gridHeightFor(EIGHT, SHORT_EDITOR_HEIGHT)).toBe(SHORT_EDITOR_HEIGHT);
    expect(rowHeight(viewportOf(EIGHT, SHORT_EDITOR_HEIGHT))).toBe(32.5);
  });

  it.each([
    ["eight", EIGHT, 260],
    ["thirteen", THIRTEEN, 416],
    ["twenty-three", TWENTY_THREE, 736],
  ])("%s pads in a short editor: the grid is %i px tall", (_name, rows, height) => {
    expect(gridHeightFor(rows, SHORT_EDITOR_HEIGHT)).toBe(height);
  });

  it.each([
    ["eight", EIGHT],
    ["thirteen", THIRTEEN],
    ["twenty-three", TWENTY_THREE],
  ])("with %s pads no row is thinner than the least height, at any editor height", (_name, rows) => {
    for (const frameHeight of [1, 120, SHORT_EDITOR_HEIGHT, 480, 2_000]) {
      expect(rowHeight(viewportOf(rows, frameHeight))).toBeGreaterThanOrEqual(LEAST_PAD_ROW_HEIGHT);
    }
  });

  it.each([
    ["eight", EIGHT],
    ["thirteen", THIRTEEN],
    ["twenty-three", TWENTY_THREE],
  ])("with %s pads every row lies inside the grid, top pad first and the kick's row ending at its foot", (_name, rows) => {
    const vp = viewportOf(rows, SHORT_EDITOR_HEIGHT);
    const pitches = rowsFrom(rows);
    const tops = pitches.map((pitch) => pitchToY(pitch, vp));
    expect(Math.min(...tops)).toBe(0);
    expect(pitchToY(pitches[0], vp) + rowHeight(vp)).toBe(vp.height);
  });

  it("rows that fit share a taller editor's whole height", () => {
    expect(gridHeightFor(THIRTEEN, 480)).toBe(480);
  });

  it("a track of pitches keeps the editor's height: its rows share it", () => {
    expect(gridHeightFor(semitoneRows({ lowPitch: 0, highPitch: 127 }), SHORT_EDITOR_HEIGHT)).toBe(SHORT_EDITOR_HEIGHT);
  });

  it("an editor not laid out yet has no grid", () => {
    expect(gridHeightFor(TWENTY_THREE, 0)).toBe(0);
  });
});

describe("whether the rows overflow the editor", () => {
  it.each([
    ["eight", EIGHT, false],
    ["thirteen", THIRTEEN, true],
    ["twenty-three", TWENTY_THREE, true],
  ])("%s pads in a short editor", (_name, rows, overflows) => {
    expect(rowsOverflow(rows, SHORT_EDITOR_HEIGHT)).toBe(overflows);
  });
});

describe("bringing rows into view", () => {
  const FRAME = { scrollTop: 100, height: 260 };

  it("the foot of rows that overflow is their last screenful, where the kick is", () => {
    expect(scrollTopAtTheFoot(TWENTY_THREE, SHORT_EDITOR_HEIGHT)).toBe(476);
  });

  it("rows that fit have nothing to scroll to", () => {
    expect(scrollTopAtTheFoot(EIGHT, SHORT_EDITOR_HEIGHT)).toBe(0);
  });

  it("stays put when the rows already show", () => {
    expect(scrollTopShowing({ top: 120, bottom: 152 }, FRAME)).toBe(100);
  });

  it("scrolls up just far enough for a row above", () => {
    expect(scrollTopShowing({ top: 64, bottom: 96 }, FRAME)).toBe(64);
  });

  it("scrolls down just far enough for a row below", () => {
    expect(scrollTopShowing({ top: 384, bottom: 416 }, FRAME)).toBe(156);
  });

  it("stays put when the rows are taller than the editor", () => {
    expect(scrollTopShowing({ top: 0, bottom: 736 }, FRAME)).toBe(100);
  });

  it("the rows of the chosen hits run from the top of the highest to the foot of the lowest", () => {
    const vp = viewportOf(THIRTEEN, SHORT_EDITOR_HEIGHT);
    expect(rowsBandOf([36, 38], vp)).toEqual({ top: 320, bottom: 416 });
  });

  it("hits off the rows showing have no span", () => {
    const vp = viewportOf(THIRTEEN, SHORT_EDITOR_HEIGHT);
    expect(rowsBandOf([], vp)).toBeNull();
    expect(rowsBandOf([99], vp)).toBeNull();
  });
});

describe("what a wheel over the editor scrolls", () => {
  const wheel = { deltaX: 0, deltaY: 30, zooming: false };

  it("up and down over a step grid whose rows overflow scrolls the rows", () => {
    expect(wheelGoesTo(wheel, { overRows: true, overflowing: true })).toBe("rows");
  });

  it("up and down scrolls time while every row shows, as before", () => {
    expect(wheelGoesTo(wheel, { overRows: true, overflowing: false })).toBe("time");
  });

  it("up and down over the ruler, the clips or a lane scrolls time", () => {
    expect(wheelGoesTo(wheel, { overRows: false, overflowing: true })).toBe("time");
  });

  it("sideways scrolls time", () => {
    expect(wheelGoesTo({ ...wheel, deltaX: 40 }, { overRows: true, overflowing: true })).toBe("time");
  });

  it("a pinch zooms time", () => {
    expect(wheelGoesTo({ ...wheel, zooming: true }, { overRows: true, overflowing: true })).toBe("time");
  });
});

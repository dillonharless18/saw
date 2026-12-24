import { describe, expect, it } from "vitest";

import { semitoneRows, type Viewport } from "./geometry";
import { RULER_HEIGHT, rulerPicture, type RulerScene } from "./rulerPicture";

const twoBars: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };

const scene: RulerScene = {
  viewport: twoBars,
  gutter: 44,
  meter: { ticksPerBeat: 960, ticksPerBar: 3_840 },
  playheadTick: 1_000,
  cycle: { startTick: 960, endTick: 4_800 },
  cycleOn: true,
};

describe("the ruler's picture", () => {
  it("fills the whole strip, gutter included, and clips the rest to the grid beside the gutter", () => {
    const picture = rulerPicture(scene);
    expect(picture.background).toEqual({ x: 0, y: 0, width: 812, height: RULER_HEIGHT });
    expect(picture.gutter).toBe(44);
    expect(picture.gridArea).toEqual({ x: 0, y: 0, width: 768, height: RULER_HEIGHT });
  });

  it("shades the cycle the ruler's full height, with a 3 px bar in the on fill along its bottom edge", () => {
    const picture = rulerPicture(scene);
    expect(picture.cycleShade).toEqual({ colour: "cycleRegion", rect: { x: 96, y: 0, width: 384, height: 22 } });
    expect(picture.cycleBar).toEqual({ colour: "onFill", rect: { x: 96, y: 19, width: 384, height: 3 } });
  });

  it("draws the cycle's shade and bar faint, in the same place, when the cycle is off", () => {
    const picture = rulerPicture({ ...scene, cycleOn: false });
    expect(picture.cycleShade).toEqual({ colour: "cycleRegionOff", rect: { x: 96, y: 0, width: 384, height: 22 } });
    expect(picture.cycleBar).toEqual({ colour: "cycleBarOff", rect: { x: 96, y: 19, width: 384, height: 3 } });
  });

  it("keeps a cycle that starts left of the view at its true place, for the clip to cut", () => {
    const picture = rulerPicture({ ...scene, viewport: { ...twoBars, startTick: 1_900, endTick: 9_580 }, cycle: { startTick: 0, endTick: 2_880 } });
    expect(picture.cycleShade.rect).toEqual({ x: -190, y: 0, width: 288, height: 22 });
  });

  it("draws a bar as a full-height line labelled 4 px right of it and 3 px down", () => {
    const [bar] = rulerPicture(scene).lines;
    expect(bar).toEqual({ x: 0.5, top: 0, bottom: 22, colour: "textMuted", label: { text: "1", x: 4.5, y: 3 } });
  });

  it("draws a beat as an unlabelled 6 px tick up from the bottom edge", () => {
    const beat = rulerPicture(scene).lines[1];
    expect(beat).toEqual({ x: 96.5, top: 16, bottom: 22, colour: "gridBarLine", label: null });
  });

  it("puts each line on a pixel's centre so it draws one pixel wide", () => {
    const picture = rulerPicture({ ...scene, viewport: { ...twoBars, startTick: 1_904 } });
    expect(picture.lines.map((line) => line.x % 1)).toEqual(picture.lines.map(() => 0.5));
  });

  it("marks the playhead with a triangle 10 px wide and 8 px tall, its point on the bottom edge", () => {
    expect(rulerPicture(scene).playheadMarker).toEqual([
      { x: 95.5, y: 14 },
      { x: 105.5, y: 14 },
      { x: 100.5, y: 22 },
    ]);
  });
});

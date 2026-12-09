import { describe, expect, it } from "vitest";

import type { PeaksView, WaveformSource } from "../bridge";
import { waveformColumns, waveformPath, type HeardAudio } from "./waveform";

const ONE_FRAME_A_TICK: WaveformSource = { fileKey: 1, rate: 100, sourceStartFrame: 0, firstFrame: 0, endFrame: 1_000_000, framesATick: 1 };
const TEN_FRAMES_A_PEAK = 10;

function peaksRising(count: number): PeaksView {
  const levels = Array.from({ length: count }, (_, index) => index);
  return { peaksASecond: ONE_FRAME_A_TICK.rate / TEN_FRAMES_A_PEAK, lows: levels.map((level) => -level), highs: levels };
}

const clip = (startTick: number, endTick: number, waveform: Partial<WaveformSource> = {}): HeardAudio => ({
  startTick,
  endTick,
  waveform: { ...ONE_FRAME_A_TICK, ...waveform },
});

const tenTicksAPixel = { startTick: 0, endTick: 1_000, width: 100 };

describe("an audio clip's waveform columns", () => {
  it("are one a pixel across the clip, each the peak of the stretch of file under it", () => {
    const columns = waveformColumns(clip(200, 500), peaksRising(100), tenTicksAPixel);

    expect(columns.map((column) => column.x)).toEqual(Array.from({ length: 30 }, (_, index) => 20 + index));
    expect(columns[0]).toEqual({ x: 20, low: -0, high: 0 });
    expect(columns[29]).toEqual({ x: 49, low: -29, high: 29 });
  });

  it("zoomed out, take the lowest and highest of every peak a pixel covers", () => {
    const columns = waveformColumns(clip(0, 400), peaksRising(100), { startTick: 0, endTick: 1_000, width: 50 });

    expect(columns.slice(0, 3)).toEqual([
      { x: 0, low: -1, high: 1 },
      { x: 1, low: -3, high: 3 },
      { x: 2, low: -5, high: 5 },
    ]);
    expect(columns).toHaveLength(20);
  });

  it("zoomed in past a peak a pixel, read the peak each pixel lies on", () => {
    const columns = waveformColumns(clip(0, 40), peaksRising(100), { startTick: 0, endTick: 40, width: 20 });

    expect(columns.map((column) => column.high)).toEqual([0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3]);
  });

  it("start where the view starts when the clip began before it", () => {
    const columns = waveformColumns(clip(200, 500), peaksRising(100), { startTick: 300, endTick: 1_300, width: 100 });

    expect(columns[0]).toEqual({ x: 0, low: -10, high: 10 });
    expect(columns).toHaveLength(20);
  });

  it("begin as far into the file as the clip's first frame", () => {
    expect(waveformColumns(clip(200, 500, { firstFrame: 50 }), peaksRising(100), tenTicksAPixel)[0]).toEqual({ x: 20, low: -5, high: 5 });
  });

  it("follow the tempo: two frames a tick read twice as far into the file a pixel", () => {
    const columns = waveformColumns(clip(0, 100, { framesATick: 2 }), peaksRising(100), tenTicksAPixel);

    expect(columns.map((column) => column.high)).toEqual([1, 3, 5, 7, 9, 11, 13, 15, 17, 19]);
  });

  it("leave out the pixels before the file begins, as a window that begins before the file", () => {
    const columns = waveformColumns(clip(200, 500, { firstFrame: -100 }), peaksRising(100), tenTicksAPixel);

    expect(columns[0]).toEqual({ x: 30, low: -0, high: 0 });
    expect(columns).toHaveLength(20);
  });

  it("stop where the clip's part of the file ends", () => {
    expect(waveformColumns(clip(0, 500, { endFrame: 100 }), peaksRising(100), tenTicksAPixel)).toHaveLength(10);
  });

  it("stop where the peaks end", () => {
    expect(waveformColumns(clip(0, 500), peaksRising(7), tenTicksAPixel)).toHaveLength(7);
  });

  it("are none for a clip out of view", () => {
    expect(waveformColumns(clip(2_000, 3_000), peaksRising(100), tenTicksAPixel)).toEqual([]);
  });
});

describe("a waveform's path", () => {
  it("draws each column as an upright line from its high to its low, placed from the left given, levels upwards", () => {
    expect(waveformPath([{ x: 20, low: -5, high: 7 }, { x: 21, low: 2, high: 3 }], 20)).toBe("M0.5 -7V5M1.5 -3V-2");
  });

  it("is empty with no columns", () => {
    expect(waveformPath([], 0)).toBe("");
  });
});

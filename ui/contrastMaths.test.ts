import { describe, expect, it } from "vitest";

import { flattened, mostReadableOnEvery, ratio, readColour, type Rgb } from "./contrastMaths";

describe("a colour as the contrast maths reads it", () => {
  it("reads a colour written as #rrggbb or as rgb(), with or without a strength", () => {
    expect(readColour("#1e8aa3")).toEqual({ rgb: [30, 138, 163], alpha: 1 });
    expect(readColour("rgb(214 51 108 / 0.1)")).toEqual({ rgb: [214, 51, 108], alpha: 0.1 });
    expect(readColour("rgba(0, 0, 0, 50%)")).toEqual({ rgb: [0, 0, 0], alpha: 0.5 });
    expect(readColour("rgb(1 2 3)")).toEqual({ rgb: [1, 2, 3], alpha: 1 });
    expect(readColour("color-mix(in srgb, red, blue)")).toBeNull();
    expect(readColour("rgb(1.2.3 0 0)")).toBeNull();
  });
});

describe("colours laid one over another", () => {
  const WHITE = { rgb: [255, 255, 255], alpha: 1 } as const;
  const HALF_BLACK = { rgb: [0, 0, 0], alpha: 0.5 } as const;

  it("come out as the one solid colour that is seen", () => {
    expect(flattened([WHITE])).toEqual([255, 255, 255]);
    expect(flattened([WHITE, HALF_BLACK])).toEqual([127.5, 127.5, 127.5]);
    expect(flattened([WHITE, HALF_BLACK, HALF_BLACK])).toEqual([63.75, 63.75, 63.75]);
  });

  it("cannot be told with nothing solid at the bottom, or with a colour that could not be read", () => {
    expect(flattened([])).toBeNull();
    expect(flattened([HALF_BLACK, WHITE])).toBeNull();
    expect(flattened([WHITE, null])).toBeNull();
  });
});

describe("the more readable of several inks on every ground it is written over", () => {
  const BLACK: Rgb = [0, 0, 0];
  const WHITE: Rgb = [255, 255, 255];
  const grey = (level: number): Rgb => [level, level, level];

  it("is the one with the higher contrast against it, the first where they tie", () => {
    expect(mostReadableOnEvery([grey(200)], [BLACK, WHITE])).toBe(0);
    expect(mostReadableOnEvery([grey(60)], [BLACK, WHITE])).toBe(1);
    expect(mostReadableOnEvery([grey(60)], [WHITE, BLACK])).toBe(0);
    expect(mostReadableOnEvery([grey(60)], [WHITE, WHITE])).toBe(0);
  });

  it("is the one whose worst ground reads best, where the word crosses from one ground to another", () => {
    expect(mostReadableOnEvery([grey(140), grey(20)], [BLACK, WHITE])).toBe(1);
    expect(mostReadableOnEvery([grey(140), grey(230)], [BLACK, WHITE])).toBe(0);
  });

  it("is never under 4.58:1 when the inks are black and white, whatever the ground", () => {
    const worst = Math.min(...Array.from({ length: 256 }, (_, level) => ratio(grey(level), [BLACK, WHITE][mostReadableOnEvery([grey(level)], [BLACK, WHITE])])));
    expect(worst).toBeGreaterThan(4.58);
    expect(worst).toBeLessThan(4.62);
  });
});

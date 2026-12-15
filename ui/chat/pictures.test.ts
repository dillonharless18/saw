import { describe, expect, it } from "vitest";

import { howToSend, LARGEST_BYTES, refusalOf, sizeForClaude, visualTokens } from "./pictures";

const LONGEST_EDGE = 2576;
const MOST_TOKENS = 4784;

const fits = ({ width, height }: { width: number; height: number }) => Math.max(width, height) <= LONGEST_EDGE && visualTokens(width, height) <= MOST_TOKENS;

describe("which files are pictures", () => {
  it("takes PNG, JPEG, WebP and GIF", () => {
    for (const type of ["image/png", "image/jpeg", "image/webp", "image/gif"]) expect(refusalOf({ name: "shot", type })).toBeNull();
  });

  it("refuses anything else with words that name the file and what it takes", () => {
    expect(refusalOf({ name: "notes.txt", type: "text/plain" })).toBe('"notes.txt" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.');
    expect(refusalOf({ name: "drawing.svg", type: "image/svg+xml" })).toBe('"drawing.svg" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.');
  });
});

describe("the size a picture is sent at", () => {
  it("keeps a picture within the model's limits as it is", () => {
    expect(sizeForClaude(1920, 1080)).toEqual({ width: 1920, height: 1080 });
    expect(sizeForClaude(640, 480)).toEqual({ width: 640, height: 480 });
  });

  it("shrinks a picture past the longest edge to within it, keeping its shape", () => {
    const size = sizeForClaude(4000, 400);
    expect(size).toEqual({ width: LONGEST_EDGE, height: 258 });
  });

  it("shrinks a Retina screenshot to the largest size within both limits", () => {
    const size = sizeForClaude(2880, 1800);
    expect(fits(size)).toBe(true);
    expect(fits({ width: size.width + 1, height: Math.round(((size.width + 1) * 1800) / 2880) })).toBe(false);
    expect(size.width / size.height).toBeCloseTo(2880 / 1800, 2);
  });

  it("shrinks a picture past the token limit even when both sides are within the edge", () => {
    const size = sizeForClaude(2500, 2500);
    expect(fits(size)).toBe(true);
    expect(size.width).toBe(size.height);
    expect(size.width).toBeLessThan(2500);
  });
});

describe("how a picture goes to Claude", () => {
  it("goes as it is when it fits", () => {
    expect(howToSend({ width: 1200, height: 800, bytes: 400_000 })).toEqual({ redraw: null });
  });

  it("is redrawn smaller when too large", () => {
    expect(howToSend({ width: 4000, height: 400, bytes: 400_000 })).toEqual({ redraw: { width: LONGEST_EDGE, height: 258 } });
  });

  it("is redrawn at its own size when within the limits but too heavy", () => {
    expect(howToSend({ width: 1200, height: 800, bytes: LARGEST_BYTES + 1 })).toEqual({ redraw: { width: 1200, height: 800 } });
  });
});

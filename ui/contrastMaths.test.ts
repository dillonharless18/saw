import { describe, expect, it } from "vitest";

import { readColour } from "./contrastMaths";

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

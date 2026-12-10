import { describe, expect, it } from "vitest";

import { declares, rule } from "./testing/themeRules";

describe("a track's head in the track list", () => {
  it("keeps the track's name on one line, cut with an ellipsis", () => {
    expect(declares(".track-list .track", "white-space", "nowrap")).toBe(true);
    expect(declares(".track-list .track", "overflow", "hidden")).toBe(true);
    expect(declares(".track-list .track", "text-overflow", "ellipsis")).toBe(true);
    expect(rule(".track-list .track")).not.toContain("overflow-wrap");
  });

  it("lets the sound menu fill the rest of the row, and give way so the name keeps its share", () => {
    expect(declares(".track-list .track", "min-width", "40%")).toBe(true);
    expect(declares(".track-name-box", "min-width", "40%")).toBe(true);
    expect(declares(".track-sound", "flex", "1 1 auto")).toBe(true);
    expect(declares(".track-sound", "min-width", "0")).toBe(true);
  });

  it("keeps the name and the sound menu on one line, and the glide field on its own line, never wrapped", () => {
    expect(rule(".track-head")).not.toContain("flex-wrap");
    expect(declares(".track-glide", "white-space", "nowrap")).toBe(true);
  });
});

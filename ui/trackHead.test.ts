import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");

const rule = (selector: string) => {
  const at = theme.indexOf(`\n${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return theme.slice(at, theme.indexOf("}", at));
};

const declares = (selector: string, property: string, value: string) =>
  new RegExp(`\\s${property}:\\s*${value};`).test(rule(selector));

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

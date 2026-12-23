import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { themeLine } from "./colourTheme";
import { GALLERY, galleryTheme } from "./gallery";

describe("the gallery of colour themes", () => {
  it("is the sixteen of the spike's note, in its order, SAW first", () => {
    expect(GALLERY.map((each) => each.name)).toEqual(["SAW", "Graphite", "Midnight", "Synthwave", "Sunset", "Tape", "Forest", "Ocean", "Ember", "Lavender", "Mint", "Rose", "Sand", "Arctic", "Ink", "Bold"]);
  });

  it("keeps SAW as the stylesheet itself, with no numbers, and gives every other theme its seven", () => {
    expect(GALLERY.filter((each) => each.theme === null).map((each) => each.name)).toEqual(["SAW"]);
  });

  it("writes each theme as one line of the file, its numbers as a saw-theme line", () => {
    const lines = readFileSync(join(__dirname, "gallery.ts"), "utf8").split("\n");
    for (const { name, theme } of GALLERY) {
      const own = lines.filter((line) => line.includes(theme ? `fromLine("${name}"` : "theme: null"));
      expect(own, name).toHaveLength(1);
      if (theme) expect(own[0], name).toContain(`"${themeLine(theme)}"`);
    }
  });

  it("says a few words about each, and no two share a name or a set of numbers", () => {
    for (const each of GALLERY) expect(each.says, each.name).not.toBe("");
    expect(new Set(GALLERY.map((each) => each.name)).size).toBe(GALLERY.length);
    expect(new Set(GALLERY.map((each) => (each.theme ? themeLine(each.theme) : ""))).size).toBe(GALLERY.length);
  });

  it("only Bold asks for bolder contrast", () => {
    expect(GALLERY.filter((each) => each.theme?.contrast === "bolder").map((each) => each.name)).toEqual(["Bold"]);
  });

  it("finds a theme by its name, and nothing by a name it does not have", () => {
    expect(galleryTheme("Sunset")?.says).toBe("Plum dusk, orange, pink notes");
    expect(galleryTheme("sunset")).toBeNull();
  });
});

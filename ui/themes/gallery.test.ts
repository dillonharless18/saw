import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { colourThemeLine } from "./colourTheme";
import { colourThemeTitle, coloursNamed, GALLERY, galleryColourTheme, SAWS_OWN_COLOURS } from "./gallery";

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
      if (theme) expect(own[0], name).toContain(`"${colourThemeLine(theme)}"`);
    }
  });

  it("says a few words about each, and no two share a name or a set of numbers", () => {
    for (const each of GALLERY) expect(each.says, each.name).not.toBe("");
    expect(new Set(GALLERY.map((each) => each.name)).size).toBe(GALLERY.length);
    expect(new Set(GALLERY.map((each) => (each.theme ? colourThemeLine(each.theme) : ""))).size).toBe(GALLERY.length);
  });

  it("only Bold asks for bolder contrast", () => {
    expect(GALLERY.filter((each) => each.theme?.contrast === "bolder").map((each) => each.name)).toEqual(["Bold"]);
  });

  it("finds a colour theme by its name, and nothing by a name it does not have", () => {
    expect(galleryColourTheme("Sunset")?.says).toBe("Plum dusk, orange, pink notes");
    expect(galleryColourTheme("sunset")).toBeNull();
  });

  it("shows SAW's own colours for a name this SAW does not know, such as one a newer SAW kept", () => {
    expect(SAWS_OWN_COLOURS.name).toBe("SAW");
    expect(SAWS_OWN_COLOURS.theme).toBeNull();
    expect(coloursNamed("Sunset")).toBe(galleryColourTheme("Sunset"));
    expect(coloursNamed("A theme a newer SAW made")).toBe(SAWS_OWN_COLOURS);
    expect(coloursNamed("")).toBe(SAWS_OWN_COLOURS);
  });

  it("reads a kept line as a theme with no tile, named for what it is: one Claude made and nobody saved", () => {
    const kept = coloursNamed("saw-theme:1:88:55:-20:25:100:255:n");

    expect(kept.theme).toEqual({ backgroundHue: 88, backgroundColour: 55, depth: -20, accentHue: 25, accentStrength: 100, noteHue: 255, contrast: "normal" });
    expect(kept.name).toBe("saw-theme:1:88:55:-20:25:100:255:n");
    expect(colourThemeTitle(kept)).toBe("Made by Claude");
    expect(kept.says).toBe("Not saved: Save as… on its card in the chat gives it a name");
    expect(colourThemeTitle(galleryColourTheme("Sunset")!)).toBe("Sunset");
  });
});

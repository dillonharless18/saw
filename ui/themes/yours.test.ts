import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { colourThemeLine, COLOUR_THEME_NUMBERS } from "./colourTheme";
import { coloursNamed, galleryColourTheme, SAWS_OWN_COLOURS } from "./gallery";
import { deleted, freeName, LONGEST_NAME, nameProblem, renamed, savedAs, startFrom, surprise, yoursInGallery, YOURS_SAYS, type YourColourTheme } from "./yours";

const sunset = galleryColourTheme("Sunset")!.theme!;
const forest = galleryColourTheme("Forest")!.theme!;
const LATE = { name: "Late Night", line: colourThemeLine(sunset) };
const MOSS = { name: "Moss", line: colourThemeLine(forest) };
const YOURS: YourColourTheme[] = [LATE, MOSS];

describe("your colour themes in the gallery", () => {
  it("are read from their lines, after SAW's sixteen, each saying it is yours", () => {
    expect(yoursInGallery(YOURS)).toEqual([
      { name: "Late Night", says: YOURS_SAYS, theme: sunset },
      { name: "Moss", says: YOURS_SAYS, theme: forest },
    ]);
  });

  it("leave out one whose line this SAW cannot read, or that has the name of one of SAW's own, and keep the rest", () => {
    expect(yoursInGallery([{ name: "From a newer SAW", line: "saw-theme:2:1:2:3" }, { name: "sunset", line: LATE.line }, MOSS]).map((each) => each.name)).toEqual(["Moss"]);
  });

  it("are found by name among SAW's own and yours, and a name found in neither is SAW's own colours", () => {
    const among = yoursInGallery(YOURS);
    expect(coloursNamed("Moss", among).theme).toEqual(forest);
    expect(coloursNamed("Gone", among)).toBe(SAWS_OWN_COLOURS);
  });
});

describe("a colour theme's name", () => {
  it("is refused in words when empty, too long, more than one line, or already a name, SAW's or yours, whatever its case", () => {
    expect(nameProblem("  ", YOURS)).toBe("A colour theme needs a name.");
    expect(nameProblem("n".repeat(LONGEST_NAME), YOURS)).toBeNull();
    expect(nameProblem("n".repeat(LONGEST_NAME + 1), YOURS)).toBe("A colour theme's name is at most 80 characters; this one has 81.");
    expect(nameProblem("Late\nNight", YOURS)).toBe("A colour theme's name is one line of plain text; this one has a line break or another character that cannot be shown.");
    expect(nameProblem("sunset", YOURS)).toBe("Sunset is one of SAW's colour themes; pick another name.");
    expect(nameProblem(" late night ", YOURS)).toBe("You already have a colour theme called Late Night; pick another name.");
    expect(nameProblem("Dusk", YOURS)).toBeNull();
  });

  it("may stay its own when renamed, even in another case", () => {
    expect(nameProblem("LATE NIGHT", YOURS, "Late Night")).toBeNull();
  });

  it("starts as the first of My theme, My theme 2, … not yet taken", () => {
    expect(freeName([])).toBe("My theme");
    expect(freeName([{ name: "My theme", line: LATE.line }, { name: "my theme 2", line: LATE.line }])).toBe("My theme 3");
  });
});

describe("saving, renaming and deleting", () => {
  it("saving as a name adds the theme's line after yours and keeps it", () => {
    expect(savedAs(YOURS, "  Dusk ", sunset)).toEqual({ ok: true, kept: { themes: [LATE, MOSS, { name: "Dusk", line: colourThemeLine(sunset) }], colourTheme: "Dusk" } });
    expect(savedAs(YOURS, "Moss", sunset)).toEqual({ ok: false, why: "You already have a colour theme called Moss; pick another name." });
  });

  it("renaming the kept theme keeps it under its new name; renaming another leaves the kept one", () => {
    expect(renamed(YOURS, "Moss", "Lichen", "Moss")).toEqual({ ok: true, kept: { themes: [LATE, { ...MOSS, name: "Lichen" }], colourTheme: "Lichen" } });
    expect(renamed(YOURS, "Moss", "Lichen", "Sunset")).toEqual({ ok: true, kept: { themes: [LATE, { ...MOSS, name: "Lichen" }], colourTheme: "Sunset" } });
    expect(renamed(YOURS, "Moss", "Late Night", "Moss")).toEqual({ ok: false, why: "You already have a colour theme called Late Night; pick another name." });
    expect(renamed(YOURS, "Gone", "Lichen", "Moss")).toEqual({ ok: false, why: "There is no colour theme of yours called Gone." });
  });

  it("deleting the kept theme goes back to SAW's own colours; deleting another leaves the kept one", () => {
    expect(deleted(YOURS, "Moss", "Moss")).toEqual({ ok: true, kept: { themes: [LATE], colourTheme: "SAW" } });
    expect(deleted(YOURS, "Moss", "Late Night")).toEqual({ ok: true, kept: { themes: [LATE], colourTheme: "Late Night" } });
  });
});

describe("making your own", () => {
  it("starts from the kept theme's numbers, or Graphite's when SAW's own colours are kept", () => {
    expect(startFrom(galleryColourTheme("Sunset")!)).toEqual(sunset);
    expect(startFrom(SAWS_OWN_COLOURS)).toEqual(galleryColourTheme("Graphite")!.theme);
  });

  it("Surprise me picks every number afresh within its range, at full accent strength, in the contrast asked for", () => {
    const random = seededRandom(7);
    const themes = Array.from({ length: 50 }, () => surprise(random, "bolder"));
    for (const theme of themes) {
      for (const { number, from, to } of COLOUR_THEME_NUMBERS) {
        if (number === "accentStrength") continue;
        expect(theme[number]).toBeGreaterThanOrEqual(from);
        expect(theme[number]).toBeLessThanOrEqual(to);
      }
      expect(theme.accentStrength).toBe(100);
      expect(theme.contrast).toBe("bolder");
    }
    expect(new Set(themes.map(colourThemeLine)).size).toBe(50);
    expect(surprise(seededRandom(7), "normal")).toEqual(surprise(seededRandom(7), "normal"));
  });
});

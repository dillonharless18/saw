import { describe, expect, it } from "vitest";

import { coloursAsked, coloursChangedInWords, themeChecked, type ThemeChecked } from "./coloursByClaude";
import { GALLERY, type GalleryColourTheme } from "./gallery";
import { yoursInGallery } from "./yours";

const PASSES: ThemeChecked = { failed: null, turned: [] };
const passes = () => PASSES;
const every: readonly GalleryColourTheme[] = [...GALLERY, ...yoursInGallery([{ name: "Night shift", line: "saw-theme:1:240:30:-60:200:100:150:n" }])];

const refusal = (read: ReturnType<typeof coloursAsked>) => (read.ok ? null : read.why);

describe("the colours Claude asks for", () => {
  it("are one of SAW's themes by name, case ignored, kept by its own name", () => {
    expect(coloursAsked("sunset", every, passes)).toEqual({
      ok: true,
      picked: { keep: "Sunset", name: "Sunset", theme: GALLERY.find((each) => each.name === "Sunset")!.theme, made: false, turned: [] },
    });
  });

  it("are SAW's own look by its name, which has no numbers", () => {
    expect(coloursAsked(" SAW ", every, passes)).toMatchObject({ ok: true, picked: { keep: "SAW", theme: null, made: false } });
  });

  it("are one of yours by name", () => {
    expect(coloursAsked("night shift", every, passes)).toMatchObject({ ok: true, picked: { keep: "Night shift", made: false } });
  });

  it("are a theme Claude made: its line, then the name Claude gives it, kept as the line alone", () => {
    expect(coloursAsked("saw-theme:1:88:55:-20:25:100:255:n Red pen", every, passes)).toEqual({
      ok: true,
      picked: {
        keep: "saw-theme:1:88:55:-20:25:100:255:n",
        name: "Red pen",
        theme: { backgroundHue: 88, backgroundColour: 55, depth: -20, accentHue: 25, accentStrength: 100, noteHue: 255, contrast: "normal" },
        made: true,
        turned: [],
      },
    });
  });

  it("are named for Claude when it gives a line and no name", () => {
    expect(coloursAsked("saw-theme:1:88:55:-20:25:100:255:n", every, passes)).toMatchObject({ ok: true, picked: { name: "A theme Claude made" } });
  });

  it("carry what SAW turned, for Claude to tell the user", () => {
    const turned = () => ({ failed: null, turned: ["In Light, SAW turned Red pen's accent 12° round the colour wheel."] });

    expect(coloursAsked("saw-theme:1:88:55:-20:25:100:255:n Red pen", every, turned)).toMatchObject({ ok: true, picked: { turned: ["In Light, SAW turned Red pen's accent 12° round the colour wheel."] } });
  });

  it("are refused when the name is not a theme, with every name and how to write a line", () => {
    const why = refusal(coloursAsked("Sunrise", every, passes));

    expect(why).toContain('There is no colour theme called "Sunrise"');
    expect(why).toContain('"SAW", "Graphite", "Midnight"');
    expect(why).toContain('"Night shift"');
    expect(why).toContain('"saw-theme:1:"');
    expect(why).toContain("background hue (0 to 359)");
    expect(why).toContain("n for normal contrast or b for bolder");
  });

  it("are refused when the line does not read, in the line's own words and with how to write one", () => {
    const why = refusal(coloursAsked("saw-theme:1:88:55:-20:25:100:400:n Red pen", every, passes));

    expect(why).toContain("The note hue is a whole number from 0 to 359; this line has 400.");
    expect(why).toContain("background hue (0 to 359)");
  });

  it("are refused when the theme fails SAW's checks on either side, saying which and what to move", () => {
    const fails = (): ThemeChecked => ({ failed: { side: "light", what: "quiet words on panels" }, turned: [] });

    expect(refusal(coloursAsked("saw-theme:1:88:55:-20:25:100:255:n Red pen", every, fails))).toBe(
      "Red pen fails SAW's checks in Light (quiet words on panels), so the colours were not changed: move its accent or note hue, or its depth, and try again.",
    );
  });

  it("are refused when the name Claude gives is longer than a theme's name may be", () => {
    expect(refusal(coloursAsked(`saw-theme:1:88:55:-20:25:100:255:n ${"x".repeat(81)}`, every, passes))).toContain("at most 80 characters");
  });
});

describe("a theme Claude made, held to the checks every strip position is held to", () => {
  it("passes on both sides for SAW's sixteen themes", () => {
    for (const { name, theme } of GALLERY) if (theme !== null) expect(themeChecked(theme, name).failed, name).toBeNull();
  });

  it("says what SAW turned on each side, in the theme's name", () => {
    const redPen = { backgroundHue: 88, backgroundColour: 55, depth: -20, accentHue: 25, accentStrength: 100, noteHue: 255, contrast: "normal" as const };

    expect(themeChecked(redPen, "Red pen").turned.join(" ")).toMatch(/SAW turned Red pen's accent \d+°/);
  });
});

describe("what Claude is told after the colours change", () => {
  it("names the theme, what was kept before, and the card", () => {
    expect(coloursChangedInWords({ keep: "Sunset", name: "Sunset", theme: null, made: false, turned: [], before: "SAW" })).toBe(
      'The colours are Sunset now, kept for SAW as a whole and not an undo step; before, they were "SAW". A card under your answer lets the user keep them or put the old ones back',
    );
  });

  it("offers Save as for a theme Claude made, and passes on what SAW turned", () => {
    expect(coloursChangedInWords({ keep: "saw-theme:1:88:55:-20:25:100:255:n", name: "Red pen", theme: null, made: true, turned: ["In Light, SAW turned Red pen's accent 12°."], before: "Graphite" })).toBe(
      'The colours are Red pen now, kept for SAW as a whole and not an undo step; before, they were "Graphite". A card under your answer lets the user keep them, put the old ones back or save them under a name. In Light, SAW turned Red pen\'s accent 12°.',
    );
  });
});

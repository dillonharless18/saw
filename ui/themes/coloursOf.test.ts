import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { stylesheetColours } from "../testing/themeRules";
import { readColour } from "../contrastMaths";
import { CONTRAST_RULES, SEEN_RATIO, themeContrasts, WORDS_RATIO } from "../themeContrast";
import { contrastRatio, hexToOklch, hueDistance } from "./colour";
import { colourThemeLine, type ColourTheme } from "./colourTheme";
import { coloursOf } from "./coloursOf";
import { GALLERY, galleryColourTheme } from "./gallery";
import { randomColourTheme } from "../testing/randomColourThemes";
import { COLOUR_TOKENS, SAME_IN_EVERY_THEME, SEE_THROUGH_TOKENS, SIDES, SOLID_TOKENS } from "./tokens";
import { BOLDLY_READABLE, EASILY_READABLE, huesApart, KEPT_CLEAR_DEGREES } from "./yardsticks";

const LIKE_SAW: ColourTheme = { backgroundHue: 270, backgroundColour: 20, depth: 0, accentHue: 255, accentStrength: 100, noteHue: 212, contrast: "normal" };
const numbered = GALLERY.flatMap((each) => (each.theme ? [[each.name, each.theme] as const] : []));
const bothSides = numbered.flatMap(([name, theme]) => SIDES.map((side) => [name, side, theme] as const));
const lightness = (hex: string) => hexToOklch(hex).l;
const PANELS = ["--bg", "--surface", "--surface-raised"] as const;
const AS_FAR_AS_WORDS_GO = ["#ffffff", "#000000"];

describe("the colours a colour theme sets", () => {
  const inTheStylesheet = Object.keys(stylesheetColours("dark")).sort();
  const worksItselfOut = inTheStylesheet.filter((token) => stylesheetColours("dark")[token].includes("var("));

  it("are every colour token of the stylesheet, but those it works out from another token and those that suit any theme", () => {
    expect([...COLOUR_TOKENS, ...SAME_IN_EVERY_THEME, ...worksItselfOut].sort()).toEqual(inTheStylesheet);
    expect(worksItselfOut).toEqual(["--bus-fill", "--clip-edge-held", "--lit-fill", "--on-fill", "--on-text"]);
  });

  it.each(SIDES)("come out as exactly those tokens on the %s side, solid ones as six-digit colours and see-through ones with their strength", (side) => {
    const { tokens } = coloursOf(LIKE_SAW, side);
    expect(Object.keys(tokens).sort()).toEqual([...COLOUR_TOKENS].sort());
    for (const token of SOLID_TOKENS) expect(tokens[token], token).toMatch(/^#[0-9a-f]{6}$/);
    for (const token of SEE_THROUGH_TOKENS) expect(tokens[token], token).toMatch(/^rgb\(\d+ \d+ \d+ \/ 0\.\d+\)$/);
  });

  it.each(SIDES)("tint the cycle in the quiet text's grey whether it is on or off, no fainter when it is on, on the %s side (bug 553)", (side) => {
    const { tokens } = coloursOf(LIKE_SAW, side);
    const [quiet, on, off] = [tokens["--text-muted"], tokens["--cycle-region"], tokens["--cycle-region-off"]].map((value) => readColour(value));
    expect(on?.rgb).toEqual(quiet?.rgb);
    expect(off?.rgb).toEqual(quiet?.rgb);
    expect(on?.alpha).toBeGreaterThanOrEqual(off?.alpha ?? 1);
  });

  it("are the same each time for the same seven numbers", () => {
    expect(coloursOf(LIKE_SAW, "dark")).toEqual(coloursOf({ ...LIKE_SAW }, "dark"));
  });
});

describe("the seven numbers", () => {
  it.each(SIDES)("make the background deeper or softer by depth, on the %s side", (side) => {
    const at = (depth: number) => lightness(coloursOf({ ...LIKE_SAW, depth }, side).tokens["--bg"]);
    expect(at(-100)).toBeLessThan(at(0));
    expect(at(0)).toBeLessThan(at(100));
  });

  it.each(SIDES)("put more of the background hue into the panels as the amount of colour rises, on the %s side", (side) => {
    const at = (backgroundColour: number) => hexToOklch(coloursOf({ ...LIKE_SAW, backgroundHue: 150, backgroundColour }, side).tokens["--surface-raised"]);
    expect(at(0).c).toBeLessThan(0.006);
    expect(at(100).c).toBeGreaterThan(at(40).c);
    expect(hueDistance(at(100).h, 150)).toBeLessThan(8);
  });

  it.each(SIDES)("give the accent its hue when that hue is free, on the %s side", (side) => {
    const { tokens, turned } = coloursOf(LIKE_SAW, side);
    expect(turned.filter((each) => each.what === "accent")).toEqual([]);
    expect(hueDistance(hexToOklch(tokens["--accent"]).h, 255)).toBeLessThan(6);
    expect(tokens["--note-selected"]).toBe(tokens["--accent"]);
  });

  it.each(SIDES)("make the accent grey at no strength, on the %s side", (side) => {
    expect(hexToOklch(coloursOf({ ...LIKE_SAW, accentStrength: 0 }, side).tokens["--accent"]).c).toBeLessThan(0.01);
  });

  it.each(SIDES)("give notes their hue when that hue is free, on the %s side", (side) => {
    const { tokens, turned } = coloursOf({ ...LIKE_SAW, noteHue: 330 }, side);
    expect(turned).toEqual([]);
    expect(hueDistance(hexToOklch(tokens["--note"]).h, 330)).toBeLessThan(8);
  });

  it.each(SIDES)("raise words and edges past the normal lines for bolder contrast, on the %s side", (side) => {
    const normal = coloursOf(LIKE_SAW, side).tokens;
    const bolder = coloursOf({ ...LIKE_SAW, contrast: "bolder" }, side).tokens;
    for (const panel of PANELS) {
      expect(contrastRatio(bolder["--text"], bolder[panel])).toBeGreaterThanOrEqual(BOLDLY_READABLE);
      expect(contrastRatio(bolder["--text-muted"], bolder[panel])).toBeGreaterThanOrEqual(EASILY_READABLE);
      expect(contrastRatio(bolder["--border"], bolder[panel])).toBeGreaterThanOrEqual(WORDS_RATIO);
      expect(contrastRatio(normal["--border"], normal[panel])).toBeGreaterThanOrEqual(SEEN_RATIO);
      expect(contrastRatio(bolder["--border"], bolder[panel])).toBeGreaterThan(contrastRatio(normal["--border"], normal[panel]));
    }
  });

  it.each(SIDES)("go as far as white or black where a ground leaves bolder words no further to go, and never below normal, on the %s side", (side) => {
    for (const depth of [-100, 0, 100]) {
      const normal = coloursOf({ ...LIKE_SAW, depth }, side).tokens;
      const bolder = coloursOf({ ...LIKE_SAW, depth, contrast: "bolder" }, side).tokens;
      for (const panel of PANELS) {
        const got = contrastRatio(bolder["--text"], bolder[panel]);
        expect(got >= BOLDLY_READABLE || AS_FAR_AS_WORDS_GO.includes(bolder["--text"]), `${panel} at depth ${depth}: ${got}`).toBe(true);
        expect(got).toBeGreaterThanOrEqual(contrastRatio(normal["--text"], normal[panel]));
        expect(contrastRatio(bolder["--text-muted"], bolder[panel])).toBeGreaterThanOrEqual(contrastRatio(normal["--text-muted"], normal[panel]));
      }
    }
  });
});

describe("text at normal contrast", () => {
  it.each(bothSides.filter(([, , theme]) => theme.contrast === "normal"))("%s, %s: keeps a little of the background's hue, and is not driven to pure white or black by a tinted ground", (_, side, theme) => {
    expect(AS_FAR_AS_WORDS_GO).not.toContain(coloursOf(theme, side).tokens["--text"]);
  });
});

describe("a note under bolder contrast", () => {
  const BOLDER_COLOUR_THEMES = 60;
  const aNoteOnItsRows = CONTRAST_RULES.filter(({ what }) => what === "a note at velocity 127");
  const leastOnItsRows = (theme: ColourTheme, side: (typeof SIDES)[number]) => Math.min(...themeContrasts(coloursOf(theme, side).tokens, aNoteOnItsRows).map(({ ratio }) => ratio));

  it("holds the bolder line on every row and under the cycle's tints, where a shade of its own hue can: Midnight made bolder, with nothing turned", () => {
    const bolder: ColourTheme = { ...galleryColourTheme("Midnight")!.theme!, contrast: "bolder" };
    const { tokens, turned } = coloursOf(bolder, "dark");
    const chosenOnItsRows = CONTRAST_RULES.filter(({ what }) => what === "a chosen note at velocity 127");
    expect(leastOnItsRows(bolder, "dark")).toBeGreaterThanOrEqual(WORDS_RATIO);
    expect(Math.min(...themeContrasts(tokens, chosenOnItsRows).map(({ ratio }) => ratio))).toBeGreaterThanOrEqual(WORDS_RATIO);
    expect(turned).toEqual([]);
  });

  it("stands off its rows by the bolder line where a shade near its hue can, and by the normal line where none can", () => {
    const random = seededRandom(12);
    const least = Array.from({ length: BOLDER_COLOUR_THEMES }, () => ({ ...randomColourTheme(random), contrast: "bolder" as const })).flatMap((theme) => SIDES.map((side) => leastOnItsRows(theme, side)));
    expect(aNoteOnItsRows).toHaveLength(1);
    expect(Math.min(...least)).toBeGreaterThanOrEqual(SEEN_RATIO);
    expect(least.filter((ratio) => ratio >= WORDS_RATIO).length).toBeGreaterThan(0);
    expect(least.filter((ratio) => ratio < WORDS_RATIO).length).toBeGreaterThan(0);
  }, 120_000);
});

describe("the colours SAW keeps as its own", () => {
  const kept = ["--meter", "--meter-clipped", "--recording", "--note-proposed", "--playhead"] as const;
  const ROUNDING_TO_A_SCREEN_COLOUR_MOVES_THE_HUE_UNDER = 4;
  const STILL_A_COLOUR_OVER = 0.08;
  const RANDOM_COLOUR_THEMES = 100;

  function onlyTheirLightnessMoved(theme: ColourTheme) {
    for (const side of SIDES) {
      const { tokens } = coloursOf(theme, side);
      for (const token of kept) {
        const said = `${token}, ${side}, ${colourThemeLine(theme)}: ${tokens[token]}`;
        expect(huesApart(tokens[token], stylesheetColours(side)[token]), said).toBeLessThan(ROUNDING_TO_A_SCREEN_COLOUR_MOVES_THE_HUE_UNDER);
        expect(hexToOklch(tokens[token]).c, said).toBeGreaterThan(STILL_A_COLOUR_OVER);
      }
    }
  }

  it.each(numbered)("%s: the meter's green, the clipping and recording red, the proposal green and the playhead keep the stylesheet's hue and stay full colours", (_, theme) => {
    onlyTheirLightnessMoved(theme);
  });

  it(`keep them through ${RANDOM_COLOUR_THEMES} random colour themes, and at the deepest and softest backgrounds with bolder contrast, where they have furthest to move`, () => {
    const random = seededRandom(50);
    for (let count = 0; count < RANDOM_COLOUR_THEMES; count += 1) onlyTheirLightnessMoved(randomColourTheme(random));
    for (const depth of [-100, 100]) for (const backgroundColour of [0, 100]) onlyTheirLightnessMoved({ ...LIKE_SAW, depth, backgroundColour, contrast: "bolder" });
  }, 300_000);

  it.each(bothSides)("%s, %s: the track colours and taught sounds keep their order of hues", (_, side, theme) => {
    const { tokens } = coloursOf(theme, side);
    for (const token of ["--track-blue", "--track-orange", "--track-green", "--track-purple", "--track-teal", "--track-red", "--track-pink"] as const)
      expect(huesApart(tokens[token], stylesheetColours(side)[token]), token).toBeLessThan(20);
    expect(tokens["--sound-0"]).toBe(tokens["--track-blue"]);
    expect(tokens["--sound-8"]).toBe(tokens["--track-pink"]);
    for (const ofItsOwn of ["--sound-7", "--sound-9"] as const) expect(huesApart(tokens[ofItsOwn], stylesheetColours(side)[ofItsOwn]), ofItsOwn).toBeLessThan(20);
  });
});

describe("an accent asked for in a reserved colour", () => {
  const withAccent = (accentHue: number, side: "dark" | "light") => coloursOf({ ...LIKE_SAW, accentHue }, side);

  it.each(SIDES)("is turned away from the warning red and says so, on the %s side", (side) => {
    const { tokens, turned } = withAccent(25, side);
    expect(turned).toContainEqual({ what: "accent", by: expect.any(Number) });
    expect(huesApart(tokens["--accent"], tokens["--meter-clipped"])).toBeGreaterThanOrEqual(KEPT_CLEAR_DEGREES);
  });

  it.each(SIDES)("is turned away from the proposal green and says so, on the %s side", (side) => {
    const { tokens, turned } = withAccent(145, side);
    expect(turned).toContainEqual({ what: "accent", by: expect.any(Number) });
    expect(huesApart(tokens["--accent"], tokens["--note-proposed"])).toBeGreaterThanOrEqual(KEPT_CLEAR_DEGREES);
  });

  it.each(SIDES)("is turned by no more than a sixth of the wheel, on the %s side", (side) => {
    for (const hue of [25, 145]) {
      const accent = withAccent(hue, side).turned.find((each) => each.what === "accent");
      expect(accent?.by).toBeGreaterThan(0);
      expect(accent?.by).toBeLessThanOrEqual(60);
    }
  });
});

describe("an accent that would only hold by losing its colour", () => {
  const forest = galleryColourTheme("Forest")!.theme!;

  it("is turned a little instead: Forest's lime, too near the proposal's green to stay itself, turns by no more than a twelfth of the wheel and stays a full colour", () => {
    const { tokens, turned } = coloursOf(forest, "dark");
    const accent = turned.find((each) => each.what === "accent");
    expect(accent?.by).toBeGreaterThan(0);
    expect(accent?.by).toBeLessThanOrEqual(30);
    expect(hexToOklch(tokens["--accent"]).c).toBeGreaterThan(0.12);
  });

  it("says nothing was turned when nothing was", () => {
    expect(coloursOf(galleryColourTheme("Graphite")!.theme!, "dark").turned).toEqual([]);
  });
});

describe("a note colour asked for in the proposal's green", () => {
  it.each(SIDES)("is turned and says so, so your notes and Claude's stay different colours, on the %s side", (side) => {
    const { tokens, turned } = coloursOf({ ...LIKE_SAW, noteHue: 145 }, side);
    expect(turned).toContainEqual({ what: "note", by: expect.any(Number) });
    expect(huesApart(tokens["--note"], tokens["--note-proposed"])).toBeGreaterThanOrEqual(KEPT_CLEAR_DEGREES);
  });
});

describe("the gallery's colour themes", () => {
  it("come out different from each other on both sides", () => {
    for (const side of SIDES) expect(new Set(numbered.map(([, theme]) => JSON.stringify(coloursOf(theme, side).tokens))).size).toBe(numbered.length);
  });

  it("put Midnight's dark side deeper than Lavender's, and Sunset's panels in its plum", () => {
    const bg = (name: string) => coloursOf(galleryColourTheme(name)!.theme!, "dark").tokens["--bg"];
    expect(lightness(bg("Midnight"))).toBeLessThan(lightness(bg("Lavender")));
    expect(hueDistance(hexToOklch(bg("Sunset")).h, 345)).toBeLessThan(8);
  });
});

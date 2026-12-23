import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { stylesheetTokens } from "../testing/themeRules";
import { contrastRatio, hexToOklch, hueDistance } from "./colour";
import type { ColourTheme } from "./colourTheme";
import { coloursOf, galleryColours } from "./coloursOf";
import { GALLERY, galleryTheme } from "./gallery";
import { randomTheme } from "./randomThemes";
import { SAME_IN_EVERY_THEME, SEE_THROUGH_TOKENS, SIDES, SOLID_TOKENS, THEME_TOKENS } from "./tokens";
import { huesApart, KEPT_CLEAR_DEGREES } from "./yardsticks";

const LIKE_SAW: ColourTheme = { backgroundHue: 270, backgroundColour: 20, depth: 0, accentHue: 255, accentStrength: 100, noteHue: 212, contrast: "normal" };
const numbered = GALLERY.flatMap((each) => (each.theme ? [[each.name, each.theme] as const] : []));
const bothSides = numbered.flatMap(([name, theme]) => SIDES.map((side) => [name, side, theme] as const));
const lightness = (hex: string) => hexToOklch(hex).l;

describe("the colours a theme sets", () => {
  const inTheStylesheet = Object.keys(stylesheetTokens.dark).sort();
  const worksItselfOut = inTheStylesheet.filter((token) => stylesheetTokens.dark[token].includes("var("));

  it("are every colour token of the stylesheet, but those it works out from another token and those that suit any theme", () => {
    expect([...THEME_TOKENS, ...SAME_IN_EVERY_THEME, ...worksItselfOut].sort()).toEqual(inTheStylesheet);
    expect(worksItselfOut).toEqual(["--bus-fill", "--clip-edge-held", "--lit-fill"]);
  });

  it.each(SIDES)("come out as exactly those tokens on the %s side, solid ones as six-digit colours and see-through ones with their strength", (side) => {
    const { tokens } = coloursOf(LIKE_SAW, side);
    expect(Object.keys(tokens).sort()).toEqual([...THEME_TOKENS].sort());
    for (const token of SOLID_TOKENS) expect(tokens[token], token).toMatch(/^#[0-9a-f]{6}$/);
    for (const token of SEE_THROUGH_TOKENS) expect(tokens[token], token).toMatch(/^rgb\(\d+ \d+ \d+ \/ 0\.\d+\)$/);
  });

  it("are the same each time for the same seven numbers", () => {
    expect(coloursOf(LIKE_SAW, "dark")).toEqual(coloursOf({ ...LIKE_SAW }, "dark"));
  });
});

describe("the theme called SAW", () => {
  it.each(SIDES)("sets no token at all on the %s side, so the page is the stylesheet exactly", (side) => {
    expect(galleryColours(GALLERY[0], side)).toEqual({});
  });

  it("is the only gallery theme that sets none", () => {
    for (const each of GALLERY.slice(1)) expect(Object.keys(galleryColours(each, "dark")), each.name).toHaveLength(THEME_TOKENS.length);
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
    expect(turned).toEqual([]);
    expect(hueDistance(hexToOklch(tokens["--accent"]).h, 255)).toBeLessThan(6);
    expect(tokens["--note-selected"]).toBe(tokens["--accent"]);
  });

  it.each(SIDES)("make the accent grey at no strength, on the %s side", (side) => {
    expect(hexToOklch(coloursOf({ ...LIKE_SAW, accentStrength: 0 }, side).tokens["--accent"]).c).toBeLessThan(0.01);
  });

  it.each(SIDES)("give notes their hue when that hue is free, on the %s side", (side) => {
    expect(hueDistance(hexToOklch(coloursOf(LIKE_SAW, side).tokens["--note"]).h, 212)).toBeLessThan(8);
  });

  it.each(SIDES)("raise words and edges past the normal lines for bolder contrast, on the %s side", (side) => {
    const normal = coloursOf(LIKE_SAW, side).tokens;
    const bolder = coloursOf({ ...LIKE_SAW, contrast: "bolder" }, side).tokens;
    for (const panel of ["--bg", "--surface", "--surface-raised"] as const) {
      expect(contrastRatio(bolder["--text"], bolder[panel])).toBeGreaterThanOrEqual(12);
      expect(contrastRatio(bolder["--text-muted"], bolder[panel])).toBeGreaterThanOrEqual(7);
      expect(contrastRatio(bolder["--border"], bolder[panel])).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(bolder["--border"], bolder[panel])).toBeGreaterThan(contrastRatio(normal["--border"], normal[panel]));
    }
  });
});

describe("the colours SAW keeps as its own", () => {
  const kept = ["--meter", "--meter-clipped", "--recording", "--note-proposed", "--playhead"] as const;
  const A_STEP_OF_LIGHTNESS_MOVES_THE_HUE_UNDER = 12;

  it.each(bothSides)("%s, %s: the meter's green, the clipping and recording red, the proposal green and the playhead keep the stylesheet's hue", (_, side, theme) => {
    const { tokens } = coloursOf(theme, side);
    for (const token of kept) expect(huesApart(tokens[token], stylesheetTokens[side][token]), token).toBeLessThan(A_STEP_OF_LIGHTNESS_MOVES_THE_HUE_UNDER);
  });

  it("keep it through 40 random themes too, and stay colours, not greys", () => {
    const random = seededRandom(50);
    for (let count = 0; count < 40; count += 1) {
      const theme = randomTheme(random);
      for (const side of SIDES) {
        const { tokens } = coloursOf(theme, side);
        for (const token of kept) {
          expect(huesApart(tokens[token], stylesheetTokens[side][token]), token).toBeLessThan(A_STEP_OF_LIGHTNESS_MOVES_THE_HUE_UNDER);
          expect(hexToOklch(tokens[token]).c, token).toBeGreaterThan(0.08);
        }
      }
    }
  }, 60_000);

  it.each(bothSides)("%s, %s: the track colours and taught sounds keep their order of hues", (_, side, theme) => {
    const { tokens } = coloursOf(theme, side);
    for (const token of ["--track-blue", "--track-orange", "--track-green", "--track-purple", "--track-teal", "--track-red", "--track-pink"] as const)
      expect(huesApart(tokens[token], stylesheetTokens[side][token]), token).toBeLessThan(20);
    expect(tokens["--sound-0"]).toBe(tokens["--track-blue"]);
    expect(tokens["--sound-8"]).toBe(tokens["--track-pink"]);
  });
});

describe("an accent asked for in a reserved colour", () => {
  const withAccent = (accentHue: number, side: "dark" | "light") => coloursOf({ ...LIKE_SAW, accentHue }, side);

  it.each(SIDES)("is turned away from the warning red and says so, on the %s side", (side) => {
    const { tokens, turned } = withAccent(25, side);
    expect(turned).toContainEqual({ what: "accent", by: expect.any(Number), awayFrom: "the warning red" });
    expect(huesApart(tokens["--accent"], tokens["--meter-clipped"])).toBeGreaterThanOrEqual(KEPT_CLEAR_DEGREES);
  });

  it.each(SIDES)("is turned away from the proposal green and says so, on the %s side", (side) => {
    const { tokens, turned } = withAccent(145, side);
    expect(turned).toContainEqual({ what: "accent", by: expect.any(Number), awayFrom: "the proposal green" });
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

describe("a note colour asked for in the proposal's green", () => {
  it.each(SIDES)("is turned and says so, so your notes and Claude's stay different colours, on the %s side", (side) => {
    const { tokens, turned } = coloursOf({ ...LIKE_SAW, noteHue: 145 }, side);
    expect(turned).toContainEqual({ what: "note", by: expect.any(Number) });
    expect(huesApart(tokens["--note"], tokens["--note-proposed"])).toBeGreaterThanOrEqual(KEPT_CLEAR_DEGREES);
  });
});

describe("the gallery's themes", () => {
  it("come out different from each other on both sides", () => {
    for (const side of SIDES) expect(new Set(numbered.map(([, theme]) => JSON.stringify(coloursOf(theme, side).tokens))).size).toBe(numbered.length);
  });

  it("put Midnight's dark side deeper than Lavender's, and Sunset's panels in its plum", () => {
    const bg = (name: string) => coloursOf(galleryTheme(name)!.theme!, "dark").tokens["--bg"];
    expect(lightness(bg("Midnight"))).toBeLessThan(lightness(bg("Lavender")));
    expect(hueDistance(hexToOklch(bg("Sunset")).h, 345)).toBeLessThan(8);
  });
});

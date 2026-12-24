import { describe, expect, it } from "vitest";

import { contrastFailures } from "../themeContrast";
import { failing } from "./checks";
import { colourThemeLine, CONTRASTS, type ColourTheme } from "./colourTheme";
import { coloursOf } from "./coloursOf";
import { galleryColourTheme } from "./gallery";
import { heldOnStrip, STRIPS, withStripAt, type Strip } from "./strips";
import { SIDES } from "./tokens";
import { surprise } from "./yours";
import { seededRandom } from "../testing/seededRandom";

const STRIDE: Record<Strip["number"], number> = { backgroundHue: 15, accentHue: 10, backgroundColour: 10, depth: 20, noteHue: 15 };
const STARTS = ["Graphite", "Sunset", "Lavender", "Ink", "Bold"].map((name) => [name, galleryColourTheme(name)!.theme!] as const);
const LATTICE_POINTS = 120;
const SURPRISES = 40;
const LONG = 300_000;

function positionsAlong(strip: Strip): number[] {
  const steps = Math.floor((strip.to - strip.from) / STRIDE[strip.number]);
  const along = Array.from({ length: steps + 1 }, (_, at) => strip.from + at * STRIDE[strip.number]);
  return along[along.length - 1] === strip.to ? along : [...along, strip.to];
}

const PRIMES = [2, 3, 5, 7, 11];

function haltonAt(index: number, base: number): number {
  const digits = (left: number, scale: number, sum: number): number => (left === 0 ? sum : digits(Math.floor(left / base), scale / base, sum + (left % base) * (scale / base)));
  return digits(index, 1, 0);
}

const latticeTheme = (index: number): ColourTheme =>
  STRIPS.reduce(
    (theme, strip, place) => withStripAt(theme, strip, strip.from + haltonAt(index, PRIMES[place]) * (strip.to - strip.from + 1) - 0.5),
    { ...galleryColourTheme("Graphite")!.theme!, contrast: CONTRASTS[index % CONTRASTS.length] },
  );

function brokenChecks(themes: readonly ColourTheme[]): string[] {
  return themes.flatMap((theme) =>
    SIDES.flatMap((side) => {
      const { tokens } = coloursOf(theme, side);
      return [...failing(tokens).map(({ what, got }) => `${what}: ${got.toFixed(2)}`), ...contrastFailures(tokens).map((each) => JSON.stringify(each))].map((each) => `${colourThemeLine(theme)} ${side}: ${each}`);
    }),
  );
}

describe("every position of the strips gives a colour theme that passes every check, on both sides", () => {
  it("the positions swept reach both ends of every strip", () => {
    for (const strip of STRIPS) {
      const along = positionsAlong(strip);
      expect(along[0]).toBe(strip.from);
      expect(along[along.length - 1]).toBe(strip.to);
      expect(along.every((each) => heldOnStrip(strip, each) === each)).toBe(true);
    }
  });

  it.each(STRIPS.map((strip) => [strip.label, strip] as const))(
    "%s, swept end to end at a fixed stride from five gallery themes (plain, warm, soft, colourless and bolder)",
    (_, strip) => {
      const themes = STARTS.flatMap(([, start]) => positionsAlong(strip).map((at) => withStripAt(start, strip, at)));
      expect(brokenChecks(themes)).toEqual([]);
    },
    LONG,
  );

  it(
    `every strip at once, at ${LATTICE_POINTS} fixed points spread evenly over all five (a Halton sequence), both contrasts`,
    () => {
      const themes = Array.from({ length: LATTICE_POINTS }, (_, index) => latticeTheme(index + 1));
      for (const strip of STRIPS) {
        const values = themes.map((theme) => theme[strip.number]);
        expect(Math.min(...values) - strip.from).toBeLessThan((strip.to - strip.from) / 10);
        expect(strip.to - Math.max(...values)).toBeLessThan((strip.to - strip.from) / 10);
      }
      expect(brokenChecks(themes)).toEqual([]);
    },
    LONG,
  );

  it(
    `and ${SURPRISES} presses of Surprise me from one seed, in both contrasts`,
    () => {
      const random = seededRandom(52);
      const themes = Array.from({ length: SURPRISES }, (_, index) => surprise(random, CONTRASTS[index % CONTRASTS.length]));
      expect(brokenChecks(themes)).toEqual([]);
    },
    LONG,
  );
});

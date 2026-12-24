import { describe, expect, it } from "vitest";

import { accentAsPicked, backgroundAsPicked, noteAsPicked } from "./coloursOf";
import { galleryColourTheme } from "./gallery";
import { backgroundColourPlainly, backgroundHuePlainly, heldOnStrip, stopsAlong, stripColours, stripGradient, STRIPS, withStripAt } from "./strips";

const graphite = galleryColourTheme("Graphite")!.theme!;
const strip = (label: string) => STRIPS.find((each) => each.label === label)!;

describe("the strips", () => {
  it("are Background and Accent, then three more for those who want them", () => {
    expect(STRIPS.map(({ label, more }) => [label, more])).toEqual([
      ["Background", false],
      ["Accent", false],
      ["How much colour in the background", true],
      ["Deeper or softer", true],
      ["Notes", true],
    ]);
  });

  it("each run over its number's whole range, and hold a value to a whole number within it", () => {
    expect(STRIPS.map(({ from, to }) => [from, to])).toEqual([
      [0, 359],
      [0, 359],
      [0, 100],
      [-100, 100],
      [0, 359],
    ]);
    expect(heldOnStrip(strip("Deeper or softer"), -140)).toBe(-100);
    expect(heldOnStrip(strip("Accent"), 12.6)).toBe(13);
    expect(withStripAt(graphite, strip("Accent"), 400)).toEqual({ ...graphite, accentHue: 359 });
  });

  it("each show, along its length, the colour it moves: the background's hue and amount of colour plainly, its depth, the accent and the notes as picked", () => {
    const accent = strip("Accent");
    const colours = stripColours(graphite, accent, "dark");
    expect(colours).toHaveLength(stopsAlong(accent).length);
    expect(colours[0]).toBe(accentAsPicked({ ...graphite, accentHue: 0 }, "dark"));
    expect(stripColours(graphite, strip("Deeper or softer"), "light").at(-1)).toBe(backgroundAsPicked({ ...graphite, depth: 100 }, "light"));
    expect(new Set(colours).size).toBeGreaterThan(8);
    expect(stripColours(graphite, strip("Background"), "dark")[3]).toBe(backgroundHuePlainly({ ...graphite, backgroundHue: 90 }, "dark"));
    expect(stripColours(graphite, strip("How much colour in the background"), "dark")[0]).toBe(backgroundColourPlainly({ ...graphite, backgroundColour: 0 }, "dark"));
    expect(new Set(stripColours(graphite, strip("Background"), "dark")).size).toBeGreaterThan(8);
    expect(stripColours(graphite, strip("Notes"), "dark")[6]).toBe(noteAsPicked({ ...graphite, noteHue: 180 }, "dark"));
    expect(stripGradient(["#000000", "#ffffff"])).toBe("linear-gradient(to right, #000000, #ffffff)");
  });
});

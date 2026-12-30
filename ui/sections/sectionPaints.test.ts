import { describe, expect, it } from "vitest";

import { laidOver, readColour, type Rgb } from "../contrastMaths";
import { colourCss, laidAt, SECTION_COLOURS, SECTION_KINDS } from "./sectionPaints";

const NEAR_THE_ACCENT_OR_CLAUDES_GREEN = ["--accent", "--note-selected", "--note-proposed", "--track-pink", "--track-red", "--track-green", "--recording"];

const rgb = (hex: string): Rgb => readColour(hex)!.rgb;
const mixed = (top: Rgb, share: number, under: Rgb): Rgb => laidOver(under, { rgb: top, alpha: share });

describe("a section's colour", () => {
  it("is one for each kind, made from the track colours every theme already sets", () => {
    const made = SECTION_KINDS.map((kind) => colourCss(SECTION_COLOURS[kind]));
    expect(new Set(made).size).toBe(SECTION_KINDS.length);
    expect(colourCss(SECTION_COLOURS.chorus)).toBe("var(--track-orange)");
    expect(colourCss(SECTION_COLOURS.preChorus)).toBe("color-mix(in srgb, var(--track-purple) 50%, var(--track-blue))");
  });

  it("never uses the accent, the warning red or Claude's green, nor the track colours beside them", () => {
    const used = Object.values(SECTION_COLOURS).flatMap((paints) => paints.map(({ token }) => token));
    for (const token of NEAR_THE_ACCENT_OR_CLAUDES_GREEN) expect(used).not.toContain(token);
  });

  it("is laid on the ground as one colour would be, so the contrast check measures what the page mixes", () => {
    const [ground, blue, purple] = [rgb("#1e2026"), rgb("#5b9dff"), rgb("#b38cff")];
    const kindColour = mixed(purple, 0.5, blue);
    const page = mixed(kindColour, 0.26, ground);
    const [bottom, top] = laidAt(SECTION_COLOURS.preChorus, 0.26);
    const checked = laidOver(laidOver(ground, { rgb: blue, alpha: bottom.strength! }), { rgb: purple, alpha: top.strength! });
    checked.forEach((channel, place) => expect(channel).toBeCloseTo(page[place], 6));
  });
});

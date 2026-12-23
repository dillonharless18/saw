import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { contrast } from "../themeContrast";
import { contrastRatio, hexToOklch, hueDistance, laidOver, oklabDistance, oklchToHex, seenWith, VISIONS } from "./colour";

const channels = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

describe("the contrast ratio", () => {
  it("is WCAG's: 21 for black on white, and 4.48 for #777777 on white", () => {
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrastRatio("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
  });

  it("is the same whichever colour is named first", () => {
    expect(contrastRatio("#16171b", "#ff5c8a")).toBe(contrastRatio("#ff5c8a", "#16171b"));
  });

  it("is the same number the contrast check every theme is held to gives, for any two screen colours", () => {
    const random = seededRandom(7);
    const anyColour = () => `#${[0, 1, 2].map(() => Math.floor(random() * 256).toString(16).padStart(2, "0")).join("")}`;
    for (let count = 0; count < 2000; count += 1) {
      const [one, other] = [anyColour(), anyColour()];
      expect(contrastRatio(one, other), `${one} ${other}`).toBeCloseTo(contrast(one, other), 10);
    }
  });
});

describe("a colour as lightness, colourfulness and hue", () => {
  it.each([
    ["#ff0000", 0.628, 0.2577, 29.23],
    ["#00ff00", 0.8664, 0.2948, 142.5],
    ["#0000ff", 0.452, 0.3132, 264.05],
  ])("reads %s as OKLCH %f %f %f", (hex, l, c, h) => {
    const read = hexToOklch(hex);
    expect(read.l).toBeCloseTo(l, 3);
    expect(read.c).toBeCloseTo(c, 3);
    expect(read.h).toBeCloseTo(h, 1);
  });

  it("reads white as full lightness with no colour, and black as none", () => {
    expect(hexToOklch("#ffffff").l).toBeCloseTo(1, 4);
    expect(hexToOklch("#ffffff").c).toBeCloseTo(0, 4);
    expect(hexToOklch("#000000").l).toBeCloseTo(0, 4);
  });

  it.each(["#16171b", "#ff5c8a", "#4fc3d9", "#8fe388", "#ffd166", "#f5f5f7", "#1e8aa3", "#000000", "#ffffff"])("writes %s back as it was read", (hex) => {
    expect(oklchToHex(hexToOklch(hex))).toBe(hex);
  });

  it("keeps the hue and the lightness of a colour too vivid for the screen, and gives up only colourfulness", () => {
    const asked = { l: 0.7, c: 0.4, h: 150 };
    const shown = hexToOklch(oklchToHex(asked));
    expect(oklchToHex(asked)).toMatch(/^#[0-9a-f]{6}$/);
    expect(shown.c).toBeLessThan(asked.c);
    expect(shown.c).toBeGreaterThan(0.15);
    expect(Math.abs(shown.l - asked.l)).toBeLessThan(0.01);
    expect(hueDistance(shown.h, asked.h)).toBeLessThan(2);
  });

  it("takes a hue past the end of the wheel, and a lightness past white", () => {
    expect(oklchToHex({ l: 0.6, c: 0.1, h: 380 })).toBe(oklchToHex({ l: 0.6, c: 0.1, h: 20 }));
    expect(oklchToHex({ l: 1.2, c: 0, h: 0 })).toBe("#ffffff");
  });
});

describe("the distance between two hues", () => {
  it("goes the short way round the wheel", () => {
    expect(hueDistance(350, 10)).toBe(20);
    expect(hueDistance(10, 350)).toBe(20);
    expect(hueDistance(90, 270)).toBe(180);
  });
});

describe("one colour laid over another", () => {
  it("is the top colour at full strength and the one under it at none", () => {
    expect(laidOver("#ff5c8a", 1, "#16171b")).toBe("#ff5c8a");
    expect(laidOver("#ff5c8a", 0, "#16171b")).toBe("#16171b");
  });

  it("mixes the screen's own numbers, as a canvas and a stylesheet do", () => {
    expect(laidOver("#000000", 0.5, "#ffffff")).toBe("#808080");
    expect(laidOver("#ff0000", 0.25, "#0000ff")).toBe("#4000bf");
  });
});

describe("how far apart two colours look", () => {
  it("is nothing for one colour, about 1 from black to white, and the same either way round", () => {
    expect(oklabDistance("#4fc3d9", "#4fc3d9")).toBe(0);
    expect(oklabDistance("#000000", "#ffffff")).toBeCloseTo(1, 3);
    expect(oklabDistance("#ff5c8a", "#8fe388")).toBe(oklabDistance("#8fe388", "#ff5c8a"));
  });
});

describe("a colour as red-green colour-blind eyes see it", () => {
  const samples = ["#ff0000", "#00ff00", "#ff5c8a", "#8fe388", "#5fd38a", "#ff4d4d", "#2b9540", "#d92d2d"];

  it.each(VISIONS.flatMap((vision) => samples.map((hex) => [hex, vision] as const)))("leaves %s with no difference between red and green, for %s", (hex, vision) => {
    const [red, green] = channels(seenWith(hex, vision));
    expect(red).toBe(green);
  });

  it.each(VISIONS)("leaves a grey as it is, for %s", (vision) => {
    for (const grey of ["#000000", "#808080", "#e6e7eb", "#ffffff"]) expect(oklabDistance(seenWith(grey, vision), grey)).toBeLessThan(0.02);
  });

  it.each(VISIONS)("brings a red and a green of one lightness a third closer together or more, for %s", (vision) => {
    const red = oklchToHex({ l: 0.65, c: 0.18, h: 25 });
    const green = oklchToHex({ l: 0.65, c: 0.18, h: 145 });
    expect(oklabDistance(seenWith(red, vision), seenWith(green, vision))).toBeLessThan((oklabDistance(red, green) * 2) / 3);
  });
});

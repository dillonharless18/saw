import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { declares, token } from "./testing/themeRules";

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");
const lightAt = theme.indexOf("@media (prefers-color-scheme: light)");
const dark = theme.slice(0, lightAt);
const light = theme.slice(lightAt);
const themes = [
  ["dark", dark],
  ["light", light],
] as const;
const defines = (block: string, token: string) => new RegExp(`\\s${token}:\\s*[^;]+;`).test(block);

describe("the faint colours of a cycle that is off", () => {
  it.each(["--cycle-region-off", "--cycle-bar-off"])("%s is defined in the dark theme and the light theme", (token) => {
    expect(lightAt).toBeGreaterThan(-1);
    expect(defines(dark, token)).toBe(true);
    expect(defines(light, token)).toBe(true);
  });
});

const hexValue = (block: string, token: string) => {
  const found = new RegExp(`\\s${token}:\\s*(#[0-9a-f]{6});`, "i").exec(block);
  if (!found) throw new Error(`${token} is not a six-digit hex colour`);
  return found[1];
};

const channel = (hex: string, at: number) => {
  const value = parseInt(hex.slice(at, at + 2), 16) / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};

const luminance = (hex: string) => 0.2126 * channel(hex, 1) + 0.7152 * channel(hex, 3) + 0.0722 * channel(hex, 5);

const contrast = (a: string, b: string) => {
  const [lighter, darker] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (lighter + 0.05) / (darker + 0.05);
};

describe("the contrast these tests measure", () => {
  it("is the WCAG ratio", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
  });
});

describe("bar lines you can count", () => {
  it.each(themes)("--grid-bar-line is 2:1 or more against both kinds of row in the %s theme", (_, block) => {
    const barLine = hexValue(block, "--grid-bar-line");
    expect(contrast(barLine, hexValue(block, "--key-white"))).toBeGreaterThanOrEqual(2);
    expect(contrast(barLine, hexValue(block, "--key-black"))).toBeGreaterThanOrEqual(2);
  });
});

describe("the piano roll's keyboard", () => {
  it.each(themes)("tells --keyboard-black from --keyboard-white at 3:1 or more in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, "--keyboard-black"), hexValue(block, "--keyboard-white"))).toBeGreaterThanOrEqual(3);
  });

  it.each(themes)("names the row under the pointer in --text at 4.5:1 or more on both kinds of gutter row in the %s theme", (_, block) => {
    const text = hexValue(block, "--text");
    expect(contrast(text, hexValue(block, "--surface"))).toBeGreaterThanOrEqual(4.5);
    expect(contrast(text, hexValue(block, "--key-black"))).toBeGreaterThanOrEqual(4.5);
  });

  it.each(themes)("sets its white keys apart from the gutter's --surface in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, "--keyboard-white"), hexValue(block, "--surface"))).toBeGreaterThanOrEqual(1.2);
  });
});

describe("control edges you can see", () => {
  const edges = ["--border", "--switch-off-border"];
  const grounds = ["--bg", "--surface", "--surface-raised"];
  const pairs = themes.flatMap(([name, block]) =>
    edges.flatMap((edge) => grounds.map((ground) => [edge, ground, name, block] as const)),
  );

  it.each(pairs)("%s is 3:1 or more against %s in the %s theme", (edge, ground, _, block) => {
    expect(contrast(hexValue(block, edge), hexValue(block, ground))).toBeGreaterThanOrEqual(3);
  });

  it.each(themes)("quiet panel lines keep their own, fainter --divider in the %s theme", (_, block) => {
    const surface = hexValue(block, "--surface");
    const divider = contrast(hexValue(block, "--divider"), surface);
    expect(divider).toBeLessThan(3);
    expect(divider).toBeLessThan(contrast(hexValue(block, "--border"), surface));
  });
});

describe("track tools you can hit", () => {
  it("are 24 by 24 px or more", () => {
    expect(declares("button.track-tool", "min-width", "24px")).toBe(true);
    expect(declares("button.track-tool", "min-height", "24px")).toBe(true);
  });

  it.each(themes)("draw their icons at 3:1 or more against the track list's --surface in the %s theme", (_, block) => {
    const icon = hexValue(block, token("button.track-tool", "color"));
    expect(contrast(icon, hexValue(block, "--surface"))).toBeGreaterThanOrEqual(3);
  });

  it("keep Delete apart from Rename", () => {
    expect(declares("button.track-tool-apart", "margin-left", "8px")).toBe(true);
  });
});

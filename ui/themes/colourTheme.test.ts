import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { readColourThemeLine, colourThemeLine, type ColourTheme } from "./colourTheme";
import { randomColourTheme } from "../testing/randomColourThemes";

const SUNSET: ColourTheme = { backgroundHue: 345, backgroundColour: 60, depth: -20, accentHue: 55, accentStrength: 100, noteHue: 330, contrast: "normal" };

const refusal = (line: string) => {
  const read = readColourThemeLine(line);
  if (read.ok) throw new Error(`"${line}" was read`);
  return read.why;
};

describe("a colour theme as one line of text", () => {
  it("is saw-theme, a version, six numbers and a letter for the contrast", () => {
    expect(colourThemeLine(SUNSET)).toBe("saw-theme:1:345:60:-20:55:100:330:n");
    expect(colourThemeLine({ ...SUNSET, contrast: "bolder" })).toBe("saw-theme:1:345:60:-20:55:100:330:b");
  });

  it("reads back as the colour theme it was written from", () => {
    expect(readColourThemeLine("saw-theme:1:345:60:-20:55:100:330:n")).toEqual({ ok: true, theme: SUNSET });
  });

  it("comes back the same through 500 random colour themes, both ways round", () => {
    const random = seededRandom(50);
    for (let count = 0; count < 500; count += 1) {
      const theme = randomColourTheme(random);
      const line = colourThemeLine(theme);
      const read = readColourThemeLine(line);
      expect(read).toEqual({ ok: true, theme });
      if (read.ok) expect(colourThemeLine(read.theme)).toBe(line);
    }
  });

  it("reads the ends of every range", () => {
    expect(readColourThemeLine("saw-theme:1:0:0:-100:0:0:0:n").ok).toBe(true);
    expect(readColourThemeLine("saw-theme:1:359:100:100:359:100:359:b").ok).toBe(true);
  });

  it("reads a line with space or a line break around it, as a paste has", () => {
    expect(readColourThemeLine("  saw-theme:1:345:60:-20:55:100:330:n\n")).toEqual({ ok: true, theme: SUNSET });
  });
});

describe("a line that is not a colour theme is refused in words that say what is wrong", () => {
  it.each([
    ["", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["make it look like a sunset", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["saw-theme", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["saw-theme:", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["saw-theme:one:345:60:-20:55:100:330:n", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["SAW-THEME:1:345:60:-20:55:100:330:n", 'A colour theme\'s line starts with "saw-theme:1:"; this is not one.'],
    ["saw-theme:2:345:60:-20:55:100:330:n", "This colour theme's line is version 2; this SAW reads version 1. A newer SAW may have written it."],
    ["saw-theme:1:345:60:-20:55:100:n", 'A colour theme\'s line has seven parts after "saw-theme:1:", six numbers and a letter; this one has six.'],
    ["saw-theme:1:345:60:-20:55:100:330:n:9", 'A colour theme\'s line has seven parts after "saw-theme:1:", six numbers and a letter; this one has eight.'],
    ["saw-theme:1:1:2:3:4:5:6:7:8:9:10:11:12", 'A colour theme\'s line has seven parts after "saw-theme:1:", six numbers and a letter; this one has 12.'],
    ["saw-theme:1", 'A colour theme\'s line has seven parts after "saw-theme:1:", six numbers and a letter; this one has none.'],
    ["saw-theme:1:360:60:-20:55:100:330:n", "The background hue is a whole number from 0 to 359; this line has 360."],
    ["saw-theme:1:345:101:-20:55:100:330:n", "The amount of colour in the background is a whole number from 0 to 100; this line has 101."],
    ["saw-theme:1:345:60:-101:55:100:330:n", "The depth is a whole number from -100 to 100; this line has -101."],
    ["saw-theme:1:345:60:-20:-1:100:330:n", "The accent hue is a whole number from 0 to 359; this line has -1."],
    ["saw-theme:1:345:60:-20:55:12.5:330:n", 'The accent strength is a whole number from 0 to 100; this line has "12.5".'],
    ["saw-theme:1:345:60:-20:55:100:pink:n", 'The note hue is a whole number from 0 to 359; this line has "pink".'],
    ["saw-theme:1:345:60:-20:55:100::n", 'The note hue is a whole number from 0 to 359; this line has "".'],
    ["saw-theme:1:345:60:-0:55:100:330:n", 'The depth is a whole number from -100 to 100; this line has "-0".'],
    ["saw-theme:1:0345:60:-20:55:100:330:n", 'The background hue is a whole number from 0 to 359; this line has "0345".'],
    ["saw-theme:1:345:60:-20:55:100:330:h", 'A colour theme\'s line ends in n for normal contrast or b for bolder; this one ends in "h".'],
    ["saw-theme:1:345:60:-20:55:100:330:", 'A colour theme\'s line ends in n for normal contrast or b for bolder; this one ends in "".'],
  ])("%j", (line, why) => {
    expect(refusal(line)).toBe(why);
  });

  it("names the first number that is wrong", () => {
    expect(refusal("saw-theme:1:345:60:500:900:100:330:n")).toBe("The depth is a whole number from -100 to 100; this line has 500.");
  });
});

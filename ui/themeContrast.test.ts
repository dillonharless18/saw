import { describe, expect, it } from "vitest";

import { ORIGINAL_HEARD_ADDED_ALPHA, velocityAlpha } from "./pianoRoll/rollPicture";
import { declares, stylesheetColours } from "./testing/themeRules";
import {
  CONTRAST_RULES,
  GREYED_MENU_ITEM,
  LIT_FILL,
  PROPOSAL_BAND,
  ROWS,
  SEEN_RATIO,
  SILENCED_BY_SOLO_TINT,
  TOKENS_THE_CHECK_READS,
  WORDS_RATIO,
  contrast,
  contrastFailures,
  readColour,
  themeContrasts,
  type ContrastRule,
  type ThemeColours,
} from "./themeContrast";

const THEMES = ["dark", "light"] as const;
const percent = (share: number) => `${Math.round(share * 100)}%`;
const failed = (colours: ThemeColours, rules?: readonly ContrastRule[]) => contrastFailures(colours, rules).map(({ what, on, ratio }) => `${what} on ${on}: ${ratio.toFixed(2)}`);
const worst = (colours: ThemeColours, rules: readonly ContrastRule[]) => Math.min(...themeContrasts(colours, rules).map(({ ratio }) => ratio));

describe("the contrast SAW measures", () => {
  it("is the WCAG ratio of w3.org/TR/WCAG22/#dfn-contrast-ratio, on w3.org/TR/WCAG22/#dfn-relative-luminance", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
    expect(contrast("#ffffff", "#777777")).toBeCloseTo(4.48, 2);
  });

  it("reads a colour written as #rrggbb or as rgb(), with or without a strength", () => {
    expect(readColour("#1e8aa3")).toEqual({ rgb: [30, 138, 163], alpha: 1 });
    expect(readColour("rgb(214 51 108 / 0.1)")).toEqual({ rgb: [214, 51, 108], alpha: 0.1 });
    expect(readColour("rgba(0, 0, 0, 50%)")).toEqual({ rgb: [0, 0, 0], alpha: 0.5 });
    expect(readColour("rgb(1 2 3)")).toEqual({ rgb: [1, 2, 3], alpha: 1 });
    expect(readColour("color-mix(in srgb, red, blue)")).toBeNull();
    expect(readColour("rgb(1.2.3 0 0)")).toBeNull();
  });
});

describe("a theme run through the contrast check", () => {
  const PAPER = "#ffffff";
  const INK = "#000000";
  const onPaper: ThemeColours = { "--paper": PAPER, "--ink": INK, "--grey": "#777777", "--veil": "rgb(0 0 0 / 0.5)" };
  const inkOnPaper = (ink: ContrastRule["ink"], atLeast: number): ContrastRule => ({ what: "ink", ink, grounds: [[{ token: "--paper" }]], atLeast });

  it("passes a colour that reaches its rule and names one that falls short, with what it is on and its ratio", () => {
    expect(contrastFailures(onPaper, [inkOnPaper([{ token: "--ink" }], WORDS_RATIO)])).toEqual([]);
    expect(contrastFailures(onPaper, [inkOnPaper([{ token: "--grey" }], WORDS_RATIO)])).toEqual([{ what: "ink", on: "--paper", ratio: expect.closeTo(4.48, 2), atLeast: WORDS_RATIO }]);
    expect(contrastFailures(onPaper, [inkOnPaper([{ token: "--grey" }], SEEN_RATIO)])).toEqual([]);
  });

  it("measures a see-through colour as it is drawn: laid over its ground, at the strength the painter gives it", () => {
    const halfBlack = contrast("#808080", PAPER);
    expect(worst(onPaper, [inkOnPaper([{ token: "--veil" }], SEEN_RATIO)])).toBeCloseTo(halfBlack, 1);
    expect(worst(onPaper, [inkOnPaper([{ token: "--ink", strength: 0.5 }], SEEN_RATIO)])).toBeCloseTo(halfBlack, 1);
    expect(worst(onPaper, [{ what: "ink on a veiled page", ink: [{ token: "--ink" }], grounds: [[{ token: "--paper" }, { token: "--veil" }]], atLeast: SEEN_RATIO }])).toBeCloseTo(
      contrast(INK, "#808080"),
      1,
    );
  });

  it("says which colour is missing or cannot be read, rather than passing it", () => {
    expect(() => contrastFailures({ "--paper": PAPER }, [inkOnPaper([{ token: "--ink" }], SEEN_RATIO)])).toThrow("The theme has no --ink");
    expect(() => contrastFailures({ ...onPaper, "--ink": "var(--grey)" }, [inkOnPaper([{ token: "--ink" }], SEEN_RATIO)])).toThrow('--ink is "var(--grey)"');
    expect(() => contrastFailures(onPaper, [{ what: "ink", ink: [{ token: "--ink" }], grounds: [[{ token: "--veil" }]], atLeast: SEEN_RATIO }])).toThrow("nothing solid");
    expect(() => contrastFailures(onPaper, [{ what: "ink", ink: [{ token: "--ink" }], grounds: [[]], atLeast: SEEN_RATIO }])).toThrow("nothing solid");
  });

  it("fails a measure that is not a number, rather than passing it", () => {
    expect(contrastFailures(onPaper, [inkOnPaper([{ token: "--ink", strength: Number.NaN }], SEEN_RATIO)])).toHaveLength(1);
  });

  it.each(THEMES)("finds every colour it reads in the %s theme", (name) => {
    const colours = stylesheetColours(name);
    expect(TOKENS_THE_CHECK_READS.filter((token) => readColour(colours[token] ?? "") === null)).toEqual([]);
  });
});

describe("SAW's own colours", () => {
  it.each(THEMES)("hold every contrast rule in the %s theme", (name) => {
    expect(failed(stylesheetColours(name))).toEqual([]);
  });

  it.each(THEMES)("fail the check when the %s theme's playhead is as pale as the page", (name) => {
    const colours = stylesheetColours(name);
    const failures = failed({ ...colours, "--playhead": colours["--key-white"] });
    expect(failures.length).toBeGreaterThan(0);
    expect(failures.every((line) => line.startsWith("the playhead on "))).toBe(true);
  });

  it("are mixed in the stylesheet at the strengths the check measures", () => {
    expect(stylesheetColours("dark")["--lit-fill"]).toBe(`color-mix(in srgb, var(--accent) ${percent(LIT_FILL)}, transparent)`);
    expect(declares(".proposal-bar", "background", `color-mix\\(in srgb, var\\(--note-proposed\\) ${percent(PROPOSAL_BAND)}, var\\(--surface-raised\\)\\)`)).toBe(true);
    expect(declares('.track-switch.is-implied[aria-pressed="false"]', "background", `color-mix\\(in srgb, var\\(--accent\\) ${percent(SILENCED_BY_SOLO_TINT)}, transparent\\)`)).toBe(true);
    expect(declares('.clip-menu [role="menuitem"]:disabled', "color", `color-mix\\(in srgb, var\\(--text\\) ${percent(GREYED_MENU_ITEM)}, transparent\\)`)).toBe(true);
  });

  it("checks a note at the two ends of the loudness the rule holds, and each kind of row bare, tinted by the cycle and greyed by a cycle that is off", () => {
    const aNote = CONTRAST_RULES.filter(({ what }) => what.startsWith("a note at velocity"));
    expect(aNote.map(({ what }) => what)).toEqual(["a note at velocity 80", "a note at velocity 127"]);
    expect(themeContrasts(stylesheetColours("light"), aNote.slice(0, 1)).map(({ on }) => on)).toEqual([
      "--key-white",
      "--key-white under --cycle-region",
      "--key-white under --cycle-region-off",
      "--key-black",
      "--key-black under --cycle-region",
      "--key-black under --cycle-region-off",
    ]);
  });

  it("checks the playhead over a gap between clips with the cycle's tint laid over the gap, the order the painter fills them", () => {
    const thePlayhead = CONTRAST_RULES.filter(({ what }) => what === "the playhead");
    const grounds = themeContrasts(stylesheetColours("light"), thePlayhead).map(({ on }) => on);
    expect(grounds).toContain("--key-black under --clip-gap under --cycle-region");
    expect(grounds).not.toContain("--key-black under --cycle-region under --clip-gap");
  });
});

describe("what the check does not hold yet", () => {
  const QUIETEST_VELOCITY = 1;
  const onTheQuietestNote: ContrastRule = {
    what: "a lyric on the quietest note",
    ink: [{ token: "--note-lyric" }],
    grounds: ["--key-white", "--key-black"].map((row) => [{ token: row }, { token: "--note", strength: velocityAlpha(QUIETEST_VELOCITY) }]),
    atLeast: WORDS_RATIO,
  };
  const inTheProposalsGreen: ContrastRule = {
    what: "a proposed note's lyric while the original is heard",
    ink: [{ token: "--note-proposed" }],
    grounds: ["--key-white", "--key-black"].map((row) => [{ token: row }]),
    atLeast: WORDS_RATIO,
  };

  it.each(THEMES)("known bug 438: a lyric on the quietest note is under 4.5:1 in the %s theme", (name) => {
    expect(worst(stylesheetColours(name), [onTheQuietestNote])).toBeLessThan(WORDS_RATIO);
  });

  const aFaintEdge: ContrastRule = {
    what: "a proposed note's edge while the original is heard",
    ink: [{ token: "--note-proposed", strength: ORIGINAL_HEARD_ADDED_ALPHA }],
    grounds: ROWS,
    atLeast: SEEN_RATIO,
  };

  it("known bug 439: in light, a proposed note's edge is under 3:1 on every row but a bare white-key row while the original is heard", () => {
    expect(failed(stylesheetColours("light"), [aFaintEdge])).toHaveLength(ROWS.length - 1);
    expect(themeContrasts(stylesheetColours("light"), [aFaintEdge])[0]).toMatchObject({ on: "--key-white", ratio: expect.closeTo(3.12, 1) });
    expect(failed(stylesheetColours("dark"), [aFaintEdge])).toEqual([]);
  });

  it("known bug 439: in light, a proposed note's lyric is under 4.5:1 on a black-key row while the original is heard", () => {
    expect(failed(stylesheetColours("light"), [inTheProposalsGreen]).map((line) => line.split(":")[0])).toEqual(["a proposed note's lyric while the original is heard on --key-black"]);
    expect(failed(stylesheetColours("dark"), [inTheProposalsGreen])).toEqual([]);
  });
});

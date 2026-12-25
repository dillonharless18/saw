import { describe, expect, it } from "vitest";

import { readColour } from "./contrastMaths";
import { MAX_VELOCITY, MIN_VELOCITY } from "./pianoRoll/editing";
import { proposedVelocityAlpha, velocityAlpha } from "./pianoRoll/rollPicture";
import { declares, stylesheetColours } from "./testing/themeRules";
import {
  CONTRAST_RULES,
  GAPS_BETWEEN_CLIPS,
  GREYED_MENU_ITEM,
  LYRIC_INKS_APART,
  LIT_FILL,
  ON_BUT_OVERRULED_TINT,
  ON_FILL,
  ON_TEXT,
  PROPOSAL_BAND,
  QUIETEST_NOTE_CHECKED,
  ROWS,
  SEEN_RATIO,
  SILENCED_BY_SOLO_TINT,
  TOKENS_THE_CHECK_READS,
  WORDS_RATIO,
  contrast,
  contrastFailures,
  themeContrasts,
  type ContrastRule,
  type ThemeColours,
} from "./themeContrast";

const THEMES = ["dark", "light"] as const;
const ROWS_AND_GAPS = [...ROWS, ...GAPS_BETWEEN_CLIPS];
const percent = (share: number) => `${Math.round(share * 100)}%`;
const failed = (colours: ThemeColours, rules?: readonly ContrastRule[]) => contrastFailures(colours, rules).map(({ what, on, ratio }) => `${what} on ${on}: ${ratio.toFixed(2)}`);
const worst = (colours: ThemeColours, rules: readonly ContrastRule[]) => Math.min(...themeContrasts(colours, rules).map(({ ratio }) => ratio));

describe("the contrast SAW measures", () => {
  it("is the WCAG ratio of w3.org/TR/WCAG22/#dfn-contrast-ratio, on w3.org/TR/WCAG22/#dfn-relative-luminance", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
    expect(contrast("#ffffff", "#777777")).toBeCloseTo(4.48, 2);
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
    expect(declares('.track-switch.is-implied[aria-pressed="false"]', "background", `color-mix\\(in srgb, var\\(--on-fill\\) ${percent(SILENCED_BY_SOLO_TINT)}, transparent\\)`)).toBe(true);
    expect(declares('.track-switch.is-overruled[aria-pressed="true"]', "background", `color-mix\\(in srgb, var\\(--on-fill\\) ${percent(ON_BUT_OVERRULED_TINT)}, transparent\\)`)).toBe(true);
    expect([stylesheetColours("dark")["--on-fill"], stylesheetColours("dark")["--on-text"]]).toEqual([`var(${ON_FILL})`, `var(${ON_TEXT})`]);
    expect(declares('.clip-menu [role="menuitem"]:disabled', "color", `color-mix\\(in srgb, var\\(--text\\) ${percent(GREYED_MENU_ITEM)}, transparent\\)`)).toBe(true);
  });

  it("draws a stress mark made at one place, and its frame, in the text's ink, which the text's rule holds on every row", () => {
    expect(declares(".stress-mark.is-here", "color", "var\\(--text\\)")).toBe(true);
    expect(declares(".stress-mark.is-here", "border", "1px solid currentColor")).toBe(true);
    expect(CONTRAST_RULES.find(({ what }) => what === "text")?.grounds).toEqual(expect.arrayContaining([...ROWS]));
  });

  it("checks a stress mark you made, in the accent, at 3:1 on every row, so bug 511 cannot come back in any theme", () => {
    expect(declares(".stress-mark.is-yours", "color", "var\\(--accent\\)")).toBe(true);
    const yourMark = CONTRAST_RULES.filter(({ what }) => what === "a stress mark you made");
    expect(yourMark).toEqual([{ what: "a stress mark you made", ink: [{ token: "--accent" }], grounds: ROWS, atLeast: SEEN_RATIO }]);
    for (const name of THEMES) expect(failed(stylesheetColours(name), yourMark)).toEqual([]);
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

  it("checks a lyric on a note at the quietest, the loudness the notes are held to and the loudest, in whichever of its two inks reads better", () => {
    const aLyric = CONTRAST_RULES.filter(({ what }) => what.startsWith("a lyric on a note"));
    expect(aLyric).toHaveLength(1);
    expect(aLyric[0]).toMatchObject({ ink: [{ token: "--lyric-dark" }], otherInk: [{ token: "--lyric-light" }] });
    expect(aLyric[0].grounds.map((ground) => ground.at(-1))).toEqual(
      [MIN_VELOCITY, QUIETEST_NOTE_CHECKED, MAX_VELOCITY].flatMap((velocity) => ROWS.map(() => ({ token: "--note", strength: velocityAlpha(velocity) }))),
    );
  });

  it.each(THEMES)("hold a lyric on the quietest note to 4.5:1 in the %s theme, as bug 438 asked", (name) => {
    const onTheQuietest = themeContrasts(stylesheetColours(name)).filter(({ what, on }) => what.startsWith("a lyric on") && on.includes(`at ${Math.round(velocityAlpha(MIN_VELOCITY) * 100)}%`));
    expect(onTheQuietest.length).toBe(2 * ROWS.length);
    expect(Math.min(...onTheQuietest.map(({ ratio }) => ratio))).toBeGreaterThanOrEqual(WORDS_RATIO);
  });

  it("keeps a lyric's two inks far enough apart that one of them reads on any ground: at least 4.5:1 times 4.5:1", () => {
    expect(LYRIC_INKS_APART).toBeCloseTo(20.25);
    for (const name of THEMES) expect(failed(stylesheetColours(name), CONTRAST_RULES.filter(({ what }) => what.includes("dark ink against")))).toEqual([]);
    const grey = { "--key-white": "#6b6b6b", "--dark": "#000000", "--light": "#ffffff", "--near-light": "#c0c0c0" };
    const onGrey = (otherInk: string): ContrastRule => ({ what: "a word", ink: [{ token: "--dark" }], otherInk: [{ token: otherInk }], grounds: [[{ token: "--key-white" }]], atLeast: WORDS_RATIO });
    expect(failed(grey, [onGrey("--light")])).toEqual([]);
    expect(failed(grey, [onGrey("--near-light")])).toHaveLength(1);
  });

  it("checks a lyric on a proposed note in whichever of its two inks reads better, on its fill at every loudness while the proposal is heard and on the bare rows while the original is, as bug 439 asked", () => {
    const aProposedLyric = CONTRAST_RULES.filter(({ what }) => what.startsWith("a lyric on a proposed note"));
    expect(aProposedLyric).toHaveLength(2);
    for (const rule of aProposedLyric) expect(rule).toMatchObject({ ink: [{ token: "--lyric-dark" }], otherInk: [{ token: "--lyric-light" }], atLeast: WORDS_RATIO });
    expect(aProposedLyric[0].grounds.map((ground) => ground.at(-1))).toEqual(
      [MIN_VELOCITY, QUIETEST_NOTE_CHECKED, MAX_VELOCITY].flatMap((velocity) => ROWS.map(() => ({ token: "--note-proposed", strength: proposedVelocityAlpha(velocity) }))),
    );
    expect(aProposedLyric[1].grounds).toEqual(ROWS);
    for (const name of THEMES) expect(failed(stylesheetColours(name), aProposedLyric)).toEqual([]);
  });

  it("checks a proposed note's edge at full strength on every row and over every gap between clips, as it is drawn whether the proposal or the original is heard, as bugs 439 and 505 asked", () => {
    const anEdge = CONTRAST_RULES.filter(({ what }) => what === "a proposed note's edge");
    expect(anEdge).toEqual([{ what: "a proposed note's edge", ink: [{ token: "--note-proposed" }], grounds: ROWS_AND_GAPS, atLeast: SEEN_RATIO }]);
    for (const name of THEMES) expect(failed(stylesheetColours(name), anEdge)).toEqual([]);
  });

  it("checks the ring on a note a proposal removes on every row it is drawn on, around the note, and over a gap between clips, since on the note it was under 3:1, as bugs 442 and 505 asked", () => {
    const theRing = CONTRAST_RULES.filter(({ what }) => what.startsWith("the ring on a note a proposal removes"));
    expect(theRing).toEqual([{ what: "the ring on a note a proposal removes, on the row around the note", ink: [{ token: "--note-proposed" }], grounds: ROWS_AND_GAPS, atLeast: SEEN_RATIO }]);
    for (const name of THEMES) expect(failed(stylesheetColours(name), theRing)).toEqual([]);
  });

  it.each(THEMES)("would lose the ring on the note itself in the %s theme, under 2:1, which is why bug 442 drew it on the row", (name) => {
    const onTheNote: ContrastRule = {
      what: "the ring on the note",
      ink: [{ token: "--note-proposed" }],
      grounds: [QUIETEST_NOTE_CHECKED, MAX_VELOCITY].flatMap((velocity) => ROWS.map((row) => [...row, { token: "--note", strength: velocityAlpha(velocity) }])),
      atLeast: SEEN_RATIO,
    };
    expect(worst(stylesheetColours(name), [onTheNote])).toBeLessThan(2);
  });

  it("holds the proposal's green 3:1 over a gap between clips on every row in both themes, where a black key's row under the cycle was 2.74 in the light theme (bug 505)", () => {
    const overAGap: ContrastRule = { what: "the green over a gap", ink: [{ token: "--note-proposed" }], grounds: GAPS_BETWEEN_CLIPS, atLeast: SEEN_RATIO };
    for (const name of THEMES) expect(failed(stylesheetColours(name), [overAGap])).toEqual([]);
  });

  it("checks a bar line, and a bar line beside a beat line, on every row and over every gap between clips, as bug 445 asked", () => {
    const barLines = CONTRAST_RULES.filter(({ what }) => what.startsWith("a bar line"));
    expect(barLines.map(({ what }) => what)).toEqual(["a bar line", "a bar line beside a beat line"]);
    expect(barLines[0].grounds).toEqual(ROWS_AND_GAPS);
    expect(barLines[1].grounds.map((ground) => ground.slice(0, -1))).toEqual(ROWS_AND_GAPS);
    for (const name of THEMES) expect(failed(stylesheetColours(name), barLines)).toEqual([]);
  });

  it("checks the playhead over a gap between clips with the cycle's tint laid over the gap, the order the painter fills them", () => {
    const thePlayhead = CONTRAST_RULES.filter(({ what }) => what === "the playhead");
    const grounds = themeContrasts(stylesheetColours("light"), thePlayhead).map(({ on }) => on);
    expect(grounds).toContain("--key-black under --clip-gap under --cycle-region");
    expect(grounds).not.toContain("--key-black under --cycle-region under --clip-gap");
  });
});

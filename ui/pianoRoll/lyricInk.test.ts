import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import { ratio, readColour } from "../contrastMaths";
import { stylesheetColours } from "../testing/themeRules";
import { WORDS_RATIO } from "../themeContrast";
import { coloursOf } from "../themes/coloursOf";
import { GALLERY } from "../themes/gallery";
import { SIDES } from "../themes/tokens";
import { MAX_VELOCITY, MIN_VELOCITY } from "./editing";
import { padRows, semitoneRows, type Viewport } from "./geometry";
import { groundAsDrawn, readableInk, writtenIn } from "./lyricInk";
import { ROLL_COLOUR_TOKENS } from "./paintRoll";
import { addedPaint, notePaint, type Colours, type Layer, type LyricPaint, type NoteState, type Veil } from "./rollPicture";

const rollColoursOf = (tokens: Readonly<Record<string, string>>): Colours =>
  Object.fromEntries(Object.entries(ROLL_COLOUR_TOKENS).map(([colour, token]) => [colour, tokens[token] ?? ""])) as Colours;

const EVERY_THEME = [
  ...SIDES.map((side) => [`SAW ${side}`, rollColoursOf(stylesheetColours(side))] as const),
  ...GALLERY.flatMap(({ name, theme }) => (theme ? SIDES.map((side) => [`${name} ${side}`, rollColoursOf(coloursOf(theme, side).tokens)] as const) : [])),
];

describe("the ink a lyric on a note is written in", () => {
  const colours = EVERY_THEME[0][1];
  const on = (colour: "keyWhite" | "keyBlack", alpha: number): Layer[] => [{ colour, alpha: 1 }, { colour: "note", alpha }];
  const lyric = (readableOver: LyricPaint["readableOver"]): LyricPaint => ({ text: "la", font: "12px system-ui", readableOver, x: 13, y: 30, within: { x: 10, y: 20, width: 60, height: 18 } });

  it("is the dark one or the light one, whichever stands further from the note as drawn on its row", () => {
    const pale: Colours = { ...colours, keyWhite: "#ffffff", note: "#bbbbbb" };
    const deep: Colours = { ...colours, keyWhite: "#ffffff", note: "#222222" };
    expect(readableInk(pale, on("keyWhite", 1))).toBe("lyricDark");
    expect(readableInk(deep, on("keyWhite", 1))).toBe("lyricLight");
    expect(readableInk(deep, on("keyWhite", 0.05))).toBe("lyricDark");
  });

  it("is chosen stretch by stretch where the note crosses from one ground to another, each in the ink that reads on its own", () => {
    const greys: Colours = { ...colours, keyWhite: "#e0e0e0", keyBlack: "#141414", note: "#000000" };
    expect(writtenIn(greys, lyric([{ from: 10, to: 40, over: on("keyWhite", 0) }, { from: 40, to: 70, over: on("keyBlack", 0) }]))).toEqual([
      { colour: "lyricDark", x: 10, width: 30 },
      { colour: "lyricLight", x: 40, width: 30 },
    ]);
  });

  it("is the dark one where a colour cannot be read, such as on a page with no stylesheet", () => {
    expect(readableInk({ ...colours, note: "" }, on("keyWhite", 1))).toBe("lyricDark");
    expect(readableInk({ ...colours, lyricLight: "" }, on("keyWhite", 1))).toBe("lyricDark");
  });
});

const leastContrastOf = (colours: Colours, painted: LyricPaint) => {
  const written = writtenIn(colours, painted).map(({ colour }) => readColour(colours[colour])!.rgb);
  return Math.min(...painted.readableOver.map(({ over }, place) => ratio(written[place], groundAsDrawn(colours, over)!)));
};

describe("a lyric on a note, in SAW's own colours and every colour theme of the gallery, dark and light", () => {
  const BAR = 3_840;
  const keys: Viewport = { startTick: 0, endTick: 4 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const pads: Viewport = { startTick: 0, endTick: 4 * BAR, rows: padRows([{ pitch: 36 }, { pitch: 38 }]), width: 768, height: 120 };
  const none = new Set<string>();
  const overTheSecondBar = { startTick: BAR, endTick: 2 * BAR };
  const veils: (Veil | null)[] = [null, { colour: "cycleRegion", over: overTheSecondBar }, { colour: "cycleRegionOff", over: overTheSecondBar }];
  const gapsOf: (readonly { startTick: number; endTick: number }[])[] = [[], [{ startTick: 0, endTick: BAR }]];
  const ON_A_WHITE_KEY = 60;
  const ON_A_BLACK_KEY = 61;
  const A_PAD = 38;
  const STARTS = [BAR / 2, BAR - 240];
  const velocities = Array.from({ length: MAX_VELOCITY - MIN_VELOCITY + 1 }, (_, place) => MIN_VELOCITY + place);
  const places = [
    { vp: keys, pitches: [ON_A_WHITE_KEY, ON_A_BLACK_KEY], cells: null },
    { vp: pads, pitches: [A_PAD], cells: { grid: 240, ticksPerBeat: 960 } },
  ];

  it("reads at 4.5:1 or better on every ground under it, at every velocity, chosen or not, on every kind of row, in or out of the cycle, across its edge, between clips and on the pad view's cells", () => {
    expect(EVERY_THEME).toHaveLength(32);
    const short: string[] = [];
    for (const [theme, colours] of EVERY_THEME) {
      for (const { vp, pitches, cells } of places) {
        for (const veil of veils) {
          for (const gaps of gapsOf) {
            for (const selected of [none, new Set(["1:1"])]) {
              const state: NoteState = { selected, removed: none, dragged: none, hearingProposal: false, preview: {}, veil, cells, gaps };
              for (const pitch of pitches) {
                for (const startTick of STARTS) {
                  for (const velocity of velocities) {
                    const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
                    const got = leastContrastOf(colours, notePaint(sung, state, vp).lyric!);
                    if (!(got >= WORDS_RATIO)) short.push(`${theme}, pitch ${pitch} at ${startTick}, velocity ${velocity}, ${selected.size ? "chosen" : "not chosen"}, ${veil?.colour ?? "no cycle"}, ${gaps.length} gaps: ${got.toFixed(2)}`);
                  }
                }
              }
            }
          }
        }
      }
    }
    expect(short).toEqual([]);
  }, 120_000);

  it("reads at 4.5:1 or better on a note a proposal would add, the proposal heard or the original, at every velocity, on every kind of row, in or out of the cycle, across its edge, between clips and on the pad view's cells", () => {
    const short: string[] = [];
    for (const [theme, colours] of EVERY_THEME) {
      for (const { vp, pitches, cells } of places) {
        for (const veil of veils) {
          for (const gaps of gapsOf) {
            for (const hearingProposal of [true, false]) {
              for (const pitch of pitches) {
                for (const startTick of STARTS) {
                  for (const velocity of velocities) {
                    const proposed = { pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
                    const got = leastContrastOf(colours, addedPaint(proposed, { hearingProposal, veil, cells, gaps }, vp).lyric!);
                    if (!(got >= WORDS_RATIO)) short.push(`${theme}, pitch ${pitch} at ${startTick}, velocity ${velocity}, ${hearingProposal ? "proposal" : "original"} heard, ${veil?.colour ?? "no cycle"}, ${gaps.length} gaps: ${got.toFixed(2)}`);
                  }
                }
              }
            }
          }
        }
      }
    }
    expect(short).toEqual([]);
  }, 120_000);
});

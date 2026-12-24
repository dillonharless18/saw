import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import { flattened, ratio, readColour } from "../contrastMaths";
import { stylesheetColours } from "../testing/themeRules";
import { WORDS_RATIO } from "../themeContrast";
import { coloursOf } from "../themes/coloursOf";
import { GALLERY } from "../themes/gallery";
import { SIDES } from "../themes/tokens";
import { MAX_VELOCITY, MIN_VELOCITY } from "./editing";
import { semitoneRows, type Viewport } from "./geometry";
import { lyricColour, readableInk } from "./lyricInk";
import { ROLL_COLOUR_TOKENS } from "./paintRoll";
import { notePaint, type Colours, type Layer, type NoteState, type Veil } from "./rollPicture";

const rollColoursOf = (tokens: Readonly<Record<string, string>>): Colours =>
  Object.fromEntries(Object.entries(ROLL_COLOUR_TOKENS).map(([colour, token]) => [colour, tokens[token] ?? ""])) as Colours;

const EVERY_THEME = [
  ...SIDES.map((side) => [`SAW ${side}`, rollColoursOf(stylesheetColours(side))] as const),
  ...GALLERY.flatMap(({ name, theme }) => (theme ? SIDES.map((side) => [`${name} ${side}`, rollColoursOf(coloursOf(theme, side).tokens)] as const) : [])),
];

const asDrawn = (colours: Colours, layers: readonly Layer[]) =>
  flattened(layers.map(({ colour, alpha }) => {
    const read = readColour(colours[colour]);
    return read && { rgb: read.rgb, alpha: read.alpha * alpha };
  }));

describe("the ink a lyric on a note is written in", () => {
  const colours = EVERY_THEME[0][1];
  const on = (colour: "keyWhite" | "keyBlack", alpha: number): Layer[] => [{ colour, alpha: 1 }, { colour: "note", alpha }];

  it("is the dark one or the light one, whichever stands further from the note as drawn on its row", () => {
    const pale: Colours = { ...colours, keyWhite: "#ffffff", note: "#bbbbbb" };
    const deep: Colours = { ...colours, keyWhite: "#ffffff", note: "#222222" };
    expect(readableInk(pale, on("keyWhite", 1))).toBe("lyricDark");
    expect(readableInk(deep, on("keyWhite", 1))).toBe("lyricLight");
    expect(readableInk(deep, on("keyWhite", 0.05))).toBe("lyricDark");
  });

  it("is the dark one where a colour cannot be read, such as on a page with no stylesheet", () => {
    expect(readableInk({ ...colours, note: "" }, on("keyWhite", 1))).toBe("lyricDark");
    expect(readableInk({ ...colours, lyricLight: "" }, on("keyWhite", 1))).toBe("lyricDark");
  });

  it("is the fixed colour a lyric names, as a proposed note's does", () => {
    expect(lyricColour(colours, { colour: "noteProposedLyric" })).toBe("noteProposedLyric");
  });
});

describe("a lyric on a note, in SAW's own colours and every colour theme of the gallery, dark and light", () => {
  const vp: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const none = new Set<string>();
  const veils: (Veil | null)[] = [null, { colour: "cycleRegion", over: { startTick: 0, endTick: 7_680 } }, { colour: "cycleRegionOff", over: { startTick: 0, endTick: 7_680 } }];
  const ON_A_WHITE_KEY = 60;
  const ON_A_BLACK_KEY = 61;
  const velocities = Array.from({ length: MAX_VELOCITY - MIN_VELOCITY + 1 }, (_, place) => MIN_VELOCITY + place);

  it("reads at 4.5:1 or better at every velocity, chosen or not, on every kind of row, bare or under the cycle on or off", () => {
    expect(EVERY_THEME).toHaveLength(32);
    const short: string[] = [];
    for (const [theme, colours] of EVERY_THEME) {
      for (const veil of veils) {
        for (const selected of [none, new Set(["1:1"])]) {
          const state: NoteState = { selected, removed: none, dragged: none, hearingProposal: false, preview: {}, veil: veil ?? { colour: "cycleRegion", over: { startTick: 0, endTick: 0 } }, cells: null };
          for (const pitch of [ON_A_WHITE_KEY, ON_A_BLACK_KEY]) {
            for (const velocity of velocities) {
              const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch, startTick: 960, durationTicks: 480, velocity, lyric: "la" };
              const ink = notePaint(sung, state, vp).lyric!.ink;
              if (!("readableOver" in ink)) throw new Error("a note's lyric should be told what it is written over");
              const ground = asDrawn(colours, ink.readableOver)!;
              const written = readColour(colours[lyricColour(colours, ink)])!.rgb;
              const got = ratio(written, ground);
              if (!(got >= WORDS_RATIO)) short.push(`${theme}, velocity ${velocity}, pitch ${pitch}, ${selected.size ? "chosen" : "not chosen"}, ${veil?.colour ?? "no veil"}: ${got.toFixed(2)}`);
            }
          }
        }
      }
    }
    expect(short).toEqual([]);
  });
});

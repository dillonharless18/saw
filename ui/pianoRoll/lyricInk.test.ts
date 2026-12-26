import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import { ratio, readColour } from "../contrastMaths";
import { stylesheetColours } from "../testing/themeRules";
import { WORDS_RATIO } from "../themeContrast";
import { coloursOf } from "../themes/coloursOf";
import { GALLERY } from "../themes/gallery";
import { SIDES } from "../themes/tokens";
import { MAX_VELOCITY, MIN_VELOCITY } from "./editing";
import { padRows, semitoneRows, tickToX, type Viewport } from "./geometry";
import { groundAsDrawn, readableInk, writtenIn } from "./lyricInk";
import { ROLL_COLOUR_TOKENS } from "./paintRoll";
import { addedPaint, livePatch, notePaint, notesPaint, repeatPatch, velocityAlpha, wordsOverLive, type Colours, type Layer, type LyricPaint, type NoteState, type RollGround, type Veil } from "./rollPicture";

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

  interface Placed {
    vp: Viewport;
    ground: RollGround;
    pitch: number;
    startTick: number;
    velocity: number;
  }

  const wordsUnderTheRule = (kinds: readonly string[], contrastOf: (colours: Colours, placed: Placed, kind: string) => number) => {
    const short: string[] = [];
    for (const [theme, colours] of EVERY_THEME) {
      for (const { vp, pitches, cells } of places) {
        for (const veil of veils) {
          for (const gaps of gapsOf) {
            for (const kind of kinds) {
              for (const pitch of pitches) {
                for (const startTick of STARTS) {
                  for (const velocity of velocities) {
                    const told = `${theme}, pitch ${pitch} at ${startTick}, velocity ${velocity}, ${kind}, ${veil?.colour ?? "no cycle"}, ${gaps.length} gaps`;
                    const got = contrastOf(colours, { vp, ground: { veil, cells, gaps }, pitch, startTick, velocity }, kind);
                    if (!(got >= WORDS_RATIO)) short.push(`${told}: ${got.toFixed(2)}`);
                  }
                }
              }
            }
          }
        }
      }
    }
    return short;
  };

  interface Lying {
    over: { startTick: number; endTick: number };
    layer: Layer;
  }

  const stretchAt = <T extends { from: number; to: number }>(stretches: readonly T[], x: number) => stretches.find(({ from, to }) => x >= from && x < to)!;

  const leastContrastWithSomethingUnder = (colours: Colours, painted: LyricPaint, alone: LyricPaint, lying: Lying, layersOnTop: number, vp: Viewport) => {
    const written = writtenIn(colours, painted).map(({ colour, x, width }) => ({ colour, from: x, to: x + width }));
    const lyingFrom = tickToX(lying.over.startTick, vp);
    const lyingTo = tickToX(lying.over.endTick, vp);
    const edges = [...new Set([...written.flatMap(({ from, to }) => [from, to]), ...alone.readableOver.flatMap(({ from, to }) => [from, to]), lyingFrom, lyingTo])]
      .filter((x) => x >= written[0].from && x <= written.at(-1)!.to)
      .sort((a, b) => a - b);
    const samples = edges.slice(1).map((to, place) => (edges[place] + to) / 2);
    return Math.min(
      ...samples.map((x) => {
        const { over } = stretchAt(alone.readableOver, x);
        const below = over.slice(0, over.length - layersOnTop);
        const truth = x >= lyingFrom && x < lyingTo ? [...below, lying.layer, ...over.slice(below.length)] : over;
        return ratio(readColour(colours[stretchAt(written, x).colour])!.rgb, groundAsDrawn(colours, truth)!);
      }),
    );
  };

  it("reads at 4.5:1 or better on every ground under it, at every velocity, chosen or not, on every kind of row, in or out of the cycle, across its edge, between clips and on the pad view's cells", () => {
    expect(EVERY_THEME).toHaveLength(32);
    const short = wordsUnderTheRule(["not chosen", "chosen"], (colours, { vp, ground, pitch, startTick, velocity }, kind) => {
      const state: NoteState = { selected: kind === "chosen" ? new Set(["1:1"]) : none, removed: none, dragged: none, hearingProposal: false, preview: {}, ...ground };
      const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
      return leastContrastOf(colours, notePaint(sung, state, vp).lyric!);
    });
    expect(short).toEqual([]);
  }, 120_000);

  const UNDER_VELOCITIES = [MIN_VELOCITY, 64, MAX_VELOCITY];
  const overAnotherNote = UNDER_VELOCITIES.flatMap((under) => [
    `over a note of velocity ${under}`,
    `chosen, over a note of velocity ${under}`,
    `over a chosen note of velocity ${under}`,
    `chosen, over a chosen note of velocity ${under}`,
  ]);
  const velocityUnder = (kind: string) => Number(kind.split(" ").at(-1));
  const underIsChosen = (kind: string) => kind.includes("over a chosen");
  const bodyUnder = (kind: string): Layer => ({ colour: underIsChosen(kind) ? "noteSelected" : "note", alpha: velocityAlpha(velocityUnder(kind)) });

  it("reads at 4.5:1 or better over another note painted before it on its row, chosen or not, loud or quiet, and over its own ghost while dragged", () => {
    const short = wordsUnderTheRule([...overAnotherNote, "dragged over its own ghost"], (colours, { vp, ground, pitch, startTick, velocity }, kind) => {
      const sung: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
      const chosen = new Set([...(underIsChosen(kind) ? ["1:1"] : []), ...(kind.startsWith("chosen") ? ["1:2"] : [])]);
      const plain: NoteState = { selected: chosen, removed: none, dragged: none, hearingProposal: false, preview: {}, ...ground };
      if (kind.startsWith("dragged")) {
        const dragged: NoteState = { ...plain, dragged: new Set(["1:2"]), preview: { move: { deltaTicks: 240, deltaPlaces: 0 } } };
        const landed = { ...sung, startTick: startTick + 240 };
        const ghost: Lying = { over: { startTick, endTick: startTick + 480 }, layer: { colour: "noteGhost", alpha: 1 } };
        return leastContrastWithSomethingUnder(colours, notesPaint([sung], dragged, vp).paints[0].lyric!, notePaint(landed, plain, vp).lyric!, ghost, 1, vp);
      }
      const under: NoteView = { ...sung, noteId: 1, startTick: startTick - 240, velocity: velocityUnder(kind), lyric: "" };
      const lying: Lying = { over: { startTick: under.startTick, endTick: under.startTick + 480 }, layer: bodyUnder(kind) };
      return leastContrastWithSomethingUnder(colours, notesPaint([under, sung], plain, vp).paints[1].lyric!, notePaint(sung, plain, vp).lyric!, lying, 1, vp);
    });
    expect(short).toEqual([]);
  }, 120_000);

  it("reads at 4.5:1 or better on a note a proposal would add, the proposal heard or the original, over a removed note's ghost, a note still drawn under it or neither, at every velocity, on every kind of row, in or out of the cycle, across its edge, between clips and on the pad view's cells", () => {
    const kinds = ["proposal heard", "original heard", ...["over a removed note's ghost", ...overAnotherNote].flatMap((over) => [`proposal heard ${over}`, `original heard ${over}`])];
    const short = wordsUnderTheRule(kinds, (colours, { vp, ground, pitch, startTick, velocity }, kind) => {
      const added = { pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
      const hearingProposal = kind.startsWith("proposal");
      const alone = addedPaint(added, { ...ground, hearingProposal, under: [] }, vp).lyric!;
      if (!kind.includes(" over ")) return leastContrastOf(colours, alone);
      const lying: Lying = { over: { startTick: startTick + 120, endTick: startTick + 600 }, layer: kind.includes("ghost") ? { colour: "noteGhost", alpha: 1 } : bodyUnder(kind) };
      const painted = addedPaint(added, { ...ground, hearingProposal, under: [{ pitch, ...lying }] }, vp).lyric!;
      return leastContrastWithSomethingUnder(colours, painted, alone, lying, hearingProposal ? 1 : 0, vp);
    });
    expect(short).toEqual([]);
  }, 120_000);

  it("reads at 4.5:1 or better over a repeat under it, under a live note over it, and on a note a proposal would add over a repeat or a live note, the proposal heard or the original, loud or quiet", () => {
    const kinds = UNDER_VELOCITIES.flatMap((under) => [
      `a note over a repeat of velocity ${under}`,
      `a note under a live note of velocity ${under}`,
      `a chosen note under a live note of velocity ${under}`,
      `a note under two live notes of velocity ${under}`,
      ...["proposal heard", "original heard"].flatMap((heard) => [`${heard} over a repeat of velocity ${under}`, `${heard} over a live note of velocity ${under}`]),
    ]);
    const short = wordsUnderTheRule(kinds, (colours, { vp, ground, pitch, startTick, velocity }, kind) => {
      const shape = { pitch, startTick: startTick + 120, durationTicks: 480, velocity: velocityUnder(kind) };
      const patch = kind.includes("repeat") ? repeatPatch({ clipId: 1, trackId: 1, ...shape }) : livePatch(shape);
      const lying: Lying = { over: patch.over, layer: patch.layer };
      if (kind.startsWith("a note")) {
        const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
        const plain: NoteState = { selected: none, removed: none, dragged: none, hearingProposal: false, preview: {}, ...ground };
        if (kind.includes("live note")) {
          const state = kind.includes("chosen") ? { ...plain, selected: new Set(["1:1"]) } : plain;
          const twice = kind.includes("two live notes");
          const lyingTwice: Lying = twice ? { ...lying, layer: { colour: "note", alpha: 1 - (1 - patch.layer.alpha) ** 2 } } : lying;
          const { paints, overLive } = wordsOverLive(notesPaint([sung], state, vp), state, vp, twice ? [patch, patch] : [patch]);
          const whole = { ...paints[0].lyric!, readableOver: [...paints[0].lyric!.readableOver, ...overLive[0].readableOver].sort((one, other) => one.from - other.from) };
          return leastContrastWithSomethingUnder(colours, whole, notePaint(sung, state, vp).lyric!, lyingTwice, 0, vp);
        }
        return leastContrastWithSomethingUnder(colours, notesPaint([sung], plain, vp, [patch]).paints[0].lyric!, notePaint(sung, plain, vp).lyric!, lying, 1, vp);
      }
      const added = { pitch, startTick, durationTicks: 480, velocity, lyric: "la" };
      const hearingProposal = kind.startsWith("proposal");
      const painted = addedPaint(added, { ...ground, hearingProposal, under: [patch] }, vp).lyric!;
      const alone = addedPaint(added, { ...ground, hearingProposal, under: [] }, vp).lyric!;
      return leastContrastWithSomethingUnder(colours, painted, alone, lying, hearingProposal ? 1 : 0, vp);
    });
    expect(short).toEqual([]);
  }, 120_000);
});

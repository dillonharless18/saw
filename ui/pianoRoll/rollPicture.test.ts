import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import type { Drag } from "./editing";
import { padRows, semitoneRows, type Rect, type Viewport } from "./geometry";
import {
  BEAT_LINE_ALPHA,
  addedOutline,
  addedPaint,
  behindOutline,
  boxPaint,
  gridLines,
  gridLineStep,
  livePaint,
  cycleFill,
  drawnPaint,
  gapFills,
  noteFill,
  outsideFills,
  notePaint,
  notesPaint,
  addedPaints,
  lyricPaint,
  LARGEST_LYRIC_PX,
  SMALLEST_LYRIC_PX,
  removalRing,
  rowPaint,
  stepCells,
  proposedVelocityAlpha,
  velocityAlpha,
  type NoteState,
  type RowPatch,
  type Stretch,
  type Veil,
} from "./rollPicture";

const meter = { ticksPerBeat: 960, ticksPerBar: 3_840, lengthTicks: 7_680 };
const keys: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const pads: Viewport = { startTick: 0, endTick: 7_680, rows: padRows([{ pitch: 36 }, { pitch: 38 }]), width: 768, height: 120 };
const rect = { x: 10, y: 20, width: 30, height: 20 };

describe("a note's rectangles", () => {
  it("is filled just inside its row and start, never thinner than a pixel", () => {
    expect(noteFill(rect)).toEqual({ x: 10.5, y: 21, width: 29, height: 18 });
    expect(noteFill({ ...rect, width: 0.5 }).width).toBe(1);
  });

  it("is outlined inside its row when it belongs to another track, never to nothing", () => {
    expect(behindOutline(rect)).toEqual({ x: 11, y: 21.5, width: 28, height: 17 });
    expect(behindOutline({ ...rect, width: 1, height: 2 })).toMatchObject({ width: 1, height: 1 });
  });

  describe("when a proposal would remove it, is ringed with a 1 px line on its row, just outside its fill, as bug 442 asked", () => {
    const insideOfTheLine = (ring: Rect): Rect => ({ x: ring.x + 0.5, y: ring.y + 0.5, width: ring.width - 1, height: ring.height - 1 });
    const outsideOfTheLine = (ring: Rect): Rect => ({ x: ring.x - 0.5, y: ring.y - 0.5, width: ring.width + 1, height: ring.height + 1 });

    it.each([
      ["a note", rect],
      ["a very short note", { ...rect, width: 0.5 }],
      ["a note on a row 3 px high", { ...rect, height: 3 }],
      ["a note on a row 2 px high", { ...rect, height: 2 }],
    ])("so the line lies around the fill of %s and covers none of it", (_, note) => {
      expect(insideOfTheLine(removalRing(note))).toEqual(noteFill(note));
    });

    it("so the line stays on its own row, never on the row above or below", () => {
      const outside = outsideOfTheLine(removalRing(rect));
      expect(outside.y).toBe(rect.y);
      expect(outside.y + outside.height).toBe(rect.y + rect.height);
    });

    it("so the line touches neither neighbour's fill when notes meet end to start", () => {
      const outside = outsideOfTheLine(removalRing(rect));
      const before = noteFill({ ...rect, x: rect.x - rect.width });
      expect(outside.x).toBeGreaterThanOrEqual(before.x + before.width);
      expect(outside.x + outside.width).toBeLessThanOrEqual(noteFill({ ...rect, x: rect.x + rect.width }).x);
    });
  });

  it("is outlined one pixel inside its fill when a proposal would add it", () => {
    expect(addedOutline(rect)).toEqual({ x: 11, y: 21.5, width: 28, height: 17 });
    expect(addedOutline({ ...rect, width: 0.5 }).width).toBe(1);
  });
});

describe("a row of the roll", () => {
  it("is a white key's band, the plain gutter and a white key at the gutter's left edge", () => {
    const paint = rowPaint({ pitch: 71, label: null, band: "white", mark: "none", hovered: false }, keys, 44);

    expect(paint).toEqual({
      fills: [
        { colour: "keyWhite", rect: { x: 44, y: 0, width: 768, height: 20 } },
        { colour: "surface", rect: { x: 0, y: 0, width: 44, height: 20 } },
        { colour: "keyboardWhite", rect: { x: 0, y: 0, width: 12, height: 20 } },
      ],
      label: null,
    });
  });

  it("shades a black key's gutter too, and draws a shorter black key over the white", () => {
    const paint = rowPaint({ pitch: 70, label: null, band: "black", mark: "none", hovered: false }, keys, 44);

    expect(paint.fills).toEqual([
      { colour: "keyBlack", rect: { x: 44, y: 20, width: 768, height: 20 } },
      { colour: "keyBlack", rect: { x: 0, y: 20, width: 44, height: 20 } },
      { colour: "keyboardWhite", rect: { x: 0, y: 20, width: 12, height: 20 } },
      { colour: "keyboardBlack", rect: { x: 0, y: 20, width: 8, height: 20 } },
    ]);
  });

  it.each([
    ["C", 60, 239],
    ["F", 65, 139],
  ])("closes a %s's key at its foot, where two white keys meet", (_, pitch, lineY) => {
    const paint = rowPaint({ pitch, label: null, band: "white", mark: "none", hovered: false }, keys, 44);

    expect(paint.fills[3]).toEqual({ colour: "keyboardBlack", rect: { x: 0, y: lineY, width: 12, height: 1 } });
  });

  it.each([
    ["C", 60, 239],
    ["F", 65, 139],
  ])("draws a faint line across the gutter and the grid at a %s's foot, so the two white rows meeting there read as two", (_, pitch, lineY) => {
    const paint = rowPaint({ pitch, label: null, band: "white", mark: "none", hovered: false }, keys, 44);

    expect(paint.fills).toContainEqual({ colour: "gridBarLine", alpha: BEAT_LINE_ALPHA, rect: { x: 12, y: lineY, width: 800, height: 1 } });
  });

  it.each([
    ["B", 71, "white"],
    ["E", 64, "white"],
    ["D", 62, "white"],
    ["A#", 70, "black"],
  ] as const)("draws no line at a %s's foot", (_, pitch, band) => {
    const paint = rowPaint({ pitch, label: null, band, mark: "none", hovered: false }, keys, 44);

    expect(paint.fills.some((each) => each.colour === "gridBarLine")).toBe(false);
  });

  it("keeps a root C's own line over the faint one", () => {
    const paint = rowPaint({ pitch: 60, label: "C4", band: "white", mark: "root", hovered: false }, keys, 44);

    expect(paint.fills.map(({ colour }) => colour).slice(4)).toEqual(["gridBarLine", "scaleMarker", "scaleRootLine"]);
  });

  it("marks the root wider than another note of the key, and lines the foot of the root's row", () => {
    const root = rowPaint({ pitch: 60, label: "C4", band: "white", mark: "root", hovered: false }, keys, 44);
    const scale = rowPaint({ pitch: 62, label: null, band: "white", mark: "scale", hovered: false }, keys, 44);

    expect(root.fills.slice(5)).toEqual([
      { colour: "scaleMarker", rect: { x: 34, y: 221, width: 10, height: 18 } },
      { colour: "scaleRootLine", rect: { x: 44, y: 238, width: 768, height: 2 } },
    ]);
    expect(scale.fills.slice(3)).toEqual([{ colour: "scaleMarker", rect: { x: 40, y: 181, width: 4, height: 18 } }]);
  });

  it("names a C in the gutter, muted, right of the keyboard and halfway down its row", () => {
    const paint = rowPaint({ pitch: 60, label: "C4", band: "white", mark: "none", hovered: false }, keys, 44);

    expect(paint.label).toEqual({ text: "C4", font: "10px system-ui", colour: "textMuted", x: 16, y: 230 });
  });

  it("names the row under the pointer in the full text colour", () => {
    const paint = rowPaint({ pitch: 70, label: "A#4", band: "black", mark: "none", hovered: true }, keys, 44);

    expect(paint.label).toEqual({ text: "A#4", font: "10px system-ui", colour: "text", x: 16, y: 30 });
  });

  it("is a pad's row with a line under it, gutter and all, no keyboard, and its name a size larger at the gutter's edge", () => {
    const paint = rowPaint({ pitch: 36, label: "kick", band: "pad", mark: "none", hovered: false }, pads, 76);

    expect(paint.fills).toEqual([
      { colour: "keyWhite", rect: { x: 76, y: 60, width: 768, height: 60 } },
      { colour: "surface", rect: { x: 0, y: 60, width: 76, height: 60 } },
      { colour: "gridBarLine", rect: { x: 0, y: 119, width: 844, height: 1 } },
    ]);
    expect(paint.label).toEqual({ text: "kick", font: "11px system-ui", colour: "textMuted", x: 6, y: 90 });
  });
});

describe("the step grid's cells", () => {
  const rows = [
    { pitch: 38, label: "snare", band: "pad" as const, mark: "none" as const, hovered: false },
    { pitch: 36, label: "kick", band: "pad" as const, mark: "none" as const, hovered: false },
  ];

  it("are not drawn on a piano roll", () => {
    expect(stepCells(meter, keys, 240, rows)).toBeNull();
  });

  it("are not drawn when a step is narrower than 5 px", () => {
    expect(stepCells(meter, pads, 40, rows)).toBeNull();
  });

  it("are a column for every step, the first beat of each pair the stronger", () => {
    const columns = stepCells(meter, pads, 480, rows)!;

    expect(columns).toHaveLength(16);
    expect(columns.map((column) => column.alpha).slice(0, 5)).toEqual([1, 1, 0.55, 0.55, 1]);
    expect(columns[1].rects).toEqual([
      { x: 49.5, y: 2, width: 45, height: 55 },
      { x: 49.5, y: 62, width: 45, height: 55 },
    ]);
  });

  it("stop at the project's end in a view that runs past it", () => {
    expect(stepCells({ ...meter, lengthTicks: 960 }, pads, 480, rows)).toHaveLength(2);
  });
});

describe("the grid's lines", () => {
  const bars = (count: number, width: number): Viewport => ({ ...keys, endTick: count * meter.ticksPerBar, width });

  it("fall on every grid step finer than a beat while they are 8 px apart or more", () => {
    expect(gridLineStep(meter, keys, 240, false)).toBe(240);
    expect(gridLineStep(meter, keys, 80, false)).toBe(80);
    expect(gridLineStep(meter, keys, 70, false)).toBe(960);
  });

  it("fall only on bars at Fit on an 88-bar project, where beats are under 8 px apart", () => {
    const fit = bars(88, 1_000);

    expect(gridLineStep(meter, fit, 240, false)).toBe(3_840);
    expect(gridLines(meter, fit, 240, false)).toHaveLength(89);
    expect(gridLines(meter, fit, 240, false).every((line) => line.colour === "gridBarLine" && line.alpha === 1)).toBe(true);
  });

  it("fall on beats at Fit when the beats are 8 px apart or more", () => {
    expect(gridLineStep(meter, bars(88, 3_000), 240, false)).toBe(960);
  });

  it("come back to the grid step when zoomed in on the same project", () => {
    expect(gridLineStep(meter, { ...bars(88, 1_000), endTick: 2 * meter.ticksPerBar }, 240, false)).toBe(240);
  });

  it("fall on every 2, 4 or 8 bars, as the ruler numbers them, when bars are under 8 px apart", () => {
    expect(gridLineStep(meter, bars(200, 1_000), 240, false)).toBe(2 * 3_840);
    expect(gridLineStep(meter, bars(400, 1_000), 240, false)).toBe(4 * 3_840);
    expect(gridLineStep(meter, bars(800, 1_000), 240, false)).toBe(8 * 3_840);
  });

  it("stop thinning once a step spans the whole view, so a view with no width still has an answer", () => {
    expect(gridLineStep(meter, bars(8, 0), 240, false)).toBe(8 * 3_840);
  });

  it("fall on every beat when the grid is a beat or coarser", () => {
    expect(gridLineStep(meter, keys, 1_920, false)).toBe(960);
  });

  it("fall on every step on the step grid, however the steps fall against the beats", () => {
    expect(gridLineStep(meter, pads, 1_920, true)).toBe(1_920);
  });

  it("are bar lines in full, beat lines fainter, and step lines in their own colour", () => {
    const lines = gridLines(meter, keys, 480, false);

    expect(lines.slice(0, 3)).toEqual([
      { x: 0.5, colour: "gridBarLine", alpha: 1 },
      { x: 48.5, colour: "gridLine", alpha: 1 },
      { x: 96.5, colour: "gridBarLine", alpha: 0.6 },
    ]);
    expect(lines).toHaveLength(17);
  });
});

describe("a note of the track being edited", () => {
  const note: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 127, lyric: "" };
  const none = new Set<string>();
  const cycleOverTheSecondBar: Veil = { colour: "cycleRegionOff", over: { startTick: 3_840, endTick: 7_680 } };
  const plain: NoteState = { selected: none, removed: none, dragged: none, hearingProposal: false, preview: {}, veil: cycleOverTheSecondBar, cells: null, gaps: [] };
  const mine = new Set(["1:1"]);

  it("is filled in the note colour, as solid as it is loud", () => {
    expect(notePaint(note, plain, keys)).toEqual({
      ghost: null,
      body: { colour: "note", alpha: 1, rect: { x: 96.5, y: 221, width: 47, height: 18 } },
      removalRing: null,
      lyric: null,
    });
    expect(notePaint({ ...note, velocity: 0 }, plain, keys).body?.alpha).toBe(0.55);
  });

  it("is filled in the selection colour while selected", () => {
    expect(notePaint(note, { ...plain, selected: mine }, keys).body?.colour).toBe("noteSelected");
  });

  it("is only a ghost while a proposal that would remove it is heard", () => {
    expect(notePaint(note, { ...plain, removed: mine, hearingProposal: true }, keys)).toEqual({
      ghost: { x: 96.5, y: 221, width: 47, height: 18 },
      body: null,
      removalRing: null,
      lyric: null,
    });
  });

  it("is ringed while the original is heard and a proposal would remove it", () => {
    expect(notePaint(note, { ...plain, removed: mine }, keys).removalRing).toEqual({ x: 96, y: 220.5, width: 48, height: 19 });
  });

  it("is drawn where a drag would land it, its original left as a ghost", () => {
    const moving = { ...plain, dragged: mine, preview: { move: { deltaTicks: 960, deltaPlaces: 1 } } };

    expect(notePaint(note, moving, keys)).toEqual({
      ghost: { x: 96.5, y: 221, width: 47, height: 18 },
      body: { colour: "note", alpha: 1, rect: { x: 192.5, y: 201, width: 47, height: 18 } },
      removalRing: null,
      lyric: null,
    });
  });

  it("leaves no ghost for a resize that changes nothing yet", () => {
    expect(notePaint(note, { ...plain, dragged: mine, preview: { resize: 0 } }, keys).ghost).toBeNull();
  });
  it("shows its lyric inside its bar, at the bar's left, clipped to the bar, in an ink that reads over its row and its own colour", () => {
    expect(notePaint({ ...note, lyric: "twin" }, plain, keys).lyric).toEqual({
      text: "twin",
      font: "12px system-ui",
      readableOver: [
        {
          from: 96,
          to: 144,
          over: [
            { colour: "keyWhite", alpha: 1 },
            { colour: "note", alpha: 1 },
          ],
        },
      ],
      x: 99.5,
      y: 230,
      within: { x: 96.5, y: 221, width: 47, height: 18 },
    });
  });

  const under = (sung: NoteView, state: NoteState = plain, vp: Viewport = keys) => {
    return notePaint({ ...sung, lyric: "twin" }, state, vp).lyric?.readableOver.map(({ over }) => over) ?? null;
  };
  const stretches = (sung: NoteView, state: NoteState = plain) => {
    return notePaint({ ...sung, lyric: "twin" }, state, keys).lyric?.readableOver.map(({ from, to }) => [from, to]) ?? null;
  };
  const row = (colour: "keyWhite" | "keyBlack") => ({ colour, alpha: 1 }) as const;
  const body = { colour: "note", alpha: 1 } as const;

  it("has under its lyric the note as drawn: as faint as it is quiet, in the chosen colour when chosen", () => {
    expect(under({ ...note, velocity: 1 })).toEqual([[row("keyWhite"), { colour: "note", alpha: velocityAlpha(1) }]]);
    expect(under(note, { ...plain, selected: mine })?.[0].at(-1)).toEqual({ colour: "noteSelected", alpha: 1 });
  });

  it("has under its lyric the colour of its row: a black key's, a white key's or a pad's", () => {
    expect(under({ ...note, pitch: 61 })?.[0][0]).toEqual(row("keyBlack"));
    expect(under({ ...note, pitch: 62 })?.[0][0]).toEqual(row("keyWhite"));
    expect(under({ ...note, pitch: 38 }, plain, pads)?.[0][0]).toEqual(row("keyWhite"));
  });

  it("has the cycle's veil under its lyric inside the cycle, on or off, and both grounds where it crosses the cycle's edge", () => {
    const veiled = [row("keyWhite"), { colour: "cycleRegionOff", alpha: 1 }, body];
    expect(under({ ...note, startTick: 3_840 })).toEqual([veiled]);
    expect(under({ ...note, startTick: 3_840 }, { ...plain, veil: { ...cycleOverTheSecondBar, colour: "cycleRegion" } })?.[0][1]).toEqual({ colour: "cycleRegion", alpha: 1 });
    expect(under({ ...note, startTick: 960 })).toEqual([[row("keyWhite"), body]]);
    expect(under({ ...note, startTick: 3_600 })).toEqual([[row("keyWhite"), body], veiled]);
    expect(under({ ...note, startTick: 7_440 })).toEqual([veiled, [row("keyWhite"), body]]);
    expect(stretches({ ...note, startTick: 3_600 })).toEqual([
      [360, 384],
      [384, 408],
    ]);
  });

  it("has the shade between clips under its lyric where it lies in a gap, under the cycle's veil", () => {
    const betweenClips: NoteState = { ...plain, gaps: [{ startTick: 3_000, endTick: 4_000 }] };
    expect(under({ ...note, startTick: 3_840 }, betweenClips)).toEqual([
      [row("keyWhite"), { colour: "clipGap", alpha: 1 }, { colour: "cycleRegionOff", alpha: 1 }, body],
      [row("keyWhite"), { colour: "cycleRegionOff", alpha: 1 }, body],
    ]);
  });

  it("has each step's cell under its lyric where the pad view shows cells, over the veil, fainter on a weak beat", () => {
    const withCells: NoteState = { ...plain, cells: { grid: 240, ticksPerBeat: 960 } };
    expect(under({ ...note, pitch: 38, startTick: 4_080, durationTicks: 240 }, withCells, pads)).toEqual([[row("keyWhite"), { colour: "cycleRegionOff", alpha: 1 }, { colour: "keyBlack", alpha: 1 }, body]]);
    expect(under({ ...note, pitch: 38, startTick: 1_200, durationTicks: 240 }, withCells, pads)?.[0][1]).toEqual({ colour: "keyBlack", alpha: 0.55 });
    expect(under({ ...note, pitch: 38, startTick: 1_680, durationTicks: 480 }, withCells, pads)?.map((layers) => layers[1].alpha)).toEqual([0.55, 1]);
  });

  it("has under a dragged note's lyric the row and the veil where the drag would land it", () => {
    const moving = { ...plain, dragged: mine, preview: { move: { deltaTicks: 2_880, deltaPlaces: 1 } } };
    expect(under(note, moving)).toEqual([[row("keyBlack"), { colour: "cycleRegionOff", alpha: 1 }, body]]);
  });

  it("is as faint as its velocity makes it whether or not it carries a lyric, so a quiet note still looks quiet", () => {
    for (const velocity of [1, 40, 80, 127]) {
      const sung = notePaint({ ...note, velocity, lyric: "twin" }, plain, keys).body;
      expect(sung).toEqual(notePaint({ ...note, velocity }, plain, keys).body);
      expect(sung?.alpha).toBe(velocityAlpha(velocity));
    }
    expect(velocityAlpha(1)).toBeLessThan(velocityAlpha(127));
  });

  it("moves its lyric with it while dragged", () => {
    const moving = { ...plain, dragged: mine, preview: { move: { deltaTicks: 960, deltaPlaces: 1 } } };

    expect(notePaint({ ...note, lyric: "twin" }, moving, keys).lyric?.within).toEqual({ x: 192.5, y: 201, width: 47, height: 18 });
  });
});

describe("a word on a note of the track, over what is painted before it on its row", () => {
  const none = new Set<string>();
  const plain: NoteState = { selected: none, removed: none, dragged: none, hearingProposal: false, preview: {}, veil: null, cells: null, gaps: [] };
  const note = (noteId: number, pitch: number, startTick: number, velocity: number, lyric = ""): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch, startTick, durationTicks: 960, velocity, lyric });
  const groundsUnder = (paints: ReturnType<typeof notesPaint>["paints"], place: number) =>
    paints[place].lyric?.readableOver.map(({ from, to, over }) => [from, to, over.map(({ colour, alpha }) => `${colour} ${alpha.toFixed(2)}`)]);

  it("has under it an earlier note's body on the same row, at that note's colour and strength, where the two overlap", () => {
    const { paints } = notesPaint([note(1, 60, 0, 127), note(2, 60, 480, 10, "la"), note(3, 62, 480, 127)], { ...plain, selected: new Set(["1:2"]) }, keys);
    expect(groundsUnder(paints, 1)).toEqual([
      [48, 96, ["keyWhite 1.00", "note 1.00", `noteSelected ${velocityAlpha(10).toFixed(2)}`]],
      [96, 144, ["keyWhite 1.00", `noteSelected ${velocityAlpha(10).toFixed(2)}`]],
    ]);
  });

  it("does not have under it a note painted after it, which covers it instead", () => {
    const { paints } = notesPaint([note(1, 60, 480, 10, "la"), note(2, 60, 0, 127)], plain, keys);
    expect(groundsUnder(paints, 0)).toEqual([[48, 144, ["keyWhite 1.00", `note ${velocityAlpha(10).toFixed(2)}`]]]);
  });

  it("has under it its own ghost and other dragged notes' ghosts left on its row while a drag moves it", () => {
    const moving: NoteState = { ...plain, dragged: new Set(["1:1", "1:2"]), preview: { move: { deltaTicks: 480, deltaPlaces: 0 } } };
    const { paints } = notesPaint([note(1, 60, 0, 127), note(2, 60, 960, 10, "la")], moving, keys);
    expect(groundsUnder(paints, 1)).toEqual([
      [144, 192, ["keyWhite 1.00", "noteGhost 1.00", `note ${velocityAlpha(10).toFixed(2)}`]],
      [192, 240, ["keyWhite 1.00", `note ${velocityAlpha(10).toFixed(2)}`]],
    ]);
  });

  it("has under it the ghost a removed note leaves while the proposal is heard", () => {
    const { paints } = notesPaint([note(1, 60, 0, 127), note(2, 60, 480, 10, "la")], { ...plain, removed: new Set(["1:1"]), hearingProposal: true }, keys);
    expect(groundsUnder(paints, 1)?.[0]).toEqual([48, 96, ["keyWhite 1.00", "noteGhost 1.00", `note ${velocityAlpha(10).toFixed(2)}`]]);
  });

  it("has under it what was painted on its row before the notes, and leaves that on the roll first for what is painted after", () => {
    const repeat: RowPatch = { pitch: 60, over: { startTick: 0, endTick: 960 }, layer: { colour: "note", alpha: 0.2 } };
    const { paints, left } = notesPaint([note(1, 60, 480, 10, "la")], plain, keys, [repeat]);
    expect(groundsUnder(paints, 0)).toEqual([
      [48, 96, ["keyWhite 1.00", "note 0.20", `note ${velocityAlpha(10).toFixed(2)}`]],
      [96, 144, ["keyWhite 1.00", `note ${velocityAlpha(10).toFixed(2)}`]],
    ]);
    expect(left[0]).toEqual(repeat);
  });

  it("leaves on the roll, for what is painted after the notes, each note's ghost and body in the order they are painted", () => {
    const moving: NoteState = { ...plain, dragged: new Set(["1:1"]), preview: { move: { deltaTicks: 0, deltaPlaces: 1 } } };
    const { left } = notesPaint([note(1, 60, 0, 127), note(2, 64, 480, 0)], moving, keys);
    expect(left).toEqual<RowPatch[]>([
      { pitch: 60, over: { startTick: 0, endTick: 960 }, layer: { colour: "noteGhost", alpha: 1 } },
      { pitch: 61, over: { startTick: 0, endTick: 960 }, layer: { colour: "note", alpha: 1 } },
      { pitch: 64, over: { startTick: 480, endTick: 1_440 }, layer: { colour: "note", alpha: velocityAlpha(0) } },
    ]);
  });
});

describe("a note's lyric", () => {
  const bar = (width: number, height: number) => ({ x: 10, y: 20, width, height });
  const NOTHING_UNDER: Stretch[] = [];

  it("is drawn as large as the row allows, up to a size that sits well in the roll", () => {
    expect(lyricPaint("star", bar(40, 10), NOTHING_UNDER)?.font).toBe("10px system-ui");
    expect(lyricPaint("star", bar(40, 30), NOTHING_UNDER)?.font).toBe(`${LARGEST_LYRIC_PX}px system-ui`);
  });

  it("is left out where the row is too short or the bar too narrow to read it", () => {
    expect(lyricPaint("star", bar(40, SMALLEST_LYRIC_PX - 1), NOTHING_UNDER)).toBeNull();
    expect(lyricPaint("star", bar(6, 18), NOTHING_UNDER)).toBeNull();
    expect(lyricPaint("", bar(40, 18), NOTHING_UNDER)).toBeNull();
  });
});

describe("a note a proposal would add", () => {
  const added = { pitch: 60, startTick: 960, durationTicks: 480, velocity: 127, lyric: "" };
  const bare = { veil: null, cells: null, gaps: [], under: [] };
  const heard = { ...bare, hearingProposal: true };
  const notHeard = { ...bare, hearingProposal: false };
  const outline = { x: 97, y: 221.5, width: 46, height: 17 };

  it("is filled and outlined while the proposal is heard", () => {
    expect(addedPaint(added, heard, keys)).toEqual({
      fill: { alpha: 0.8, rect: { x: 96.5, y: 221, width: 47, height: 18 } },
      outline,
      lyric: null,
    });
  });

  it("is outlined only, the outline as strong as ever, while the original is heard", () => {
    expect(addedPaint(added, notHeard, keys)).toEqual({ fill: null, outline, lyric: null });
  });

  it("has under its lyric its row and the proposal's fill at its strength while the proposal is heard", () => {
    expect(addedPaint({ ...added, lyric: "star", velocity: 1 }, heard, keys).lyric).toEqual({
      text: "star",
      font: "12px system-ui",
      readableOver: [{ from: 96, to: 144, over: [{ colour: "keyWhite", alpha: 1 }, { colour: "noteProposed", alpha: proposedVelocityAlpha(1) }] }],
      x: 99.5,
      y: 230,
      within: { x: 96.5, y: 221, width: 47, height: 18 },
    });
  });

  it("has under its lyric only its row while the original is heard, the outline being all that is drawn of it", () => {
    expect(addedPaint({ ...added, lyric: "star", pitch: 61 }, notHeard, keys).lyric?.readableOver.map(({ over }) => over)).toEqual([[{ colour: "keyBlack", alpha: 1 }]]);
  });

  it("has under its lyric each ground it crosses, stretch by stretch, as a note's lyric does", () => {
    const acrossTheCycle = { ...added, lyric: "star", startTick: 3_600, durationTicks: 480 };
    const ground = { veil: { colour: "cycleRegion", over: { startTick: 3_840, endTick: 7_680 } } as Veil, cells: null, gaps: [{ startTick: 0, endTick: 3_700 }], under: [] };
    const stretches = addedPaint(acrossTheCycle, { ...ground, hearingProposal: false }, keys).lyric?.readableOver;
    expect(stretches?.map(({ from, to, over }) => [from, to, over.map(({ colour }) => colour)])).toEqual([
      [360, 370, ["keyWhite", "clipGap"]],
      [370, 384, ["keyWhite"]],
      [384, 408, ["keyWhite", "cycleRegion"]],
    ]);
  });

  const lying = (pitch: number, startTick: number, endTick: number, colour: "noteGhost" | "note", alpha = 1): RowPatch => ({ pitch, over: { startTick, endTick }, layer: { colour, alpha } });
  const groundsOf = (paint: ReturnType<typeof addedPaint>) => paint.lyric?.readableOver.map(({ from, to, over }) => [from, to, over.map(({ colour }) => colour)]);

  it("has under its lyric what the track's notes leave on the same row, ghosts and bodies, where they lie", () => {
    const under = [lying(60, 1_200, 2_160, "noteGhost"), lying(61, 960, 1_440, "note"), lying(60, 1_320, 1_440, "note", 0.6)];
    expect(groundsOf(addedPaint({ ...added, lyric: "star" }, { ...heard, under }, keys))).toEqual([
      [96, 120, ["keyWhite", "noteProposed"]],
      [120, 132, ["keyWhite", "noteGhost", "noteProposed"]],
      [132, 144, ["keyWhite", "noteGhost", "note", "noteProposed"]],
    ]);
  });

  it("has under its lyric a note's body still drawn beneath it while the original is heard", () => {
    expect(groundsOf(addedPaint({ ...added, lyric: "star" }, { ...notHeard, under: [lying(60, 960, 1_440, "note")] }, keys))).toEqual([[96, 144, ["keyWhite", "note"]]]);
  });

  it("has under its lyric an earlier added note's fill on the same row while the proposal is heard", () => {
    const paints = addedPaints([{ ...added, startTick: 720 }, { ...added, lyric: "star" }], heard, keys);
    expect(groundsOf(paints[1])).toEqual([
      [96, 120, ["keyWhite", "noteProposed", "noteProposed"]],
      [120, 144, ["keyWhite", "noteProposed"]],
    ]);
    expect(groundsOf(addedPaints([{ ...added, startTick: 720 }, { ...added, lyric: "star" }], notHeard, keys)[1])).toEqual([[96, 144, ["keyWhite"]]]);
  });
});

describe("the box being dragged out", () => {
  const box = (current: { x: number; y: number }, kind: Drag["kind"] = "box"): Drag => ({
    kind,
    origin: { x: 100, y: 100 },
    current,
    notes: [],
    additive: false,
    clicks: 1,
  });

  it("spans its two corners whichever way it was dragged, its outline on the half pixel", () => {
    expect(boxPaint(box({ x: 40, y: 160 }))).toEqual({
      fill: { x: 40, y: 100, width: 60, height: 60 },
      outline: { x: 40.5, y: 100.5, width: 60, height: 60 },
    });
  });

  it("is not drawn with no drag, or for a move", () => {
    expect(boxPaint(null)).toBeNull();
    expect(boxPaint(box({ x: 40, y: 160 }, "move"))).toBeNull();
  });
});

describe("the note the pencil is drawing", () => {
  it("is filled as a note is, from its snapped start to the step the pointer is over", () => {
    expect(drawnPaint({ draw: { pitch: 60, startTick: 480, durationTicks: 720 } }, keys)).toEqual({
      alpha: velocityAlpha(100),
      rect: noteFill({ x: 48, y: 220, width: 72, height: 20 }),
    });
  });

  it("is not drawn for any other drag, or where the pencil can draw nothing", () => {
    expect(drawnPaint({}, keys)).toBeNull();
    expect(drawnPaint({ move: { deltaTicks: 240, deltaPlaces: 0 } }, keys)).toBeNull();
    expect(drawnPaint({ draw: null }, keys)).toBeNull();
  });
});

describe("the cycle", () => {
  it("is shaded from its start to its end, top to bottom", () => {
    expect(cycleFill({ startTick: 960, endTick: 4_800 }, true, keys)).toEqual({
      colour: "cycleRegion",
      rect: { x: 96, y: 0, width: 384, height: 480 },
    });
  });

  it("is shaded faint, in the same place, when the cycle is off", () => {
    expect(cycleFill({ startTick: 960, endTick: 4_800 }, false, keys)).toEqual({
      colour: "cycleRegionOff",
      rect: { x: 96, y: 0, width: 384, height: 480 },
    });
  });
});

describe("the bars no clip covers", () => {
  it("are shaded over the roll's whole height, each from where its gap starts to where it ends", () => {
    expect(gapFills([{ startTick: 0, endTick: 960 }, { startTick: 3_840, endTick: 7_680 }], keys)).toEqual([
      { colour: "clipGap", rect: { x: 0, y: 0, width: 96, height: 480 } },
      { colour: "clipGap", rect: { x: 384, y: 0, width: 384, height: 480 } },
    ]);
  });
});

describe("the bars outside an open proposal", () => {
  it("are dimmed over the roll's whole height, each from where it starts to where it ends", () => {
    expect(outsideFills([{ startTick: 0, endTick: 960 }, { startTick: 3_840, endTick: 7_680 }], keys)).toEqual([
      { colour: "outsideProposal", rect: { x: 0, y: 0, width: 96, height: 480 } },
      { colour: "outsideProposal", rect: { x: 384, y: 0, width: 384, height: 480 } },
    ]);
  });
});

describe("a note played live while recording", () => {
  const played = { pitch: 60, startTick: 960, durationTicks: 480, velocity: 100 };
  const asANote: NoteView = { ...played, clipId: 1, noteId: 1, trackId: 1, lyric: "" };
  const state: NoteState = { selected: new Set(), removed: new Set(), dragged: new Set(), hearingProposal: false, preview: {}, veil: null, cells: null, gaps: [] };

  it("fills the same place a note would, dimmer than a note as loud", () => {
    const live = livePaint(played, keys);
    const note = notePaint(asANote, state, keys);

    expect(live.rect).toEqual(note.body!.rect);
    expect(live.alpha).toBeLessThan(note.body!.alpha / 2);
  });

  it("grows with its length while its key is held", () => {
    const now = livePaint(played, keys);
    const later = livePaint({ ...played, durationTicks: 960 }, keys);

    expect(later.rect.x).toBe(now.rect.x);
    expect(later.rect.width).toBeGreaterThan(now.rect.width);
  });
});

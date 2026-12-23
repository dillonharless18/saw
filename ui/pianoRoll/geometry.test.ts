import { describe, expect, it } from "vitest";

import { cursorAt, PENCIL_CURSOR } from "./cursor";
import {
  fitViewport,
  playRange,
  reachableTick,
  rollRows,
  rowsFor,
  samePitchRange,
  sameTickRange,
  overlap,
  viewportOf,
  inGutter,
  padAt,
  padRows,
  hitTest,
  notesInBox,
  noteRect,
  pointToCell,
  stablePitchRange,
  type Viewport,
  rulerMarks,
  rulerTick,
  unitsSpanned,
  rowInKey,
  semitoneRows,
} from "./geometry";

const viewport: Viewport = {
  startTick: 0,
  endTick: 7_680,
  rows: semitoneRows({ lowPitch: 48, highPitch: 71 }),
  width: 768,
  height: 480,
};

describe("note rectangles", () => {
  it("puts the highest pitch in the top row", () => {
    const note = { pitch: 71, startTick: 0, durationTicks: 960 };

    expect(noteRect(note, viewport)).toEqual({ x: 0, y: 0, width: 96, height: 20 });
  });

  it("puts the lowest pitch in the bottom row, offset by its start", () => {
    const note = { pitch: 48, startTick: 3_840, durationTicks: 480 };

    expect(noteRect(note, viewport)).toEqual({ x: 384, y: 460, width: 48, height: 20 });
  });
});

describe("fitting the view to a clip", () => {
  const size = { width: 800, height: 600 };

  it("frames the cycle and the notes' pitch range with two semitones of margin", () => {
    const notes = [
      { pitch: 41, startTick: 0, durationTicks: 3_600 },
      { pitch: 69, startTick: 1_440, durationTicks: 420 },
    ];

    const vp = fitViewport(notes, { startTick: 0, endTick: 7_680 }, size);

    expect(vp).toEqual({ startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 39, highPitch: 71 }), ...size });
  });

  it("shows at least two octaves so a narrow phrase is not drawn huge", () => {
    const notes = [
      { pitch: 60, startTick: 0, durationTicks: 480 },
      { pitch: 62, startTick: 480, durationTicks: 480 },
    ];

    const vp = fitViewport(notes, { startTick: 0, endTick: 3_840 }, size);

    expect(vp.rows).toEqual(semitoneRows({ lowPitch: 50, highPitch: 73 }));
  });
});

describe("points back to musical time and pitch", () => {
  it("finds the tick and the pitch row under a point", () => {
    expect(pointToCell({ x: 384, y: 45 }, viewport)).toEqual({ tick: 3_840, row: 69 });
    expect(pointToCell({ x: 0, y: 0 }, viewport)).toEqual({ tick: 0, row: 71 });
    expect(pointToCell({ x: 767.9, y: 479.9 }, viewport)).toEqual({ tick: 7_679, row: 48 });
  });
});

describe("hit-testing notes", () => {
  const quarter = { pitch: 69, startTick: 0, durationTicks: 960 };

  it("grabs a note's body, or its right edge for resizing", () => {
    expect(hitTest([quarter], { x: 10, y: 50 }, viewport)).toEqual({ note: quarter, part: "body" });
    expect(hitTest([quarter], { x: 91, y: 50 }, viewport)).toEqual({ note: quarter, part: "end" });
    expect(hitTest([quarter], { x: 89, y: 50 }, viewport)).toEqual({ note: quarter, part: "body" });
  });

  it("misses empty grid, including the row above and the space after", () => {
    expect(hitTest([quarter], { x: 10, y: 39 }, viewport)).toBeNull();
    expect(hitTest([quarter], { x: 97, y: 50 }, viewport)).toBeNull();
  });

  it("picks the note drawn on top where two overlap", () => {
    const later = { pitch: 69, startTick: 480, durationTicks: 960 };

    expect(hitTest([quarter, later], { x: 60, y: 50 }, viewport)?.note).toBe(later);
  });

  it("keeps most of a tiny note grabbable by its body", () => {
    const tiny = { pitch: 69, startTick: 0, durationTicks: 120 };

    expect(hitTest([tiny], { x: 7, y: 50 }, viewport)?.part).toBe("body");
    expect(hitTest([tiny], { x: 9, y: 50 }, viewport)?.part).toBe("end");
  });
});

describe("box selection", () => {
  const notes = [
    { pitch: 69, startTick: 0, durationTicks: 960 },
    { pitch: 60, startTick: 1_920, durationTicks: 480 },
    { pitch: 50, startTick: 5_760, durationTicks: 480 },
  ];

  it("selects every note the box touches, dragged in any direction", () => {
    const forwards = notesInBox(notes, { x: 50, y: 30 }, { x: 200, y: 230 }, viewport);
    const backwards = notesInBox(notes, { x: 200, y: 230 }, { x: 50, y: 30 }, viewport);

    expect(forwards).toEqual([notes[0], notes[1]]);
    expect(backwards).toEqual(forwards);
  });

  it("selects nothing when the box only covers empty grid", () => {
    expect(notesInBox(notes, { x: 300, y: 0 }, { x: 500, y: 400 }, viewport)).toEqual([]);
  });
});

describe("keeping the rows still while editing", () => {
  const shown = { lowPitch: 48, highPitch: 71 };

  it("keeps the shown pitch range while every note still fits in it", () => {
    const notes = [
      { pitch: 60, startTick: 0, durationTicks: 480 },
      { pitch: 62, startTick: 480, durationTicks: 480 },
    ];

    expect(stablePitchRange(shown, notes)).toEqual(shown);
  });

  it("widens just enough, with margin, when a note lands outside it", () => {
    const notes = [{ pitch: 75, startTick: 0, durationTicks: 480 }];

    expect(stablePitchRange(shown, notes)).toEqual({ lowPitch: 48, highPitch: 77 });
  });

  it("fits the notes when nothing is shown yet", () => {
    const notes = [
      { pitch: 41, startTick: 0, durationTicks: 480 },
      { pitch: 69, startTick: 0, durationTicks: 480 },
    ];

    expect(stablePitchRange(null, notes)).toEqual({ lowPitch: 39, highPitch: 71 });
  });
});

describe("ruler marks", () => {
  const meter = { ticksPerBeat: 960, ticksPerBar: 3_840 };
  const twoBars: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };

  it("numbers each bar at its line and ticks the beats between", () => {
    const marks = rulerMarks(twoBars, meter);
    expect(marks.filter((m) => m.bar !== null)).toEqual([
      { x: 0, bar: 1 },
      { x: 384, bar: 2 },
      { x: 768, bar: 3 },
    ]);
    expect(marks.filter((m) => m.bar === null).map((m) => m.x)).toEqual([96, 192, 288, 480, 576, 672]);
  });

  it("starts counting from the bar the view starts in", () => {
    const later = { ...twoBars, startTick: 7_680, endTick: 15_360 };
    expect(rulerMarks(later, meter).filter((m) => m.bar !== null).map((m) => m.bar)).toEqual([3, 4, 5]);
  });

  it("drops beat ticks, then thins the bar numbers, as bars get narrow", () => {
    const wide = { ...twoBars, endTick: 64 * 3_840 };
    const marks = rulerMarks(wide, meter);
    expect(marks.every((m) => m.bar !== null)).toBe(true);
    const numbered = marks.map((m) => m.bar);
    expect(numbered.slice(0, 4)).toEqual([1, 5, 9, 13]);
  });

  it("follows the meter", () => {
    const sixEight = { ticksPerBeat: 480, ticksPerBar: 2_880 };
    const oneBar = { ...twoBars, endTick: 2_880 };
    expect(rulerMarks(oneBar, sixEight).filter((m) => m.bar === null)).toHaveLength(5);
  });

  it("numbers only the first bar on a view no pixels wide", () => {
    expect(rulerMarks({ ...twoBars, width: 0 }, meter)).toEqual([{ x: 0, bar: 1 }]);
  });
});

describe("ruler clicks", () => {
  const twoBars: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };

  it("lands on the nearest grid step", () => {
    expect(rulerTick(250, twoBars, 240)).toBe(2_400);
    expect(rulerTick(255, twoBars, 240)).toBe(2_640);
    expect(rulerTick(0, twoBars, 240)).toBe(0);
  });

  it("stays inside the view: the last step, never the end itself", () => {
    expect(rulerTick(767, twoBars, 240)).toBe(7_440);
    expect(rulerTick(-20, twoBars, 240)).toBe(0);
    expect(rulerTick(0, { ...twoBars, startTick: 100, endTick: 3_940 }, 240)).toBe(240);
    expect(rulerTick(100, { ...twoBars, startTick: 480, endTick: 960 }, 1_920)).toBe(480);
  });
});

describe("the cycle a drag on the ruler means", () => {
  const BAR = 3_840;
  const BEAT = 960;
  const EIGHT_BARS = 8 * BAR;

  it("covers every bar the drag touched", () => {
    expect(unitsSpanned(2 * BAR + 100, 3 * BAR + 100, BAR, EIGHT_BARS)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
  });

  it("is the same whichever way the drag went", () => {
    expect(unitsSpanned(3 * BAR + 100, 2 * BAR + 100, BAR, EIGHT_BARS)).toEqual({ startTick: 2 * BAR, endTick: 4 * BAR });
  });

  it("is one unit when the drag stays inside one", () => {
    expect(unitsSpanned(BAR + 10, BAR + 900, BAR, EIGHT_BARS)).toEqual({ startTick: BAR, endTick: 2 * BAR });
    expect(unitsSpanned(BAR + 10, BAR + 900, BEAT, EIGHT_BARS)).toEqual({ startTick: BAR, endTick: BAR + BEAT });
  });

  it("does not take in the next bar when the drag ends exactly on a bar line", () => {
    expect(unitsSpanned(BAR + 10, 2 * BAR, BAR, EIGHT_BARS)).toEqual({ startTick: BAR, endTick: 2 * BAR });
  });

  it("stays inside the project and is never empty", () => {
    expect(unitsSpanned(7 * BAR + 10, 12 * BAR, BAR, EIGHT_BARS)).toEqual({ startTick: 7 * BAR, endTick: EIGHT_BARS });
    expect(unitsSpanned(-500, BAR - 10, BAR, EIGHT_BARS)).toEqual({ startTick: 0, endTick: BAR });
    expect(unitsSpanned(9 * BAR, 10 * BAR, BAR, EIGHT_BARS)).toEqual({ startTick: 7 * BAR, endTick: EIGHT_BARS });
  });
});

describe("the ruler in other meters", () => {
  it("numbers the bars and ticks the six eighth-note beats of 6/8", () => {
    const twoBars: Viewport = { startTick: 0, endTick: 5_760, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
    const marks = rulerMarks(twoBars, { ticksPerBeat: 480, ticksPerBar: 2_880 });
    expect(marks.filter((m) => m.bar !== null)).toEqual([
      { x: 0, bar: 1 },
      { x: 384, bar: 2 },
      { x: 768, bar: 3 },
    ]);
    expect(marks.filter((m) => m.bar === null).map((m) => m.x)).toEqual([64, 128, 192, 256, 320, 448, 512, 576, 640, 704]);
  });
});

describe("which rows a key marks", () => {
  const dMajor = { root: 2, pitchClasses: [1, 2, 4, 6, 7, 9, 11] };

  it("marks no row when the project has no key", () => {
    expect(rowInKey(62, null)).toBe("none");
  });

  it("marks the root in every octave", () => {
    expect([rowInKey(62, dMajor), rowInKey(50, dMajor), rowInKey(2, dMajor)]).toEqual(["root", "root", "root"]);
  });

  it("marks the other notes of the scale, and not the rest", () => {
    expect([rowInKey(66, dMajor), rowInKey(73, dMajor)]).toEqual(["scale", "scale"]);
    expect([rowInKey(60, dMajor), rowInKey(65, dMajor)]).toEqual(["none", "none"]);
  });
});

describe("a track of a million notes", () => {
  const notes = Array.from({ length: 1_000_000 }, (_, i) => ({ pitch: 40 + (i % 30), startTick: i, durationTicks: 1 }));
  notes[1] = { ...notes[1], pitch: 20 };
  notes[2] = { ...notes[2], pitch: 100 };

  it("is fitted and kept in view like any other", () => {
    expect(stablePitchRange(null, notes)).toEqual({ lowPitch: 18, highPitch: 102 });
    expect(stablePitchRange({ lowPitch: 48, highPitch: 71 }, notes)).toEqual({ lowPitch: 18, highPitch: 102 });
    expect(fitViewport(notes, { startTick: 0, endTick: 3_840 }, { width: 800, height: 600 }).rows).toEqual(semitoneRows({ lowPitch: 18, highPitch: 102 }));
  });
});

describe("the pointer over the roll", () => {
  const note = { pitch: 60, startTick: 960, durationTicks: 480 };

  it("is in the gutter left of the grid", () => {
    expect(inGutter({ x: -1, y: 0 })).toBe(true);
    expect(inGutter({ x: 0, y: 0 })).toBe(false);
  });

  it("finds the pad whose row it is over, and none past the pads", () => {
    const pads = [{ pitch: 36, name: "kick" }, { pitch: 38, name: "snare" }];
    const grid: Viewport = { ...viewport, rows: padRows(pads), height: 120 };

    expect(padAt({ x: -10, y: 90 }, grid, pads)).toBe(pads[0]);
    expect(padAt({ x: -10, y: 130 }, grid, pads)).toBeNull();
    expect(padAt({ x: -10, y: 90 }, viewport, null)).toBeNull();
  });

  it("shows what a press would do: resize at a note's end, move on its body, box on empty grid", () => {
    expect(cursorAt({ x: 142, y: 230 }, [note], viewport, null, false)).toBe("ew-resize");
    expect(cursorAt({ x: 110, y: 230 }, [note], viewport, null, false)).toBe("grab");
    expect(cursorAt({ x: 600, y: 230 }, [note], viewport, null, false)).toBe("crosshair");
  });

  it("is a pencil on empty grid with the pencil on, and on a note what it is without it", () => {
    expect(cursorAt({ x: 600, y: 230 }, [note], viewport, null, true)).toBe(PENCIL_CURSOR);
    expect(cursorAt({ x: 142, y: 230 }, [note], viewport, null, true)).toBe("ew-resize");
    expect(cursorAt({ x: 110, y: 230 }, [note], viewport, null, true)).toBe("grab");
    expect(cursorAt({ x: -10, y: 230 }, [note], viewport, [{ pitch: 36 }], true)).toBe("pointer");
  });

  it("draws the pencil from its picture with its tip at the bottom left, and a crosshair where no picture can be shown", () => {
    expect(PENCIL_CURSOR).toBe(
      `url("data:image/svg+xml,%3Csvg%20xmlns%3D'http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg'%20width%3D'20'%20height%3D'20'%20viewBox%3D'0%200%2020%2020'%3E%3Cpath%20d%3D'M2%2018l1.5-5L14%202.5l3.5%203.5L7%2016.5z'%20fill%3D'white'%20stroke%3D'black'%20stroke-width%3D'1.2'%20stroke-linejoin%3D'round'%2F%3E%3Cpath%20d%3D'M2%2018l1.5-5%203.5%203.5z'%20fill%3D'black'%2F%3E%3C%2Fsvg%3E") 2 18, crosshair`,
    );
  });

  it("is a pointer in the step grid's gutter, where a pad's name is pressed to hear it", () => {
    expect(cursorAt({ x: -10, y: 230 }, [note], viewport, [{ pitch: 36 }], false)).toBe("pointer");
    expect(cursorAt({ x: -10, y: 230 }, [note], viewport, null, false)).toBe("default");
  });
});

describe("the rows the roll keeps", () => {
  const notes = [{ pitch: 40, startTick: 0, durationTicks: 240 }];
  const shown = { lowPitch: 48, highPitch: 71 };
  const bass = { lowPitch: 28, highPitch: 51 };

  it("are the same range when both ends match, no range matching only no range", () => {
    expect(samePitchRange(shown, { lowPitch: 48, highPitch: 71 })).toBe(true);
    expect(samePitchRange(shown, { lowPitch: 48, highPitch: 72 })).toBe(false);
    expect(samePitchRange(null, null)).toBe(true);
    expect(samePitchRange(null, shown)).toBe(false);
  });

  it("are fitted afresh, at first and for another sound, to the notes or with none to the sound's home alone", () => {
    expect(stablePitchRange(null, notes, bass)).toEqual({ lowPitch: 29, highPitch: 52 });
    expect(stablePitchRange(null, [], bass)).toEqual(bass);
  });

  it("widen to reach a note outside them, whatever the sound's home", () => {
    expect(stablePitchRange(shown, notes, null)).toEqual({ lowPitch: 38, highPitch: 71 });
    expect(stablePitchRange(shown, notes, bass)).toEqual({ lowPitch: 38, highPitch: 71 });
  });

  it("are the pads on a drum track, otherwise the semitones of the range", () => {
    expect(rowsFor([{ pitch: 36 }, { pitch: 38 }], shown)).toEqual({ kind: "pads", padPitches: [36, 38], kitPitches: [36, 38] });
    expect(rowsFor([{ pitch: 38 }], shown, [{ pitch: 36 }, { pitch: 38 }])).toEqual({ kind: "pads", padPitches: [38], kitPitches: [36, 38] });
    expect(rowsFor(null, shown)).toEqual({ kind: "semitones", lowPitch: 48, highPitch: 71 });
  });
});

describe("the viewport of a laid-out roll", () => {
  const rows = semitoneRows({ lowPitch: 48, highPitch: 71 });
  const view = { startTick: 0, endTick: 7_680 };

  it("is the grid right of the gutter", () => {
    expect(viewportOf(view, rows, { width: 812, height: 480 }, 44)).toEqual({ ...view, rows, width: 768, height: 480 });
  });

  it("is none while the roll has no room past its gutter, or no height", () => {
    expect(viewportOf(view, rows, { width: 44, height: 480 }, 44)).toBeNull();
    expect(viewportOf(view, rows, { width: 812, height: 0 }, 44)).toBeNull();
  });
});

describe("a seek and the cycle", () => {
  const cycle = { startTick: 960, endTick: 4_800 };

  it("goes to the tick asked for while it is before the cycle's end", () => {
    expect(reachableTick(0, cycle)).toBe(0);
    expect(reachableTick(4_799, cycle)).toBe(4_799);
  });

  it("goes to the cycle's start from at or past its end, where the engine would play from at once", () => {
    expect(reachableTick(4_800, cycle)).toBe(960);
    expect(reachableTick(7_000, cycle)).toBe(960);
  });

  it("reaches anywhere in the project with the cycle off, and its start from at or past the project's end", () => {
    const project = { cycleRange: cycle, lengthTicks: 15_360 };
    expect(playRange({ ...project, cycleOn: true })).toEqual(cycle);
    const off = playRange({ ...project, cycleOn: false });
    expect(off).toEqual({ startTick: 0, endTick: 15_360 });
    expect(reachableTick(7_000, off)).toBe(7_000);
    expect(reachableTick(15_360, off)).toBe(0);
  });

  it("is the same cycle only when both ends match", () => {
    expect(sameTickRange(cycle, { startTick: 960, endTick: 4_800 })).toBe(true);
    expect(sameTickRange(cycle, { startTick: 960, endTick: 3_840 })).toBe(false);
    expect(sameTickRange(cycle, { startTick: 0, endTick: 4_800 })).toBe(false);
  });
});

describe("the overlap of two tick ranges", () => {
  it("runs from the later start to the earlier end", () => {
    expect(overlap({ startTick: 0, endTick: 3_840 }, { startTick: 960, endTick: 7_680 })).toEqual({ startTick: 960, endTick: 3_840 });
    expect(overlap({ startTick: 960, endTick: 1_920 }, { startTick: 0, endTick: 7_680 })).toEqual({ startTick: 960, endTick: 1_920 });
  });

  it("is nothing for ranges that only touch or do not meet", () => {
    expect(overlap({ startTick: 0, endTick: 960 }, { startTick: 960, endTick: 1_920 })).toBeNull();
    expect(overlap({ startTick: 1_920, endTick: 3_840 }, { startTick: 0, endTick: 960 })).toBeNull();
  });
});

describe("the rows of the roll, from the top", () => {
  const inC = { root: 0, pitchClasses: [0, 2, 4, 5, 7, 9, 11] };

  it("are the piano's keys, named at each C, banded as white and black keys and marked by the key", () => {
    const rows = rollRows({ lowPitch: 59, highPitch: 61 }, inC, null);

    expect(rows).toEqual([
      { pitch: 61, label: null, band: "black", mark: "none", hovered: false },
      { pitch: 60, label: "C4", band: "white", mark: "root", hovered: false },
      { pitch: 59, label: null, band: "white", mark: "scale", hovered: false },
    ]);
  });

  it("name the row under the pointer too", () => {
    const rows = rollRows({ lowPitch: 59, highPitch: 61 }, inC, null, 61);

    expect(rows[0]).toEqual({ pitch: 61, label: "C#4", band: "black", mark: "none", hovered: true });
    expect(rows.slice(1).map((row) => row.hovered)).toEqual([false, false]);
  });

  it("are a drum track's pads, the last pad on top, each named by its pad whatever the pointer is over, and none marked: a pad is no pitch", () => {
    const rows = rollRows(
      { lowPitch: 48, highPitch: 71 },
      inC,
      [
        { pitch: 36, name: "kick" },
        { pitch: 48, name: "high tom" },
      ],
      36,
    );

    expect(rows).toEqual([
      { pitch: 48, label: "high tom", band: "pad", mark: "none", hovered: false },
      { pitch: 36, label: "kick", band: "pad", mark: "none", hovered: false },
    ]);
  });

  it("are C3 to B4 when there are no notes and no sound has said where it sits", () => {
    expect(stablePitchRange(null, [])).toEqual({ lowPitch: 48, highPitch: 71 });
  });
});

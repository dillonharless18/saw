// Seam: piano-roll editing rules — where a click lands and how far a drag goes.
// Values are worked by hand in ticks (PPQ 960: a 1/16 grid step is 240 ticks).

import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import {
  boxSelection,
  copyOf,
  dragEffect,
  dragPreview,
  duplicateShift,
  gestureOutcome,
  isClick,
  louder,
  moveBounds,
  moveDelta,
  pasteAt,
  pressOutcome,
  selectedNotes,
  toggled,
  resizeDelta,
  snapDown,
  type Drag,
} from "./editing";
import { padRows, semitoneRows, type Viewport } from "./geometry";

const SIXTEENTH = 240;

describe("snapping a click to the grid", () => {
  it("lands at the start of the grid step the click falls in", () => {
    expect(snapDown(1_000, SIXTEENTH)).toBe(960);
    expect(snapDown(959, SIXTEENTH)).toBe(720);
    expect(snapDown(0, SIXTEENTH)).toBe(0);
  });
});

describe("dragging notes to move them", () => {
  // The visible area: 2 bars, pitches 48–71.
  const bounds = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }) };
  const selected = [
    { pitch: 60, startTick: 960, durationTicks: 240 },
    { pitch: 64, startTick: 1_920, durationTicks: 240 },
  ];

  it("moves by whole grid steps and whole semitones", () => {
    // 350 ticks right rounds to one step (240); up two rows.
    const from = { tick: 1_000, row: 60 };
    const to = { tick: 1_350, row: 62 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 240, deltaRows: 2 });
  });

  it("stops at the edges of the view so no note leaves it", () => {
    // Far left and far up: the first note stops at tick 0, the top note at 71.
    const from = { tick: 1_000, row: 60 };
    const to = { tick: -5_000, row: 90 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: -960, deltaRows: 7 });
  });

  it("keeps every note starting inside the view when dragged far right and down", () => {
    // The last note starts at 1_920; the latest grid start inside the view is 7_440.
    const from = { tick: 1_000, row: 60 };
    const to = { tick: 20_000, row: 0 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 5_520, deltaRows: -12 });
  });
});

describe("dragging a note's end to resize", () => {
  const eighth = { pitch: 60, startTick: 0, durationTicks: 480 };
  const quarter = { pitch: 64, startTick: 960, durationTicks: 960 };
  // Like the demo's arpeggio notes: just short of an eighth, ending off the grid at 900.
  const offGrid = { pitch: 60, startTick: 480, durationTicks: 420 };

  it("changes every selected length by the same whole grid steps when the grabbed end is on the grid", () => {
    // 500 ticks right rounds to 2 steps; 100 left rounds to none.
    expect(resizeDelta([eighth, quarter], eighth, 480, 980, SIXTEENTH)).toBe(480);
    expect(resizeDelta([eighth, quarter], eighth, 480, 380, SIXTEENTH)).toBe(0);
  });

  it("snaps the grabbed note's end to the grid line nearest the pointer", () => {
    // Dragged from its end at 900 to 700: the nearest 1/16 line is 720, leaving a 1/16 note.
    expect(resizeDelta([offGrid], offGrid, 900, 700, SIXTEENTH)).toBe(-180);
    // Dragged right to 1_100: the nearest line is 1_200.
    expect(resizeDelta([offGrid], offGrid, 900, 1_100, SIXTEENTH)).toBe(300);
    // The press can be anywhere in the handle: only the pointer's travel counts.
    expect(resizeDelta([offGrid], offGrid, 890, 690, SIXTEENTH)).toBe(-180);
  });

  it("stops shrinking when the shortest note is one grid step long", () => {
    // The 480-tick note can lose one 240 step and no more.
    expect(resizeDelta([eighth, quarter], quarter, 1_920, -2_000, SIXTEENTH)).toBe(-240);
    // Its end can reach the line at 720 (240 long) but not the one at 480.
    expect(resizeDelta([offGrid], offGrid, 900, -2_000, SIXTEENTH)).toBe(-180);
  });

  it("stops at the last grid line that leaves a note starting off the grid a full step", () => {
    // Starts at 230 and ends at 650: the line at 480 leaves 250, the one at 240 only 10.
    const lateStart = { pitch: 60, startTick: 230, durationTicks: 420 };

    expect(resizeDelta([lateStart], lateStart, 650, -2_000, SIXTEENTH)).toBe(-170);
  });

  it("never changes a length against the drag's direction", () => {
    // Already shorter than a step: dragging left must not snap it up to the line at 240.
    const short = { pitch: 60, startTick: 0, durationTicks: 100 };
    expect(resizeDelta([short], short, 100, -500, SIXTEENTH)).toBe(0);
    // 50 left of 900 is still nearest the line at 960, which would lengthen the note.
    expect(resizeDelta([offGrid], offGrid, 900, 850, SIXTEENTH)).toBe(0);
    // 20 right of 900 is nearest 960.
    expect(resizeDelta([offGrid], offGrid, 900, 920, SIXTEENTH)).toBe(60);
  });
});

describe("where a duplicate goes", () => {
  const note = (startTick: number, durationTicks: number) => ({ pitch: 60, startTick, durationTicks });

  it("starts where the selection ends when that is on the grid", () => {
    // A quarter then an eighth: 0 to 1_440.
    expect(duplicateShift([note(0, 960), note(960, 480)], SIXTEENTH)).toBe(1_440);
  });

  it("measures from the first start to the last end, whatever the order", () => {
    expect(duplicateShift([note(1_920, 240), note(960, 240)], SIXTEENTH)).toBe(1_200);
  });

  it("rounds the distance up to whole grid steps, so notes off the grid keep their feel", () => {
    // 100 to 960 is 860 ticks: four steps, 960.
    expect(duplicateShift([note(100, 860)], SIXTEENTH)).toBe(960);
    // A note shorter than a step still moves a whole step.
    expect(duplicateShift([note(0, 100)], SIXTEENTH)).toBe(SIXTEENTH);
  });

  it("is measured to the end of a long note that started early", () => {
    expect(duplicateShift([note(0, 1_920), note(480, 240)], SIXTEENTH)).toBe(1_920);
  });
});

describe("copying notes and pasting them", () => {
  const note = (pitch: number, startTick: number, durationTicks = 240, velocity = 100) => ({
    pitch,
    startTick,
    durationTicks,
    velocity,
  });

  it("puts the first copied note at the tick pasted to, the rest as far after it as they were", () => {
    const copied = copyOf([note(64, 4_320, 480, 70), note(60, 3_840)], SIXTEENTH);

    expect(pasteAt(copied, 960, SIXTEENTH)).toEqual([note(64, 1_440, 480, 70), note(60, 960)]);
  });

  it("keeps a phrase that starts off the grid as far off it", () => {
    // 100 ticks after the step at 3_840.
    const copied = copyOf([note(60, 3_940)], SIXTEENTH);

    expect(pasteAt(copied, 960, SIXTEENTH)).toEqual([note(60, 1_060)]);
  });

  it("pastes at the grid step the tick falls in, never after the tick", () => {
    const copied = copyOf([note(60, 0)], SIXTEENTH);

    expect(pasteAt(copied, 1_070, SIXTEENTH)[0].startTick).toBe(960);
    expect(pasteAt(copied, 1_199, SIXTEENTH)[0].startTick).toBe(960);
    expect(pasteAt(copied, 1_200, SIXTEENTH)[0].startTick).toBe(1_200);
  });
});

describe("making notes louder or quieter by a step", () => {
  it("changes every note by the same amount", () => {
    expect(louder([{ velocity: 100 }, { velocity: 60 }], 10)).toEqual([110, 70]);
    expect(louder([{ velocity: 100 }, { velocity: 60 }], -10)).toEqual([90, 50]);
  });

  it("stops each note at the loudest and the quietest it can be", () => {
    expect(louder([{ velocity: 120 }, { velocity: 60 }], 10)).toEqual([127, 70]);
    expect(louder([{ velocity: 5 }, { velocity: 60 }], -10)).toEqual([1, 50]);
  });
});

describe("a note that is already beyond what the keys can reach", () => {
  it("is not made louder by asking for quieter", () => {
    // Velocity 0 can come from a file; the keys stop at 1.
    expect(louder([{ velocity: 0 }], -10)).toEqual([0]);
    expect(louder([{ velocity: 0 }], 10)).toEqual([10]);
  });
});

describe("a selection of a million notes", () => {
  const notes = Array.from({ length: 1_000_000 }, (_, i) => ({ pitch: 60 + (i % 2), startTick: 960 + (i % 960), durationTicks: 240, velocity: 100 }));
  const bounds = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }) };

  it("is moved, resized, duplicated and copied like any other", () => {
    expect(moveDelta(notes, { tick: 0, row: 0 }, { tick: -9_600, row: 0 }, 240, bounds).deltaTicks).toBe(-960);
    expect(resizeDelta(notes, notes[0], 1_200, 1_440, 240)).toBe(240);
    expect(duplicateShift(notes, 240)).toBe(1_200);
    expect(copyOf(notes, 240)[0].offsetTicks).toBe(0);
  });
});

describe("what a drag in progress would do", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const note: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100 };
  const dragOf = (kind: Drag["kind"], current: { x: number; y: number }): Drag => ({
    kind,
    origin: { x: 100, y: 230 },
    current,
    notes: [note],
    grabbed: note,
    additive: false,
  });

  it("may move notes anywhere in the project, within the rows shown", () => {
    expect(moveBounds(7_680, view)).toEqual({ startTick: 0, endTick: 7_680, rows: view.rows });
  });

  it("moves by the grid steps and rows the pointer has travelled", () => {
    expect(dragPreview(dragOf("move", { x: 148, y: 190 }), 7_680, view, SIXTEENTH)).toEqual({
      move: { deltaTicks: 480, deltaRows: 2 },
    });
  });

  it("resizes the grabbed note's end to the grid line nearest the pointer", () => {
    expect(dragPreview(dragOf("resize", { x: 124, y: 230 }), 7_680, view, SIXTEENTH)).toEqual({ resize: 240 });
  });

  it("tells where each dragged note would land, and nothing for a box or with no drag", () => {
    expect(dragEffect(dragOf("move", { x: 148, y: 190 }), 7_680, view, SIXTEENTH)).toEqual({
      landedNotes: [{ ...note, startTick: 1_440, pitch: 62 }],
    });
    expect(dragEffect(dragOf("box", { x: 148, y: 190 }), 7_680, view, SIXTEENTH)).toBeNull();
    expect(dragEffect(null, 7_680, view, SIXTEENTH)).toBeNull();
    expect(dragEffect(dragOf("move", { x: 148, y: 190 }), 7_680, null, SIXTEENTH)).toBeNull();
  });

  it("does nothing for a resize with no grabbed note, or a box", () => {
    expect(dragPreview({ ...dragOf("resize", { x: 124, y: 230 }), grabbed: undefined }, 7_680, view, SIXTEENTH)).toEqual({});
    expect(dragPreview(dragOf("box", { x: 300, y: 300 }), 7_680, view, SIXTEENTH)).toEqual({});
  });
});

describe("what a finished gesture does", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const a: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100 };
  const b: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 64, startTick: 3_840, durationTicks: 480, velocity: 100 };
  const project = { lengthTicks: 7_680, trackId: 1, notes: [a, b] };
  const refA = { clipId: 1, noteId: 1 };
  const refB = { clipId: 1, noteId: 2 };
  const gesture = (kind: Drag["kind"], origin: { x: number; y: number }, current: { x: number; y: number }, more: Partial<Drag> = {}): Drag => ({
    kind,
    origin,
    current,
    notes: [],
    additive: false,
    ...more,
  });

  it("counts a press and release less than 3 px apart as a click", () => {
    expect(isClick(gesture("box", { x: 10, y: 10 }, { x: 12, y: 12 }))).toBe(true);
    expect(isClick(gesture("box", { x: 10, y: 10 }, { x: 13, y: 10 }))).toBe(false);
  });

  it("picks a clicked note alone, even out of a larger selection", () => {
    const click = gesture("move", { x: 100, y: 230 }, { x: 101, y: 230 }, { notes: [a, b], grabbed: a });

    expect(gestureOutcome(click, project, [refA, refB], SIXTEENTH, view)).toEqual({ select: [refA] });
  });

  it("moves the dragged notes as one command", () => {
    const move = gesture("move", { x: 100, y: 230 }, { x: 148, y: 210 }, { notes: [a, b], grabbed: a });

    expect(gestureOutcome(move, project, [], SIXTEENTH, view)).toEqual({
      edit: { type: "moveNotes", notes: [refA, refB], deltaTicks: 480, deltaPitch: 1 },
    });
  });

  it("does nothing for a drag that moves or resizes by nothing", () => {
    const move = gesture("move", { x: 100, y: 230 }, { x: 105, y: 230 }, { notes: [a], grabbed: a });
    const resize = gesture("resize", { x: 140, y: 230 }, { x: 145, y: 230 }, { notes: [a], grabbed: a });

    expect(gestureOutcome(move, project, [], SIXTEENTH, view)).toBeNull();
    expect(gestureOutcome(resize, project, [], SIXTEENTH, view)).toBeNull();
  });

  it("resizes the dragged notes as one command", () => {
    const resize = gesture("resize", { x: 140, y: 230 }, { x: 164, y: 230 }, { notes: [a], grabbed: a });

    expect(gestureOutcome(resize, project, [], SIXTEENTH, view)).toEqual({ edit: { type: "resizeNotes", notes: [refA], deltaTicks: 240 } });
  });

  it("adds a note one grid step long at the step clicked on empty grid", () => {
    const click = gesture("box", { x: 50, y: 230 }, { x: 50, y: 230 });

    expect(gestureOutcome(click, project, [], SIXTEENTH, view)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 240, velocity: 100 },
    });
  });

  it("adds nothing for a shift-click on empty grid, or with no track to add to", () => {
    const click = gesture("box", { x: 50, y: 230 }, { x: 50, y: 230 });

    expect(gestureOutcome({ ...click, additive: true }, project, [], SIXTEENTH, view)).toBeNull();
    expect(gestureOutcome(click, { ...project, trackId: null }, [], SIXTEENTH, view)).toBeNull();
  });

  it("selects the notes a box touches", () => {
    const box = gesture("box", { x: 90, y: 220 }, { x: 200, y: 300 });

    expect(gestureOutcome(box, project, [refB], SIXTEENTH, view)).toEqual({ select: [refA] });
  });

  it("adds a shift-dragged box's notes to the selection, after the ones kept", () => {
    const box = gesture("box", { x: 90, y: 220 }, { x: 200, y: 300 }, { additive: true });

    expect(boxSelection(box, project.notes, [refA, refB], view)).toEqual([refB, refA]);
  });
});

describe("what a press does", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const a: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100 };
  const b: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 64, startTick: 3_840, durationTicks: 480, velocity: 100 };
  const project = { notes: [a, b] };
  const refA = { clipId: 1, noteId: 1 };
  const refB = { clipId: 1, noteId: 2 };
  const onBody = { x: 110, y: 230 };
  const onEnd = { x: 142, y: 230 };

  it("does nothing in a piano roll's gutter", () => {
    expect(pressOutcome({ x: -10, y: 230 }, false, project, [], view, null)).toEqual({ kind: "ignore" });
  });

  it("plays the pad whose name is pressed in the step grid's gutter, and nothing below the pads", () => {
    const pads = [{ pitch: 36 }, { pitch: 38 }];
    const grid: Viewport = { ...view, rows: padRows(pads), height: 120 };

    expect(pressOutcome({ x: -10, y: 30 }, false, project, [], grid, pads)).toEqual({ kind: "audition", pitch: 38 });
    expect(pressOutcome({ x: -10, y: 130 }, false, project, [], grid, pads)).toEqual({ kind: "ignore" });
  });

  it("starts a box on empty grid", () => {
    expect(pressOutcome({ x: 600, y: 400 }, false, project, [], view, null)).toEqual({ kind: "box" });
  });

  it("toggles a shift-pressed note in or out of the selection", () => {
    expect(pressOutcome(onBody, true, project, [refB], view, null)).toEqual({ kind: "toggle", selection: [refB, refA] });
    expect(toggled([refA, refB], a)).toEqual([refB]);
  });

  it("picks an unselected note and drags it alone", () => {
    expect(pressOutcome(onBody, false, project, [refB], view, null)).toEqual({ kind: "move", notes: [a], grabbed: a, select: [refA] });
  });

  it("drags the whole selection from a selected note, resizing from its end", () => {
    expect(pressOutcome(onEnd, false, project, [refB, refA], view, null)).toEqual({
      kind: "resize",
      notes: [a, b],
      grabbed: a,
      select: null,
    });
  });

  it("finds the selected notes in the project's order", () => {
    expect(selectedNotes([a, b], [refB, refA])).toEqual([a, b]);
  });
});

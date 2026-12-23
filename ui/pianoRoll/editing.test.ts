import { describe, expect, it } from "vitest";

import type { NoteView } from "../bridge";
import {
  boxSelection,
  copyOf,
  dragEffect,
  dragPreview,
  duplicateShift,
  gestureOutcome,
  heldAt,
  isClick,
  landed,
  louder,
  moveBounds,
  moveDelta,
  pasteAt,
  refOf,
  pressOutcome,
  selectedNotes,
  toggled,
  resizeDelta,
  type Drag,
} from "./editing";
import { clipOverBars, track } from "../testing/fakeBridge";
import { roomWithin } from "./clipRoom";
import { padRows, semitoneRows, type Viewport } from "./geometry";
import { snapDown } from "./snap";

const SIXTEENTH = 240;
const inTheProject = { lengthTicks: 7_680, tracks: [], notes: [] };

describe("snapping a click to the grid", () => {
  it("lands at the start of the grid step the click falls in", () => {
    expect(snapDown(1_000, SIXTEENTH)).toBe(960);
    expect(snapDown(959, SIXTEENTH)).toBe(720);
    expect(snapDown(0, SIXTEENTH)).toBe(0);
  });
});

describe("dragging notes to move them", () => {
  const selected = [
    { pitch: 60, startTick: 960, durationTicks: 240 },
    { pitch: 64, startTick: 1_920, durationTicks: 240 },
  ];
  const bounds = { room: roomWithin(selected, { startTick: 0, endTick: 7_680 }), rows: semitoneRows({ lowPitch: 48, highPitch: 71 }) };

  it("moves by whole grid steps and whole semitones", () => {
    const from = { tick: 1_000, row: 60 };
    const to = { tick: 1_350, row: 62 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 240, deltaPlaces: 2 });
  });

  it("stops at the edges of the view so no note leaves it", () => {
    const from = { tick: 1_000, row: 60 };
    const to = { tick: -5_000, row: 90 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: -960, deltaPlaces: 7 });
  });

  it("keeps every note starting inside the view when dragged far right and down", () => {
    const from = { tick: 1_000, row: 60 };
    const to = { tick: 20_000, row: 0 };

    expect(moveDelta(selected, from, to, SIXTEENTH, bounds)).toEqual({ deltaTicks: 5_520, deltaPlaces: -12 });
  });
});

describe("dragging hits between rows while only some pads' rows show", () => {
  const KICK_PAD = 36;
  const RIM_PAD = 37;
  const SNARE_PAD = 38;
  const CLAP_PAD = 39;
  const LOW_TOM_PAD = 45;
  const HAT_PAD = 42;
  const kit = [KICK_PAD, RIM_PAD, SNARE_PAD, CLAP_PAD, LOW_TOM_PAD, HAT_PAD].map((pitch) => ({ pitch }));
  const rows = padRows([{ pitch: KICK_PAD }, { pitch: SNARE_PAD }, { pitch: HAT_PAD }], kit);
  const hit = (pitch: number) => ({ pitch, startTick: 0, durationTicks: 240 });
  const boundsOf = (hits: ReturnType<typeof hit>[]) => ({ room: roomWithin(hits, { startTick: 0, endTick: 7_680 }), rows });
  const KICK_ROW = 0;
  const SNARE_ROW = 1;
  const HAT_ROW = 2;
  const dragged = (hits: ReturnType<typeof hit>[], fromRow: number, toRow: number) =>
    moveDelta(hits, { tick: 0, row: fromRow }, { tick: 0, row: toRow }, SIXTEENTH, boundsOf(hits));

  it("a kick dragged up one row lands on the snare, two pads along the kit, past the hidden rim", () => {
    const move = dragged([hit(KICK_PAD)], KICK_ROW, SNARE_ROW);

    expect(move).toEqual({ deltaTicks: 0, deltaPlaces: 2 });
    expect(landed(hit(KICK_PAD), { move }, rows).pitch).toBe(SNARE_PAD);
  });

  it("a kick dragged to the top row lands on the closed hat, five pads along", () => {
    const move = dragged([hit(KICK_PAD)], KICK_ROW, HAT_ROW);

    expect(move.deltaPlaces).toBe(5);
    expect(landed(hit(KICK_PAD), { move }, rows).pitch).toBe(HAT_PAD);
  });

  it("a hat dragged down a row lands on the snare", () => {
    const move = dragged([hit(HAT_PAD)], HAT_ROW, SNARE_ROW);

    expect(landed(hit(HAT_PAD), { move }, rows).pitch).toBe(SNARE_PAD);
  });

  it("hits dragged together keep their distance along the kit, as with every row showing: one may land on a pad whose row was hidden", () => {
    const both = [hit(KICK_PAD), hit(SNARE_PAD)];
    const move = dragged(both, KICK_ROW, SNARE_ROW);

    expect(both.map((each) => landed(each, { move }, rows).pitch)).toEqual([SNARE_PAD, LOW_TOM_PAD]);
  });

  it("stops where the highest hit would leave the kit", () => {
    const both = [hit(KICK_PAD), hit(LOW_TOM_PAD)];

    expect(dragged(both, KICK_ROW, HAT_ROW).deltaPlaces).toBe(1);
  });

  it("a pointer dragged past the top row counts as on the top row", () => {
    expect(dragged([hit(KICK_PAD)], KICK_ROW, 9).deltaPlaces).toBe(5);
    expect(dragged([hit(HAT_PAD)], HAT_ROW, -4).deltaPlaces).toBe(-5);
  });

  it("with every row showing, a row is a pad along the kit", () => {
    const every = padRows(kit);
    const move = moveDelta([hit(KICK_PAD)], { tick: 0, row: 0 }, { tick: 0, row: 3 }, SIXTEENTH, { room: roomWithin([hit(KICK_PAD)], { startTick: 0, endTick: 7_680 }), rows: every });

    expect(move.deltaPlaces).toBe(3);
    expect(landed(hit(KICK_PAD), { move }, every).pitch).toBe(CLAP_PAD);
  });
});

describe("dragging a note's end to resize", () => {
  const eighth = { pitch: 60, startTick: 0, durationTicks: 480 };
  const quarter = { pitch: 64, startTick: 960, durationTicks: 960 };
  const offGrid = { pitch: 60, startTick: 480, durationTicks: 420 };

  it("changes every selected length by the same whole grid steps when the grabbed end is on the grid", () => {
    expect(resizeDelta([eighth, quarter], eighth, 480, 980, SIXTEENTH)).toBe(480);
    expect(resizeDelta([eighth, quarter], eighth, 480, 380, SIXTEENTH)).toBe(0);
  });

  it("snaps the grabbed note's end to the grid line nearest the pointer", () => {
    expect(resizeDelta([offGrid], offGrid, 900, 700, SIXTEENTH)).toBe(-180);
    expect(resizeDelta([offGrid], offGrid, 900, 1_100, SIXTEENTH)).toBe(300);
    expect(resizeDelta([offGrid], offGrid, 890, 690, SIXTEENTH)).toBe(-180);
  });

  it("stops shrinking when the shortest note is one grid step long", () => {
    expect(resizeDelta([eighth, quarter], quarter, 1_920, -2_000, SIXTEENTH)).toBe(-240);
    expect(resizeDelta([offGrid], offGrid, 900, -2_000, SIXTEENTH)).toBe(-180);
  });

  it("stops at the last grid line that leaves a note starting off the grid a full step", () => {
    const lateStart = { pitch: 60, startTick: 230, durationTicks: 420 };

    expect(resizeDelta([lateStart], lateStart, 650, -2_000, SIXTEENTH)).toBe(-170);
  });

  it("never changes a length against the drag's direction", () => {
    const short = { pitch: 60, startTick: 0, durationTicks: 100 };
    expect(resizeDelta([short], short, 100, -500, SIXTEENTH)).toBe(0);
    expect(resizeDelta([offGrid], offGrid, 900, 850, SIXTEENTH)).toBe(0);
    expect(resizeDelta([offGrid], offGrid, 900, 920, SIXTEENTH)).toBe(60);
  });
});

describe("where a duplicate goes", () => {
  const note = (startTick: number, durationTicks: number) => ({ pitch: 60, startTick, durationTicks });

  it("starts where the selection ends when that is on the grid", () => {
    expect(duplicateShift([note(0, 960), note(960, 480)], SIXTEENTH)).toBe(1_440);
  });

  it("measures from the first start to the last end, whatever the order", () => {
    expect(duplicateShift([note(1_920, 240), note(960, 240)], SIXTEENTH)).toBe(1_200);
  });

  it("rounds the distance up to whole grid steps, so notes off the grid keep their feel", () => {
    expect(duplicateShift([note(100, 860)], SIXTEENTH)).toBe(960);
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
  it("is not made louder by asking for quieter, as a velocity 0 from a file below the keys' floor of 1", () => {
    expect(louder([{ velocity: 0 }], -10)).toEqual([0]);
    expect(louder([{ velocity: 0 }], 10)).toEqual([10]);
  });
});

describe("a selection of a million notes", () => {
  const notes = Array.from({ length: 1_000_000 }, (_, i) => ({ pitch: 60 + (i % 2), startTick: 960 + (i % 960), durationTicks: 240, velocity: 100 }));
  const bounds = { room: roomWithin(notes, { startTick: 0, endTick: 7_680 }), rows: semitoneRows({ lowPitch: 48, highPitch: 71 }) };

  it("is moved, resized, duplicated and copied like any other", () => {
    expect(moveDelta(notes, { tick: 0, row: 0 }, { tick: -9_600, row: 0 }, 240, bounds).deltaTicks).toBe(-960);
    expect(resizeDelta(notes, notes[0], 1_200, 1_440, 240)).toBe(240);
    expect(duplicateShift(notes, 240)).toBe(1_200);
    expect(copyOf(notes, 240)[0].offsetTicks).toBe(0);
  });
});

describe("what a drag in progress would do", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const note: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100, lyric: "" };
  const dragOf = (kind: Drag["kind"], current: { x: number; y: number }): Drag => ({
    kind,
    origin: { x: 100, y: 230 },
    current,
    notes: [note],
    grabbed: note,
    additive: false,
    clicks: 1,
  });

  it("may move notes anywhere in the project, within the rows shown, when the project lists no clip for them", () => {
    expect(moveBounds([note], inTheProject, view)).toEqual({ room: { back: -960, ahead: 7_680 - 1 - 960 }, rows: view.rows });
  });

  it("moves by the grid steps and rows the pointer has travelled", () => {
    expect(dragPreview(dragOf("move", { x: 148, y: 190 }), inTheProject, view, SIXTEENTH)).toEqual({
      move: { deltaTicks: 480, deltaPlaces: 2 },
    });
  });

  it("resizes the grabbed note's end to the grid line nearest the pointer", () => {
    expect(dragPreview(dragOf("resize", { x: 124, y: 230 }), inTheProject, view, SIXTEENTH)).toEqual({ resize: 240 });
  });

  it("tells where each dragged note would land, and nothing for a box or with no drag", () => {
    expect(dragEffect(dragOf("move", { x: 148, y: 190 }), inTheProject, view, SIXTEENTH)).toEqual({
      landedNotes: [{ ...note, startTick: 1_440, pitch: 62 }],
      heldAt: null,
    });
    expect(dragEffect(dragOf("box", { x: 148, y: 190 }), inTheProject, view, SIXTEENTH)).toBeNull();
    expect(dragEffect(null, inTheProject, view, SIXTEENTH)).toBeNull();
    expect(dragEffect(dragOf("move", { x: 148, y: 190 }), inTheProject, null, SIXTEENTH)).toBeNull();
  });

  it("does nothing for a resize with no grabbed note, or a box", () => {
    expect(dragPreview({ ...dragOf("resize", { x: 124, y: 230 }), grabbed: undefined }, inTheProject, view, SIXTEENTH)).toEqual({});
    expect(dragPreview(dragOf("box", { x: 300, y: 300 }), inTheProject, view, SIXTEENTH)).toEqual({});
  });
});

describe("a drag of notes in a 4-bar clip of an 8-bar project", () => {
  const BAR = 3_840;
  const verse = clipOverBars(1, "Verse", 1, 4, BAR);
  const eightBars = { lengthTicks: 8 * BAR, tracks: [track(1, "Synth", { clips: [verse] })], notes: [] };
  const wholeProjectInView: Viewport = { startTick: 0, endTick: 8 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const atBar4: NoteView = { clipId: verse.id, noteId: 1, trackId: 1, pitch: 60, startTick: 3 * BAR, durationTicks: 240, velocity: 100, lyric: "" };
  const farIntoBar8 = { x: 700, y: 230 };
  const dragged = (to: { x: number; y: number }): Drag => ({
    kind: "move",
    origin: { x: 290, y: 230 },
    current: to,
    notes: [atBar4],
    grabbed: atBar4,
    additive: false,
    clicks: 1,
  });

  it("shows the notes landing no later than the last step of the clip, where the core will take them", () => {
    const lastSixteenthOfTheVerse = 4 * BAR - SIXTEENTH;

    expect(dragEffect(dragged(farIntoBar8), eightBars, wholeProjectInView, SIXTEENTH)).toEqual({
      landedNotes: [{ ...atBar4, startTick: lastSixteenthOfTheVerse }],
      heldAt: { clip: verse, side: "end" },
    });
  });

  it("is held at the clip's end only once the pointer asks for more than its last step", () => {
    const toTheLastStep = { x: 380, y: 230 };
    const aStepPastIt = { x: 390, y: 230 };

    expect(heldAt(dragged(toTheLastStep), eightBars, wholeProjectInView, SIXTEENTH)).toBeNull();
    expect(heldAt(dragged(aStepPastIt), eightBars, wholeProjectInView, SIXTEENTH)).toEqual({ clip: verse, side: "end" });
  });

  it("is held at the clip's start when dragged before it", () => {
    const beforeTheProject = { x: -50, y: 230 };

    expect(heldAt(dragged(beforeTheProject), eightBars, wholeProjectInView, SIXTEENTH)).toEqual({ clip: verse, side: "start" });
  });

  it("is held by no edge for a drag that stays inside, a resize or a box", () => {
    const insideBar4 = { x: 330, y: 200 };

    expect(heldAt(dragged(insideBar4), eightBars, wholeProjectInView, SIXTEENTH)).toBeNull();
    expect(heldAt({ ...dragged(farIntoBar8), kind: "resize" }, eightBars, wholeProjectInView, SIXTEENTH)).toBeNull();
    expect(heldAt({ ...dragged(farIntoBar8), kind: "box" }, eightBars, wholeProjectInView, SIXTEENTH)).toBeNull();
  });

  it("is held at the edge of the note with the least room that way, for notes in two clips", () => {
    const chorus = clipOverBars(2, "Chorus", 5, 2, BAR);
    const twoClips = { ...eightBars, tracks: [track(1, "Synth", { clips: [verse, chorus] })] };
    const atTheChorusStart: NoteView = { ...atBar4, clipId: chorus.id, noteId: 2, startTick: 4 * BAR };
    const both = (to: { x: number; y: number }): Drag => ({ ...dragged(to), notes: [atBar4, atTheChorusStart] });

    expect(heldAt(both(farIntoBar8), twoClips, wholeProjectInView, SIXTEENTH)).toEqual({ clip: verse, side: "end" });
    expect(heldAt(both({ x: 200, y: 230 }), twoClips, wholeProjectInView, SIXTEENTH)).toEqual({ clip: chorus, side: "start" });
  });

  it("is held by no clip edge for notes whose clip the project does not list, which only the project bounds", () => {
    const unlisted = { ...atBar4, clipId: 99 };

    expect(heldAt({ ...dragged({ x: 900, y: 230 }), notes: [unlisted] }, eightBars, wholeProjectInView, SIXTEENTH)).toBeNull();
  });

  it("moves them there and no further when let go", () => {
    const outcome = gestureOutcome(dragged(farIntoBar8), { ...eightBars, trackId: 1, notes: [atBar4] }, [], wholeProjectInView, SIXTEENTH);

    expect(outcome).toEqual({ edit: { type: "moveNotes", notes: [refOf(atBar4)], deltaTicks: BAR - SIXTEENTH, deltaPitch: 0 } });
  });
});

describe("what a finished gesture does", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const a: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100, lyric: "" };
  const b: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 64, startTick: 3_840, durationTicks: 480, velocity: 100, lyric: "" };
  const project = { ...inTheProject, trackId: 1, notes: [a, b] };
  const refA = { clipId: 1, noteId: 1 };
  const refB = { clipId: 1, noteId: 2 };
  const gesture = (kind: Drag["kind"], origin: { x: number; y: number }, current: { x: number; y: number }, more: Partial<Drag> = {}): Drag => ({
    kind,
    origin,
    current,
    notes: [],
    additive: false,
    clicks: 1,
    ...more,
  });

  it("counts a press and release less than 3 px apart as a click", () => {
    expect(isClick(gesture("box", { x: 10, y: 10 }, { x: 12, y: 12 }))).toBe(true);
    expect(isClick(gesture("box", { x: 10, y: 10 }, { x: 13, y: 10 }))).toBe(false);
  });

  it("picks a clicked note alone, even out of a larger selection", () => {
    const click = gesture("move", { x: 100, y: 230 }, { x: 101, y: 230 }, { notes: [a, b], grabbed: a });

    expect(gestureOutcome(click, project, [refA, refB], view, SIXTEENTH)).toEqual({ select: [refA] });
  });

  it("moves the dragged notes as one command", () => {
    const move = gesture("move", { x: 100, y: 230 }, { x: 148, y: 210 }, { notes: [a, b], grabbed: a });

    expect(gestureOutcome(move, project, [], view, SIXTEENTH)).toEqual({
      edit: { type: "moveNotes", notes: [refA, refB], deltaTicks: 480, deltaPitch: 1 },
    });
  });

  it("does nothing for a drag that moves or resizes by nothing", () => {
    const move = gesture("move", { x: 100, y: 230 }, { x: 105, y: 230 }, { notes: [a], grabbed: a });
    const resize = gesture("resize", { x: 140, y: 230 }, { x: 145, y: 230 }, { notes: [a], grabbed: a });

    expect(gestureOutcome(move, project, [], view, SIXTEENTH)).toBeNull();
    expect(gestureOutcome(resize, project, [], view, SIXTEENTH)).toBeNull();
  });

  it("resizes the dragged notes as one command", () => {
    const resize = gesture("resize", { x: 140, y: 230 }, { x: 164, y: 230 }, { notes: [a], grabbed: a });

    expect(gestureOutcome(resize, project, [], view, SIXTEENTH)).toEqual({ edit: { type: "resizeNotes", notes: [refA], deltaTicks: 240 } });
  });

  it("lets go of the selection for a single click on empty grid, and adds nothing", () => {
    const click = gesture("box", { x: 50, y: 230 }, { x: 51, y: 230 }, { clicks: 1 });

    expect(gestureOutcome(click, project, [refA, refB], view, SIXTEENTH)).toEqual({ select: [] });
  });

  it("adds a note one grid step long at the step double-clicked on empty grid", () => {
    const doubleClick = gesture("box", { x: 50, y: 230 }, { x: 50, y: 230 }, { clicks: 2 });

    expect(gestureOutcome(doubleClick, project, [], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 240, velocity: 100 },
    });
  });

  it("adds nothing for a shift-click or shift-double-click on empty grid, or with no track to add to", () => {
    const doubleClick = gesture("box", { x: 50, y: 230 }, { x: 50, y: 230 }, { clicks: 2 });

    expect(gestureOutcome({ ...doubleClick, additive: true }, project, [refA], view, SIXTEENTH)).toBeNull();
    expect(gestureOutcome({ ...doubleClick, additive: true, clicks: 1 }, project, [refA], view, SIXTEENTH)).toBeNull();
    expect(gestureOutcome(doubleClick, { ...project, trackId: null }, [], view, SIXTEENTH)).toBeNull();
  });

  describe("on a step grid of eighths", () => {
    const EIGHTH = 2 * SIXTEENTH;
    const [KICK, SNARE] = [36, 38];
    const steps: Viewport = { ...view, rows: padRows([{ pitch: KICK }, { pitch: SNARE }]), height: 40 };
    const hit = (pitch: number, startTick: number): NoteView => ({ clipId: 1, noteId: startTick + pitch, trackId: 1, pitch, startTick, durationTicks: SIXTEENTH, velocity: 100, lyric: "" });
    const onSnareJustPastTheSixteenthAt480 = gesture("box", { x: 80, y: 10 }, { x: 80, y: 10 }, { clicks: 2 });

    it("adds nothing with a double-click whose eighth starts where that pad already has a hit", () => {
      const withSnareAt480 = { ...project, notes: [hit(SNARE, 480)] };

      expect(gestureOutcome(onSnareJustPastTheSixteenthAt480, withSnareAt480, [], steps, EIGHTH)).toBeNull();
    });

    it("still adds when that pad's hit in the eighth starts later, or the hit on that moment is another pad's", () => {
      const notOnThisPadsMoment = { ...project, notes: [hit(SNARE, 720), hit(KICK, 480)] };

      expect(gestureOutcome(onSnareJustPastTheSixteenthAt480, notOnThisPadsMoment, [], steps, EIGHTH)).toEqual({
        edit: { type: "addNote", trackId: 1, pitch: SNARE, startTick: 480, durationTicks: EIGHTH, velocity: 100 },
      });
    });

    const pencilClickJustPastTheSnareAt480 = gesture("draw", { x: 80, y: 10 }, { x: 80, y: 10 });
    const pencilDragFromJustPastTheSnareAt480 = gesture("draw", { x: 80, y: 10 }, { x: 160, y: 10 });

    it("draws nothing with the pencil, clicked or dragged, from inside an eighth that starts where that pad already has a hit", () => {
      const withSnareAt480 = { ...project, notes: [hit(SNARE, 480)] };

      expect(gestureOutcome(pencilClickJustPastTheSnareAt480, withSnareAt480, [], steps, EIGHTH)).toBeNull();
      expect(gestureOutcome(pencilDragFromJustPastTheSnareAt480, withSnareAt480, [], steps, EIGHTH)).toBeNull();
    });

    it("shows no hit being drawn while the pencil presses or drags from inside such an eighth", () => {
      const withSnareAt480 = { ...project, notes: [hit(SNARE, 480)] };

      expect(dragPreview(pencilDragFromJustPastTheSnareAt480, withSnareAt480, steps, EIGHTH)).toEqual({ draw: null });
      expect(dragPreview(pencilClickJustPastTheSnareAt480, withSnareAt480, steps, EIGHTH)).toEqual({ draw: null });
    });

    it("still draws with the pencil when that pad's hit in the eighth starts later, or the hit on that moment is another pad's", () => {
      const notOnThisPadsMoment = { ...project, notes: [hit(SNARE, 720), hit(KICK, 480)] };

      expect(gestureOutcome(pencilClickJustPastTheSnareAt480, notOnThisPadsMoment, [], steps, EIGHTH)).toEqual({
        edit: { type: "addNote", trackId: 1, pitch: SNARE, startTick: 480, durationTicks: EIGHTH, velocity: 100 },
      });
    });
  });

  it("still adds a note on a piano roll where a note of that pitch starts on the same moment", () => {
    const QUARTER = 4 * SIXTEENTH;
    const justPastNoteAOnItsQuarter = gesture("box", { x: 150, y: 230 }, { x: 150, y: 230 }, { clicks: 2 });

    expect(gestureOutcome(justPastNoteAOnItsQuarter, project, [], view, QUARTER)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: a.pitch, startTick: a.startTick, durationTicks: QUARTER, velocity: 100 },
    });
  });

  it("still draws a note with the pencil on a piano roll where a note of that pitch starts on the same moment", () => {
    const QUARTER = 4 * SIXTEENTH;
    const pencilJustPastNoteAOnItsQuarter = gesture("draw", { x: 150, y: 230 }, { x: 150, y: 230 });

    expect(gestureOutcome(pencilJustPastNoteAOnItsQuarter, project, [], view, QUARTER)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: a.pitch, startTick: a.startTick, durationTicks: QUARTER, velocity: 100 },
    });
  });

  it("selects a double-clicked note and changes nothing", () => {
    const doubleClick = gesture("move", { x: 100, y: 230 }, { x: 100, y: 230 }, { notes: [a], grabbed: a, clicks: 2 });

    expect(gestureOutcome(doubleClick, project, [refA], view, SIXTEENTH)).toEqual({ select: [refA] });
  });

  it("selects the notes a box touches", () => {
    const box = gesture("box", { x: 90, y: 220 }, { x: 200, y: 300 });

    expect(gestureOutcome(box, project, [refB], view, SIXTEENTH)).toEqual({ select: [refA] });
  });

  it("draws a note one grid step long at the snapped cell for a pencil click", () => {
    const click = gesture("draw", { x: 50, y: 230 }, { x: 51, y: 230 });

    expect(gestureOutcome(click, project, [refA], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 240, velocity: 100 },
    });
  });

  it("draws a pencil drag's note from the snapped start to the grid line nearest where it is let go, on the row pressed", () => {
    const draw = gesture("draw", { x: 50, y: 230 }, { x: 115, y: 150 });
    const shortOfALine = gesture("draw", { x: 50, y: 230 }, { x: 107, y: 230 });

    expect(gestureOutcome(draw, project, [], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 720, velocity: 100 },
    });
    expect(gestureOutcome(shortOfALine, project, [], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 480, velocity: 100 },
    });
  });

  it("draws one step for a pencil drag to the left", () => {
    const draw = gesture("draw", { x: 50, y: 230 }, { x: 10, y: 230 });

    expect(gestureOutcome(draw, project, [], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 480, durationTicks: 240, velocity: 100 },
    });
  });

  it("stops a pencil drag's note at the project's end", () => {
    const draw = gesture("draw", { x: 300, y: 230 }, { x: 500, y: 230 });

    expect(gestureOutcome(draw, { ...project, lengthTicks: 3_840 }, [], view, SIXTEENTH)).toEqual({
      edit: { type: "addNote", trackId: 1, pitch: 60, startTick: 2_880, durationTicks: 960, velocity: 100 },
    });
  });

  it("draws nothing past the project's end, or with no track to draw on", () => {
    const pastTheEnd = gesture("draw", { x: 400, y: 230 }, { x: 450, y: 230 });
    const click = gesture("draw", { x: 50, y: 230 }, { x: 50, y: 230 });

    expect(gestureOutcome(pastTheEnd, { ...project, lengthTicks: 3_840 }, [], view, SIXTEENTH)).toBeNull();
    expect(gestureOutcome(click, { ...project, trackId: null }, [], view, SIXTEENTH)).toBeNull();
  });

  it("shows the note being drawn while the pencil drags, and moves no selected notes", () => {
    const draw = gesture("draw", { x: 50, y: 230 }, { x: 115, y: 230 });

    expect(dragPreview(draw, inTheProject, view, SIXTEENTH)).toEqual({ draw: { pitch: 60, startTick: 480, durationTicks: 720 } });
    expect(dragEffect(draw, inTheProject, view, SIXTEENTH)).toBeNull();
  });

  it("adds a shift-dragged box's notes to the selection, after the ones kept", () => {
    const box = gesture("box", { x: 90, y: 220 }, { x: 200, y: 300 }, { additive: true });

    expect(boxSelection(box, project.notes, [refA, refB], view)).toEqual([refB, refA]);
  });
});

describe("what a press does", () => {
  const view: Viewport = { startTick: 0, endTick: 7_680, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
  const a: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 960, durationTicks: 480, velocity: 100, lyric: "" };
  const b: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 64, startTick: 3_840, durationTicks: 480, velocity: 100, lyric: "" };
  const project = { notes: [a, b] };
  const refA = { clipId: 1, noteId: 1 };
  const refB = { clipId: 1, noteId: 2 };
  const onBody = { x: 110, y: 230 };
  const onEnd = { x: 142, y: 230 };

  it("does nothing in a piano roll's gutter", () => {
    expect(pressOutcome({ x: -10, y: 230 }, { shift: false, pencil: false }, project, [], view, null)).toEqual({ kind: "ignore" });
  });

  it("plays the pad whose name is pressed in the step grid's gutter, and nothing below the pads", () => {
    const pads = [{ pitch: 36 }, { pitch: 38 }];
    const grid: Viewport = { ...view, rows: padRows(pads), height: 120 };

    expect(pressOutcome({ x: -10, y: 30 }, { shift: false, pencil: false }, project, [], grid, pads)).toEqual({ kind: "audition", pitch: 38 });
    expect(pressOutcome({ x: -10, y: 130 }, { shift: false, pencil: false }, project, [], grid, pads)).toEqual({ kind: "ignore" });
  });

  it("starts a box on empty grid", () => {
    expect(pressOutcome({ x: 600, y: 400 }, { shift: false, pencil: false }, project, [], view, null)).toEqual({ kind: "box" });
  });

  it("draws on empty grid with the pencil on, with or without Shift", () => {
    expect(pressOutcome({ x: 600, y: 400 }, { shift: false, pencil: true }, project, [], view, null)).toEqual({ kind: "draw" });
    expect(pressOutcome({ x: 600, y: 400 }, { shift: true, pencil: true }, project, [refA], view, null)).toEqual({ kind: "draw" });
  });

  it("does with the pencil on what it does without it, on a note or in the gutter", () => {
    const pads = [{ pitch: 36 }, { pitch: 38 }];
    const grid: Viewport = { ...view, rows: padRows(pads), height: 120 };
    const presses: [Parameters<typeof pressOutcome>[0], boolean, Viewport, typeof pads | null][] = [
      [onBody, false, view, null],
      [onEnd, false, view, null],
      [onBody, true, view, null],
      [{ x: -10, y: 230 }, false, view, null],
      [{ x: -10, y: 30 }, false, grid, pads],
    ];

    for (const [point, shift, vp, padsShown] of presses) {
      expect(pressOutcome(point, { shift, pencil: true }, project, [refB], vp, padsShown)).toEqual(
        pressOutcome(point, { shift, pencil: false }, project, [refB], vp, padsShown),
      );
    }
  });

  it("toggles a shift-pressed note in or out of the selection", () => {
    expect(pressOutcome(onBody, { shift: true, pencil: false }, project, [refB], view, null)).toEqual({ kind: "toggle", selection: [refB, refA] });
    expect(toggled([refA, refB], a)).toEqual([refB]);
  });

  it("picks an unselected note and drags it alone", () => {
    expect(pressOutcome(onBody, { shift: false, pencil: false }, project, [refB], view, null)).toEqual({ kind: "move", notes: [a], grabbed: a, select: [refA] });
  });

  it("drags the whole selection from a selected note, resizing from its end", () => {
    expect(pressOutcome(onEnd, { shift: false, pencil: false }, project, [refB, refA], view, null)).toEqual({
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

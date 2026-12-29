import { describe, expect, it } from "vitest";

import { noteKeys, type NoteView } from "../bridge";
import { velocityAlpha } from "./rollPicture";
import { NO_STROKE, barTop, heldIn, lanePaths, spotsOf, stroked, strokeSent, velocityAtY, velocityBars, withStroke } from "./velocityStrokes";

const HEIGHT = 127;
const axis = { startTick: 0, endTick: 1_000, width: 1_000 };
const note = (noteId: number, startTick: number, velocity = 100, pitch = 60): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch, startTick, durationTicks: 100, velocity, lyric: "" });
const ref = ({ clipId, noteId }: NoteView) => ({ clipId, noteId });
const at = (x: number, velocity: number) => ({ x, y: HEIGHT - (velocity - 1) * (HEIGHT / 126) });

const lone = note(1, 100, 90);
const chordLow = note(2, 500, 80, 60);
const chordMid = note(3, 500, 70, 64);
const chordHigh = note(4, 500, 60, 67);
const later = note(5, 800, 50);
const notes = [lone, chordLow, chordMid, chordHigh, later];
const spots = spotsOf(notes);

const chosen = (selection: NoteView[]) => noteKeys(selection.map(ref));
const strokeOver = (selection: NoteView[], from: { x: number; y: number }, to = from, before = NO_STROKE) => stroked(before, spots, chosen(selection), from, to, axis, HEIGHT);

describe("the velocity lane's rules", () => {
  it("puts notes that start together in one spot, in time order", () => {
    expect(spotsOf([later, chordMid, lone, chordLow]).map((spot) => [spot.tick, spot.notes.map((each) => each.noteId)])).toEqual([
      [100, [1]],
      [500, [3, 2]],
      [800, [5]],
    ]);
  });

  it("holds a chord's selected notes, or the whole chord when none of it is selected", () => {
    const chord = spots[1];
    expect(heldIn(chord, chosen([chordMid]))).toEqual([chordMid]);
    expect(heldIn(chord, chosen([lone]))).toEqual([chordLow, chordMid, chordHigh]);
    expect(heldIn(chord, chosen([]))).toEqual([chordLow, chordMid, chordHigh]);
  });

  it("reads 1 at the floor and 127 at the top, and keeps within them", () => {
    expect(velocityAtY(HEIGHT, HEIGHT)).toBe(1);
    expect(velocityAtY(0, HEIGHT)).toBe(127);
    expect(velocityAtY(HEIGHT / 2, HEIGHT)).toBe(64);
    expect(velocityAtY(-40, HEIGHT)).toBe(127);
    expect(velocityAtY(HEIGHT + 40, HEIGHT)).toBe(1);
    expect(barTop(127, HEIGHT)).toBe(0);
    expect(barTop(1, HEIGHT)).toBe(HEIGHT);
  });

  it("sets the bar pressed to the height pressed", () => {
    expect(strokeSent(notes, strokeOver([], at(102, 30)))).toEqual([{ ...ref(lone), velocity: 30 }]);
  });

  it("sets nothing when pressed far from any bar", () => {
    expect(strokeSent(notes, strokeOver([], at(300, 30)))).toBeNull();
  });

  it("sets a whole chord with none of it selected, and only the selected notes of it otherwise", () => {
    expect(strokeSent(notes, strokeOver([], at(500, 110)))).toEqual([chordLow, chordMid, chordHigh].map((each) => ({ ...ref(each), velocity: 110 })));
    expect(strokeSent(notes, strokeOver([chordHigh, lone], at(500, 110)))).toEqual([{ ...ref(chordHigh), velocity: 110 }]);
  });

  it("sets every spot a sweep crosses to the height it crossed it at, however fast", () => {
    const swept = strokeOver([], at(0, 1), at(1_000, 127));

    expect(strokeSent(notes, swept)).toEqual([
      { ...ref(lone), velocity: velocityAtY(at(0, 1).y + (at(1_000, 127).y - at(0, 1).y) * 0.1, HEIGHT) },
      ...[chordLow, chordMid, chordHigh].map((each) => ({ ...ref(each), velocity: 64 })),
      { ...ref(later), velocity: velocityAtY(at(0, 1).y + (at(1_000, 127).y - at(0, 1).y) * 0.8, HEIGHT) },
    ]);
  });

  it("lets the pointer's last pass over a note win", () => {
    const there = strokeOver([], at(90, 20), at(110, 20));
    const back = strokeOver([], at(110, 20), at(90, 120), there);

    expect(strokeSent(notes, back)).toEqual([{ ...ref(lone), velocity: velocityAtY(at(90, 120).y + (at(110, 20).y - at(90, 120).y) * 0.5, HEIGHT) }]);
  });

  it("sets nothing past the ends of the view, where no bar is drawn", () => {
    const scrolled = { startTick: 400, endTick: 900, width: 1_000 };
    const dragged = stroked(NO_STROKE, spots, chosen([]), { x: 210, y: 0 }, { x: -900, y: 0 }, scrolled, HEIGHT);
    const pastTheEnd = stroked(NO_STROKE, spots, chosen([]), { x: 790, y: 0 }, { x: 1_400, y: 0 }, { startTick: 400, endTick: 750, width: 1_000 }, HEIGHT);

    expect(strokeSent(notes, dragged)?.map((each) => each.noteId)).toEqual([2, 3, 4]);
    expect(strokeSent(notes, pastTheEnd)).toBeNull();
  });

  it("sends nothing when the stroke leaves every velocity as it was", () => {
    expect(strokeSent(notes, strokeOver([], at(100, 90)))).toBeNull();
  });

  it("draws a bar for every note at its start, the stroke's values over the notes'", () => {
    const stroke = strokeOver([], at(800, 20));
    const bars = velocityBars(notes, [ref(chordMid)], stroke, axis, HEIGHT);

    expect(bars.map(({ noteId, x, velocity, chosen }) => [noteId, x, velocity, chosen])).toEqual([
      [1, 100, 90, false],
      [2, 500, 80, false],
      [3, 500, 70, true],
      [4, 500, 60, false],
      [5, 800, 20, false],
    ]);
    expect(bars[0].top).toBe(barTop(90, HEIGHT));
  });

  it("leaves out bars scrolled out of view", () => {
    const scrolled = { startTick: 400, endTick: 900, width: 1_000 };

    expect(velocityBars(notes, [], NO_STROKE, scrolled, HEIGHT).map((bar) => [bar.noteId, bar.x])).toEqual([
      [2, 200],
      [3, 200],
      [4, 200],
      [5, 800],
    ]);
  });
});

describe("the velocity lane's drawing", () => {
  it("draws the bars as a stem from the floor and a flat cap at the velocity, the chosen ones apart", () => {
    const bars = velocityBars([lone, chordMid], [ref(chordMid)], NO_STROKE, axis, HEIGHT);

    expect(lanePaths(bars, HEIGHT)).toEqual([
      { chosen: false, strength: 1, stems: `M100 ${HEIGHT}V${barTop(90, HEIGHT)}`, caps: `M96.5 ${barTop(90, HEIGHT) - 1.5}h7v3h-7z` },
      { chosen: true, strength: 1, stems: `M500 ${HEIGHT}V${barTop(70, HEIGHT)}`, caps: `M496.5 ${barTop(70, HEIGHT) - 1.5}h7v3h-7z` },
    ]);
  });

  it("groups the bars by how strong they are drawn, quietest first, the chosen ones after the rest", () => {
    const bars = velocityBars([lone, chordLow, chordMid, chordHigh, later], [ref(chordMid)], NO_STROKE, axis, HEIGHT);

    expect(lanePaths(bars, HEIGHT, velocityAlpha).map(({ chosen, strength }) => ({ chosen, strength }))).toEqual([
      { chosen: false, strength: velocityAlpha(50) },
      { chosen: false, strength: velocityAlpha(60) },
      { chosen: false, strength: velocityAlpha(80) },
      { chosen: false, strength: velocityAlpha(90) },
      { chosen: true, strength: velocityAlpha(70) },
    ]);
  });

  it("puts bars of one velocity in one group, and draws all bars solid when not given their strength", () => {
    const twin = note(6, 300, 90);
    const bars = velocityBars([lone, twin, later], [], NO_STROKE, axis, HEIGHT);

    expect(lanePaths(bars, HEIGHT, velocityAlpha).map((group) => group.stems.split("M").length - 1)).toEqual([1, 2]);
    expect(lanePaths(bars, HEIGHT).map(({ chosen, strength }) => ({ chosen, strength }))).toEqual([{ chosen: false, strength: 1 }]);
  });

  it("gives the notes the velocities a stroke has set so far, and the very same notes when nothing is stroked", () => {
    const stroke = strokeOver([], at(100, 30));

    expect(withStroke(notes, stroke)).toEqual([{ ...lone, velocity: 30 }, chordLow, chordMid, chordHigh, later]);
    expect(withStroke(notes, stroke)[1]).toBe(chordLow);
    expect(withStroke(notes, NO_STROKE)).toBe(notes);
  });
});

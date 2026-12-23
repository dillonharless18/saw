import { describe, expect, it } from "vitest";

import { LANES, type DragView } from "./automationLane";
import {
  boxAround,
  copiedFrom,
  groupDragged,
  groupKeyed,
  isSelected,
  pasted,
  pointsInBox,
  roomToShift,
  selectionAfter,
  selectionToggled,
  shifted,
} from "./laneSelection";

const BAR = 3_840;
const BEAT = 960;
const LENGTH = 8 * BAR;
const HEIGHT = 40;
const axis = { startTick: 0, endTick: 4 * BAR, width: 400 };
const PX_PER_BAR = axis.width / 4;
const volume = LANES.volume;
const first = (tick: number) => ({ tick, which: "first" as const });
const second = (tick: number) => ({ tick, which: "second" as const });
const view: DragView = { axis, kind: volume, height: HEIGHT, grid: BEAT, free: false, lengthTicks: LENGTH, dotSize: 9 };
const room = { grid: BEAT, kind: volume, lengthTicks: LENGTH, meter: { ticksPerBar: BAR, ticksPerBeat: BEAT } };

const four = [
  { tick: 0, value: 0.5 },
  { tick: BAR, value: 0.25 },
  { tick: 2 * BAR, value: 0.75 },
  { tick: 3 * BAR, value: 0.5 },
];

describe("choosing points", () => {
  it("takes the points whose dots lie inside a box drawn either way", () => {
    const box = boxAround({ x: 2.5 * PX_PER_BAR, y: HEIGHT }, { x: 0.5 * PX_PER_BAR, y: 0 });

    expect(pointsInBox(four, box, axis, volume, HEIGHT)).toEqual([first(BAR), first(2 * BAR)]);
  });

  it("adds a point with Shift-click and takes it away with another", () => {
    const one = selectionToggled([], { ...four[1], which: "first" });
    const two = selectionToggled(one, { ...four[2], which: "first" });

    expect(two).toEqual([first(BAR), first(2 * BAR)]);
    expect(selectionToggled(two, first(BAR))).toEqual([first(2 * BAR)]);
    expect(isSelected(two, first(2 * BAR))).toBe(true);
    expect(isSelected(two, second(2 * BAR))).toBe(false);
  });
});

describe("moving a selection", () => {
  it("has room up to the unselected neighbours on either side", () => {
    expect(roomToShift(four, [first(BAR), first(2 * BAR)], LENGTH)).toEqual({ low: -BAR, high: BAR });
  });

  it("stops a tick short of a neighbour that would make three at a moment", () => {
    const jumpAhead = [{ tick: 0, value: 0 }, { tick: 0, value: 1 }, { tick: BAR, value: 0.5 }];
    const pairBehind = [{ tick: 0, value: 0 }, { tick: BAR, value: 0 }, { tick: BAR, value: 1 }];

    expect(roomToShift(jumpAhead, [first(BAR)], LENGTH)).toEqual({ low: -BAR + 1, high: LENGTH - BAR });
    expect(roomToShift(pairBehind, [first(BAR), second(BAR)], LENGTH)).toEqual({ low: -BAR + 1, high: LENGTH - BAR });
  });

  it("is held by the song's ends", () => {
    expect(roomToShift(four, [first(0), first(3 * BAR)], LENGTH)).toEqual({ low: 0, high: BAR });
    expect(roomToShift(four, [first(3 * BAR)], LENGTH)).toEqual({ low: -BAR, high: LENGTH - 3 * BAR });
  });

  it("drags the whole selection by the grabbed point, snapped and bound by the neighbours, its values keeping their shape", () => {
    const selection = [first(BAR), first(2 * BAR)];
    const wanted = { x: 1.4 * PX_PER_BAR, y: 0 };

    expect(groupDragged(four, selection, first(BAR), wanted, view)).toEqual({ byTicks: 0.5 * BAR, byValue: 0.25 });
    expect(groupDragged(four, selection, first(BAR), { x: 3.9 * PX_PER_BAR, y: HEIGHT }, view)).toEqual({ byTicks: BAR, byValue: -0.25 });
  });

  it("shows the shifted curve and where the selected points went", () => {
    const { curve, moved } = shifted(four, [first(BAR), first(2 * BAR)], { byTicks: BAR, byValue: 0.25 });

    expect(curve).toEqual([{ tick: 0, value: 0.5 }, { tick: 2 * BAR, value: 0.5 }, { tick: 3 * BAR, value: 1 }, { tick: 3 * BAR, value: 0.5 }]);
    expect(moved).toEqual([first(2 * BAR), first(3 * BAR)]);
  });

  it("sends one edit naming the selected points, and none when nothing moves", () => {
    const selection = [first(BAR), first(2 * BAR)];

    expect(groupKeyed(four, selection, { key: "ArrowRight", shift: false }, room)).toEqual({
      type: "moveSeveral",
      points: selection,
      byTicks: BEAT,
      byValue: 0,
    });
    expect(groupKeyed(four, [first(0), first(3 * BAR)], { key: "ArrowLeft", shift: false }, room)).toBeNull();
  });
});

describe("keys on a selection", () => {
  const selection = [first(BAR), first(2 * BAR)];

  it("nudges sideways by the grid, only up to the neighbours", () => {
    const close = [{ tick: 0, value: 0 }, { tick: BAR, value: 0 }, { tick: BAR + BEAT / 2, value: 0 }];

    expect(groupKeyed(close, [first(0), first(BAR)], { key: "ArrowRight", shift: false }, room)).toEqual({
      type: "moveSeveral",
      points: [first(0), first(BAR)],
      byTicks: BEAT / 2,
      byValue: 0,
    });
  });

  it("nudges values by a step, or ten with Shift, keeping the shape inside the range", () => {
    const up = groupKeyed(four, selection, { key: "ArrowUp", shift: false }, room);
    const tenDown = groupKeyed(four, selection, { key: "ArrowDown", shift: true }, room);
    const pastTheTop = groupKeyed(four, selection, { key: "ArrowUp", shift: true }, { ...room, kind: { ...volume, step: 0.1 } });

    expect(up).toMatchObject({ byTicks: 0, byValue: 0.01 });
    expect(tenDown).toMatchObject({ byTicks: 0, byValue: -0.1 });
    expect(pastTheTop).toMatchObject({ byValue: 0.25 });
  });

  it("deletes the whole selection with Delete or Backspace", () => {
    expect(groupKeyed(four, selection, { key: "Delete", shift: false }, room)).toEqual({ type: "deleteSeveral", points: selection });
    expect(groupKeyed(four, selection, { key: "Backspace", shift: false }, room)).toEqual({ type: "deleteSeveral", points: selection });
  });

  it("follows the points an edit moved, and empties when they're deleted", () => {
    const moved = { type: "moveSeveral" as const, points: selection, byTicks: BEAT, byValue: 0 };

    expect(selectionAfter(four, moved)).toEqual([first(BAR + BEAT), first(2 * BAR + BEAT)]);
    expect(selectionAfter(four, { type: "deleteSeveral", points: selection })).toEqual([]);
  });
});

describe("copy and paste", () => {
  it("copies the selected points' shape from the first of them", () => {
    expect(copiedFrom(four, [first(2 * BAR), first(BAR)], LANES.volume)).toEqual({
      kind: LANES.volume,
      points: [{ tick: 0, value: 0.25 }, { tick: BAR, value: 0.75 }],
    });
    expect(copiedFrom(four, [], LANES.volume)).toBeNull();
  });

  it("pastes the shape at a tick as one write, which replaces the points under it", () => {
    const copied = { kind: LANES.volume, points: [{ tick: 0, value: 0.25 }, { tick: BAR, value: 0.75 }] };

    expect(pasted(copied, LANES.volume, 5 * BAR, LENGTH)).toEqual({ type: "write", points: [{ tick: 5 * BAR, value: 0.25 }, { tick: 6 * BAR, value: 0.75 }] });
  });

  it("carries values into another setting by their place in its range, and leaves out what falls past the song's end", () => {
    const copied = { kind: LANES.volume, points: [{ tick: 0, value: 0.25 }, { tick: BAR, value: 1 }] };

    expect(pasted(copied, LANES.pan, 7 * BAR, LENGTH)).toEqual({ type: "write", points: [{ tick: 7 * BAR, value: -50 }, { tick: 8 * BAR, value: 100 }] });
    expect(pasted(copied, LANES.pan, 7.5 * BAR, LENGTH)).toEqual({ type: "write", points: [{ tick: 7.5 * BAR, value: -50 }] });
  });

  it("selects the pasted points", () => {
    const write = { type: "write" as const, points: [{ tick: BAR, value: 0 }, { tick: BAR, value: 1 }] };

    expect(selectionAfter(four, write)).toEqual([first(BAR), second(BAR)]);
  });
});

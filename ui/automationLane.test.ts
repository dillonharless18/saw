import { describe, expect, it } from "vitest";

import {
  LANES,
  addedAs,
  automatedOf,
  kindOf,
  dotAt,
  grabOffset,
  laneMarks,
  lessOffset,
  nearestPoint,
  readoutSide,
  wholeLabel,
  curveLine,
  dragDropped,
  dragPreview,
  pointDragged,
  laneOf,
  laneTick,
  lanesFor,
  lanesToggled,
  lanePoints,
  movedAs,
  pointAtPlayhead,
  pointAdded,
  pointDeleted,
  pointMoved,
  pointNamed,
  pointSet,
  settingPointWords,
  typedPointOf,
  pointNudged,
  pointWords,
  valueAtY,
  yOfValue,
  type PointId,
} from "./automationLane";
import type { Curve } from "./automation";
import { bus, emptyProject, track } from "./testing/fakeBridge";

const BAR = 3_840;
const BEAT = 960;
const meter = { ticksPerBar: BAR, ticksPerBeat: BEAT };
const axis = { startTick: 0, endTick: 4 * BAR, width: 400 };
const HEIGHT = 40;
const LENGTH = 8 * BAR;
const curve = [
  { tick: BAR, value: 0.25 },
  { tick: 2 * BAR, value: 0.75 },
];
const first = (tick: number) => ({ tick, which: "first" as const });
const second = (tick: number) => ({ tick, which: "second" as const });
const refusedAtBar2 = { type: "refused", words: "2.1.000 already holds two points, the most one moment can hold." };
const jump = [
  { tick: 0, value: 0.5 },
  { tick: BAR, value: 0 },
  { tick: BAR, value: 1 },
  { tick: 2 * BAR, value: 0.5 },
];

const NO_EFFECTS = { effectKnobs: [] };

describe("a lane's setting", () => {
  it("names each setting with its own range and words", () => {
    expect([LANES.volume.name, LANES.pan.name, LANES.masterVolume.name]).toEqual(["Volume", "Pan", "Master volume"]);
    expect(LANES.volume.reads(0.5)).toBe("50%");
    expect(LANES.pan.reads(-40)).toBe("L40");
    expect(LANES.pan.reads(0)).toBe("C");
    expect(LANES.masterVolume.reads(70)).toBe("70%");
  });

  it("is named for the core by its track, or as the master's", () => {
    expect(automatedOf("pan", 3, NO_EFFECTS)).toEqual({ setting: "pan", trackId: 3 });
    expect(automatedOf("masterVolume", 3, NO_EFFECTS)).toEqual({ setting: "masterVolume" });
    expect(automatedOf("masterVolume", null, NO_EFFECTS)).toEqual({ setting: "masterVolume" });
    expect(automatedOf("volume", null, NO_EFFECTS)).toBeNull();
  });

  it("offers every lane with a track shown, and only the master's without one", () => {
    const project = { tracks: [track(3, "Synth")], effectKnobs: [] };
    expect(lanesFor(project, 3)).toEqual(["volume", "pan", "masterVolume"]);
    expect(lanesFor(project, null)).toEqual(["masterVolume"]);
  });

  it("offers a lane for each of the track's sends, in their order, named after its bus", () => {
    const sends = [{ busId: 8, amount: 30, curve: [] }, { busId: 5, amount: 0, curve }];
    const project = { ...emptyProject, buses: [bus(5, "Verb"), bus(8, "Delay")], tracks: [track(3, "Synth", { sends })] };

    expect(lanesFor(project, 3)).toEqual(["volume", "pan", "send:8", "send:5", "masterVolume"]);
    expect([kindOf("send:5", project).name, kindOf("send:5", project).inWords]).toEqual(["Send to Verb", "send to Verb"]);
    expect([kindOf("send:5").low, kindOf("send:5").high, kindOf("send:5").rest]).toEqual([0, 100, 0]);
    expect(automatedOf("send:5", 3, NO_EFFECTS)).toEqual({ setting: "send", trackId: 3, busId: 5 });
    expect(automatedOf("send:5", null, NO_EFFECTS)).toBeNull();
    expect(laneOf(project, 3, "send:5")).toEqual({ curve, own: 0 });
    expect(laneOf(project, 3, "send:8")).toEqual({ curve: [], own: 30 });
    expect(laneOf(project, 3, "send:9")).toEqual({ curve: [], own: 0 });
  });

  it("reads its curve and its own value from the track, or from the project for the master", () => {
    const project = {
      ...emptyProject,
      masterVolume: 90,
      masterVolumeCurve: [{ tick: 0, value: 50 }],
      tracks: [track(3, "Synth", { pan: -20, panCurve: curve })],
    };

    expect(laneOf(project, 3, "pan")).toEqual({ curve, own: -20 });
    expect(laneOf(project, 3, "volume")).toEqual({ curve: [], own: 1 });
    expect(laneOf(project, 3, "masterVolume")).toEqual({ curve: [{ tick: 0, value: 50 }], own: 90 });
    expect(laneOf(project, 99, "pan")).toEqual({ curve: [], own: 0 });
  });
});

describe("a lane's picture", () => {
  it("puts the top of the range at the top and the bottom at the bottom", () => {
    expect(yOfValue(1, LANES.volume, HEIGHT)).toBe(0);
    expect(yOfValue(0, LANES.volume, HEIGHT)).toBe(HEIGHT);
    expect(yOfValue(0, LANES.pan, HEIGHT)).toBe(HEIGHT / 2);
  });

  it("reads a height back as a value held in the range and rounded to the setting's step", () => {
    expect(valueAtY(HEIGHT / 4, LANES.volume, HEIGHT)).toBe(0.75);
    expect(valueAtY(-10, LANES.pan, HEIGHT)).toBe(100);
    expect(valueAtY(HEIGHT + 10, LANES.masterVolume, HEIGHT)).toBe(0);
    expect(valueAtY(HEIGHT / 3, LANES.masterVolume, HEIGHT)).toBe(67);
  });

  it("draws the curve flat from the lane's left edge to its first point and from its last to the right edge", () => {
    expect(curveLine(curve, axis, LANES.volume, HEIGHT)).toEqual([
      { x: 0, y: 30 },
      { x: 100, y: 30 },
      { x: 200, y: 10 },
      { x: 400, y: 10 },
    ]);
  });

  it("draws nothing for a lane with no curve", () => {
    expect(curveLine([], axis, LANES.volume, HEIGHT)).toEqual([]);
  });
});

describe("where a press lands", () => {
  it("snaps to the grid", () => {
    expect(laneTick(102, axis, BEAT, false, LENGTH)).toBe(BAR);
  });

  it("lands where it is while Option is held", () => {
    expect(laneTick(102, axis, BEAT, true, LENGTH)).toBe(Math.round(1.02 * BAR));
  });

  it("is kept inside the song", () => {
    expect(laneTick(-50, axis, BEAT, true, LENGTH)).toBe(0);
    expect(laneTick(10_000, axis, BEAT, false, LENGTH)).toBe(LENGTH);
  });
});

describe("editing points", () => {
  it("adds a point where none is", () => {
    expect(pointAdded(curve, 3 * BAR, 0.5, meter)).toEqual({ type: "add", tick: 3 * BAR, value: 0.5 });
  });

  it("adds the second point of a jump where one point already is, the one after it", () => {
    expect(pointAdded(curve, BAR, 0.5, meter)).toEqual({ type: "add", tick: BAR, value: 0.5 });
    expect(addedAs(curve, BAR)).toEqual(second(BAR));
    expect(addedAs(curve, 3 * BAR)).toEqual(first(3 * BAR));
  });

  it("adds nothing where two points already are, and says why", () => {
    expect(pointAdded(jump, BAR, 0.5, meter)).toEqual(refusedAtBar2);
  });

  it("moves a point to a free tick", () => {
    expect(pointMoved(curve, first(BAR), 3 * BAR, 0.4, meter)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: 3 * BAR, value: 0.4 });
  });

  it("moves a point up or down in place", () => {
    expect(pointMoved(curve, first(BAR), BAR, 0.4, meter)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.4 });
  });

  it("moves either point of a jump on its own", () => {
    expect(pointMoved(jump, second(BAR), BAR, 0.8, meter)).toEqual({ type: "move", fromTick: BAR, fromWhich: "second", tick: BAR, value: 0.8 });
    expect(pointMoved(jump, first(BAR), BAR + BEAT, 0, meter)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR + BEAT, value: 0 });
  });

  it("moves a point onto a lone point to make a jump, on the side it came from", () => {
    expect(pointMoved(curve, first(2 * BAR), BAR, 0.75, meter)).toEqual({ type: "move", fromTick: 2 * BAR, fromWhich: "first", tick: BAR, value: 0.75 });
    expect(movedAs(curve, first(2 * BAR), BAR)).toEqual(second(BAR));
    expect(movedAs(curve, first(BAR), 2 * BAR)).toEqual(first(2 * BAR));
    expect(movedAs(jump, second(BAR), BAR)).toEqual(second(BAR));
    expect(movedAs(curve, first(BAR), 3 * BAR)).toEqual(first(3 * BAR));
  });

  it("does not move a point onto a jump, saying why, or nowhere, or one that isn't there", () => {
    expect(pointMoved(jump, first(0), BAR, 0.4, meter)).toEqual(refusedAtBar2);
    expect(pointMoved(curve, first(BAR), BAR, 0.25, meter)).toBeNull();
    expect(pointMoved(curve, second(BAR), BAR, 0.4, meter)).toBeNull();
  });
});

describe("a point added at the playhead", () => {
  it("takes the value the curve has there, held to the song's end", () => {
    expect(pointAtPlayhead({ curve, own: 1 }, 1.5 * BAR, LENGTH, meter)).toEqual({ type: "add", tick: 1.5 * BAR, value: 0.5 });
    expect(pointAtPlayhead({ curve, own: 1 }, LENGTH + 10, LENGTH, meter)).toEqual({ type: "add", tick: LENGTH, value: 0.75 });
  });

  it("takes the setting's own value where there is no curve, and is not added onto a jump", () => {
    expect(pointAtPlayhead({ curve: [], own: 0.3 }, 100.4, LENGTH, meter)).toEqual({ type: "add", tick: 100, value: 0.3 });
    expect(pointAtPlayhead({ curve: jump, own: 1 }, BAR, LENGTH, meter)).toEqual(refusedAtBar2);
  });
});

describe("keys on a point", () => {
  const nudge = (key: string, shift = false) =>
    pointNudged(curve, { ...curve[0], which: "first" }, { key, shift }, { grid: BEAT, kind: LANES.volume, lengthTicks: LENGTH, meter });

  it("move it a grid step left or right", () => {
    expect(nudge("ArrowRight")).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR + BEAT, value: 0.25 });
    expect(nudge("ArrowLeft")).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR - BEAT, value: 0.25 });
  });

  it("move it a step of its setting up or down, ten with Shift", () => {
    expect(nudge("ArrowUp")).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.26 });
    expect(nudge("ArrowDown", true)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.15 });
  });

  it("delete it with Delete or Backspace", () => {
    expect(nudge("Delete")).toEqual({ type: "delete", tick: BAR, which: "first" });
    expect(nudge("Backspace")).toEqual({ type: "delete", tick: BAR, which: "first" });
  });

  it("act on the one point of a jump they are pressed on", () => {
    const room = { grid: BEAT, kind: LANES.volume, lengthTicks: LENGTH, meter };
    const [, before, after] = lanePoints(jump);
    expect(pointNudged(jump, after, { key: "Delete", shift: false }, room)).toEqual({ type: "delete", tick: BAR, which: "second" });
    expect(pointNudged(jump, before, { key: "ArrowUp", shift: false }, room)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.01 });
  });

  it("do nothing past the start or for other keys, and say why they do not move it onto a jump", () => {
    const start = [{ tick: 0, value: 0.5 }];
    expect(pointNudged(start, { ...start[0], which: "first" }, { key: "ArrowLeft", shift: false }, { grid: BEAT, kind: LANES.volume, lengthTicks: LENGTH, meter })).toBeNull();
    const close = [curve[0], { tick: BAR + BEAT, value: 0.3 }, { tick: BAR + BEAT, value: 0.6 }];
    expect(pointNudged(close, { ...close[0], which: "first" }, { key: "ArrowRight", shift: false }, { grid: BEAT, kind: LANES.volume, lengthTicks: LENGTH, meter })).toEqual({
      type: "refused",
      words: "2.2.000 already holds two points, the most one moment can hold.",
    });
    expect(nudge("a")).toBeNull();
  });
});

describe("a point's words", () => {
  it("say the setting, where the point is and its value", () => {
    expect(pointWords({ tick: BAR + BEAT, value: -40 }, LANES.pan, meter)).toBe("Pan point at 2.2.000: L40");
  });

  it("say which side of a jump each of its two points is", () => {
    const words = lanePoints(jump).map((point) => pointWords(point, LANES.volume, meter));
    expect(words).toEqual([
      "Volume point at 1.1.000: 50%",
      "Volume point at 2.1.000, before the jump: 0%",
      "Volume point at 2.1.000, after the jump: 100%",
      "Volume point at 3.1.000: 50%",
    ]);
  });
});

describe("a point being dragged", () => {
  const view = { axis, kind: LANES.volume, height: HEIGHT, grid: BEAT, free: false, lengthTicks: LENGTH, dotSize: 9 };
  const free = { ...view, free: true };
  const xOf = (tick: number) => (tick / BAR) * 100;
  const shown = (from: Curve, id: PointId, to: { tick: number; value: number }) => dragPreview(from, id, { to, onto: null }).curve;

  it("hides no other point, and lands on a lone point's side it came from", () => {
    expect(shown(curve, first(2 * BAR), { tick: BAR, value: 0.5 })).toEqual([curve[0], { tick: BAR, value: 0.5 }]);
    expect(shown(curve, first(BAR), { tick: 2 * BAR, value: 0.5 })).toEqual([{ tick: 2 * BAR, value: 0.5 }, curve[1]]);
    expect(shown(jump, second(BAR), { tick: BAR, value: 0.2 })).toEqual([jump[0], jump[1], { tick: BAR, value: 0.2 }, jump[3]]);
  });

  it("is drawn where it is dragged, in order among the others", () => {
    expect(shown(curve, first(BAR), { tick: 2 * BAR, value: 0.5 })).toEqual([
      { tick: 2 * BAR, value: 0.5 },
      { tick: 2 * BAR, value: 0.75 },
    ]);
  });

  it("stops at a neighbour's moment, higher or lower, and a drop there makes a jump with both points kept", () => {
    const past = pointDragged(curve, first(BAR), { x: xOf(3 * BAR), y: 20 }, view);
    const below = pointDragged(curve, first(2 * BAR), { x: 0, y: 40 }, free);

    expect(past).toEqual({ to: { tick: 2 * BAR, value: 0.5 }, onto: null });
    expect(below).toEqual({ to: { tick: BAR, value: 0 }, onto: null });
    expect(dragDropped(curve, first(BAR), past, meter)).toEqual({ type: "move", fromTick: BAR, fromWhich: "first", tick: 2 * BAR, value: 0.5 });
    expect(dragPreview(curve, first(BAR), past).curve).toEqual([
      { tick: 2 * BAR, value: 0.5 },
      { tick: 2 * BAR, value: 0.75 },
    ]);
  });

  it("dropped right onto a neighbour, takes its moment and replaces it in one edit, the neighbour marked first", () => {
    const onto = pointDragged(curve, first(BAR), { x: xOf(2 * BAR) - 5, y: 12 }, view);

    expect(onto).toEqual({ to: { tick: 2 * BAR, value: 0.7 }, onto: first(2 * BAR) });
    expect(dragDropped(curve, first(BAR), onto, meter)).toEqual({
      type: "moveOnto",
      fromTick: BAR,
      fromWhich: "first",
      ontoTick: 2 * BAR,
      ontoWhich: "first",
      value: 0.7,
    });
    expect(dragPreview(curve, first(BAR), onto)).toEqual({
      curve: [{ tick: 2 * BAR, value: 0.7 }],
      dragged: { tick: 2 * BAR, value: 0.7, which: "first", jump: null },
      replaced: { tick: 2 * BAR, value: 0.75, which: "first", jump: null },
    });
  });

  it("can't reach a jump's moment, which holds two already, stopping at the grid line short of it", () => {
    expect(pointDragged(jump, first(0), { x: xOf(1.5 * BAR), y: 20 }, view).to).toEqual({ tick: BAR - BEAT, value: 0.5 });
    expect(pointDragged(jump, first(0), { x: xOf(1.5 * BAR), y: 20 }, free).to).toEqual({ tick: BAR - 1, value: 0.5 });
    expect(pointDragged(jump, first(2 * BAR), { x: 0, y: 20 }, view).to).toEqual({ tick: BAR + BEAT, value: 0.5 });
  });

  it("dropped onto one side of a jump, replaces that side", () => {
    const onto = pointDragged(jump, first(0), { x: xOf(BAR) - 1, y: 38 }, view);

    expect(onto).toEqual({ to: { tick: BAR, value: 0.05 }, onto: first(BAR) });
    expect(dragPreview(jump, first(0), onto).curve).toEqual([{ tick: BAR, value: 0.05 }, jump[2], jump[3]]);
    expect(dragPreview(jump, first(0), onto).dragged.jump).toBe("before");
  });

  it("at a jump, either side stays on its side of the other", () => {
    expect(pointDragged(jump, second(BAR), { x: 0, y: 20 }, view).to).toEqual({ tick: BAR, value: 0.5 });
    expect(pointDragged(jump, first(BAR), { x: xOf(3 * BAR), y: 20 }, view).to).toEqual({ tick: BAR, value: 0.5 });
  });

  it("keeps every point in the preview however it is dragged", () => {
    const counts = [0, 50, 99, 100, 101, 150, 200, 250, 400].flatMap((x) =>
      [0, 2, 20, 38, 40].flatMap((y) =>
        lanePoints(jump).map((point) => {
          const preview = dragPreview(jump, point, pointDragged(jump, point, { x, y }, view));
          return preview.curve.length + (preview.replaced ? 1 : 0);
        }),
      ),
    );
    expect(new Set(counts)).toEqual(new Set([jump.length]));
  });
});

describe("showing and hiding lanes", () => {
  it("shows a hidden lane in its place among the shown ones and hides a shown one, leaving the others", () => {
    const offered = ["volume", "pan", "send:4", "masterVolume"] as const;
    expect(lanesToggled(["volume", "masterVolume"], "pan", offered)).toEqual(["volume", "pan", "masterVolume"]);
    expect(lanesToggled(["volume", "pan"], "volume", offered)).toEqual(["pan"]);
    expect(lanesToggled(["volume", "masterVolume"], "send:4", offered)).toEqual(["volume", "send:4", "masterVolume"]);
  });

  it("keeps a shown send lane another track offers when a lane is shown on this one", () => {
    expect(lanesToggled(["send:9"], "pan", ["volume", "pan", "masterVolume"])).toEqual(["pan", "send:9"]);
  });
});

describe("typing a lane's value", () => {
  it("reads back what the lane shows, with or without its percent sign", () => {
    expect(["50%", "50", " 7.5 % "].map(LANES.volume.typed)).toEqual([0.5, 0.5, 0.075]);
    expect(["40%", "40"].map(LANES.masterVolume.typed)).toEqual([40, 40]);
    expect(LANES.masterVolume.typed("100%")).toBe(100);
  });

  it("reads pan as L, R or C, or as a signed number", () => {
    expect(["L20", "r35", "C", "-20", "15"].map(LANES.pan.typed)).toEqual([-20, 35, 0, -20, 15]);
  });

  it("reads nothing from what isn't a value", () => {
    expect(["", "loud", "5%5", "L"].map(LANES.volume.typed)).toEqual([null, null, null, null]);
    expect(["X20", "L-5", ""].map(LANES.pan.typed)).toEqual([null, null, null]);
  });
});

describe("a point set to a typed value and position", () => {
  const room = { kind: LANES.volume, meter, lengthTicks: LENGTH };

  it("moves the point to the value and position typed, as one edit", () => {
    expect(pointSet(curve, first(BAR), { value: "40%", position: "4.2" }, room)).toEqual({
      type: "move",
      fromTick: BAR,
      fromWhich: "first",
      tick: 3 * BAR + BEAT,
      value: 0.4,
    });
  });

  it("puts a value between steps on the lane's step", () => {
    expect(pointSet(curve, first(BAR), { value: "40.4", position: "2" }, room)).toMatchObject({ value: 0.4 });
  });

  it("sends nothing when nothing changed", () => {
    expect(pointSet(curve, first(BAR), { value: "25%", position: "2.1.000" }, room)).toBeNull();
  });

  it("refuses a value out of the lane's range, saying the range in the lane's words", () => {
    expect(pointSet(curve, first(BAR), { value: "120%", position: "2" }, room)).toEqual({ type: "refused", words: "Volume takes 0% to 100%." });
    expect(pointSet(curve, first(BAR), { value: "R120", position: "2" }, { ...room, kind: LANES.pan })).toEqual({ type: "refused", words: "Pan takes L100 to R100." });
  });

  it("refuses what isn't a value, in words", () => {
    expect(pointSet(curve, first(BAR), { value: "loud", position: "2" }, room)).toEqual({
      type: "refused",
      words: "\u201cloud\u201d isn't a volume value. Volume takes 0% to 100%.",
    });
  });

  it("refuses a position out of range, in words", () => {
    expect(pointSet(curve, first(BAR), { value: "25%", position: "12" }, room)).toEqual({ type: "refused", words: "The song ends at 9.1.000." });
    expect(pointSet(curve, first(BAR), { value: "25%", position: "2.7" }, room)).toEqual({ type: "refused", words: "A bar has beats 1 to 4." });
  });

  it("refuses a moment that already holds two points, as a drag or nudge does", () => {
    expect(pointSet(jump, first(0), { value: "50%", position: "2" }, room)).toEqual(refusedAtBar2);
  });
});

describe("a point deleted", () => {
  it("is the delete edit for that point, either side of a jump", () => {
    expect(pointDeleted(first(BAR))).toEqual({ type: "delete", tick: BAR, which: "first" });
    expect(pointDeleted(second(BAR))).toEqual({ type: "delete", tick: BAR, which: "second" });
  });
});

describe("a point named for its menu", () => {
  it("is found by its moment and side, or not at all once gone", () => {
    expect(pointNamed(jump, second(BAR))).toMatchObject({ tick: BAR, value: 1, jump: "after" });
    expect(pointNamed(curve, second(BAR))).toBeUndefined();
  });

  it("starts Set value\u2026 from its own words, and names the form after it", () => {
    const [point] = lanePoints(curve);
    expect(typedPointOf(point, LANES.volume, meter)).toEqual({ value: "25%", position: "2.1.000" });
    expect(settingPointWords(point, LANES.volume, meter)).toBe("Set the volume point at 2.1.000: 25%");
    expect(settingPointWords({ ...point, value: 40 }, LANES.masterVolume, meter)).toBe("Set the master volume point at 2.1.000: 40%");
  });
});

describe("what a lane says about itself", () => {
  it("labels a track's own lanes with their name alone", () => {
    expect([LANES.volume, LANES.pan, LANES.masterVolume].map(wholeLabel)).toEqual(["Volume", "Pan", "Master volume"]);
    expect(kindOf("send:5", { buses: [bus(5, "Echo")], effectKnobs: [] })).toMatchObject({ label: "Send to Echo", of: null });
  });

  it("marks the top and the bottom value of volume and pan in their own words", () => {
    expect(laneMarks(LANES.volume, HEIGHT).map((mark) => mark.words)).toEqual(["0%", "100%"]);
    expect(laneMarks(LANES.pan, HEIGHT)).toEqual([
      { y: HEIGHT, words: "L100", wraps: true },
      { y: 0, words: "R100", wraps: true },
    ]);
  });

  it("puts a point's readout on the side with room: right of it in the lane's first half, left in the second", () => {
    const WIDTH = axis.width;
    const MIDDLE = WIDTH / 2;

    expect([readoutSide(0, WIDTH), readoutSide(MIDDLE, WIDTH), readoutSide(MIDDLE + 1, WIDTH), readoutSide(WIDTH, WIDTH)]).toEqual(["right", "right", "left", "left"]);
  });
});

describe("the point a press is aimed at", () => {
  const REACH = 12;
  const PX_PER_TICK = axis.width / (4 * BAR);
  const TEN_PX = 10 / PX_PER_TICK;
  const twoClose: Curve = [
    { tick: BAR, value: 0.5 },
    { tick: BAR + TEN_PX, value: 0.5 },
  ];
  const firstDot = dotAt(twoClose[0], axis, LANES.volume, HEIGHT);

  it("is the nearest point within reach, whichever was drawn last", () => {
    const nearer = (x: number) => nearestPoint(twoClose, { x, y: firstDot.y }, axis, LANES.volume, HEIGHT, REACH)?.tick;

    expect([nearer(firstDot.x + 3), nearer(firstDot.x + 7), nearer(firstDot.x - REACH)]).toEqual([BAR, BAR + TEN_PX, BAR]);
  });

  it("is no point when none is within reach", () => {
    expect(nearestPoint(twoClose, { x: firstDot.x - REACH - 1, y: firstDot.y }, axis, LANES.volume, HEIGHT, REACH)).toBeNull();
    expect(nearestPoint([], firstDot, axis, LANES.volume, HEIGHT, REACH)).toBeNull();
  });

  it("is held where it was taken hold of, so a point grabbed off its middle does not jump there", () => {
    const pressed = { x: firstDot.x + 6, y: firstDot.y + 5 };
    const offset = grabOffset(firstDot, pressed, REACH);

    expect(offset).toEqual({ x: 6, y: 5 });
    expect(lessOffset({ x: pressed.x + 40, y: pressed.y - 10 }, offset)).toEqual({ x: firstDot.x + 40, y: firstDot.y - 10 });
    expect(grabOffset(firstDot, { x: firstDot.x + REACH + 1, y: firstDot.y }, REACH)).toEqual({ x: 0, y: 0 });
  });
});

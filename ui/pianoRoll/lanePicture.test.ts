import { describe, expect, it } from "vitest";

import type { Curve } from "../automation";
import type { LaneSetting } from "../automationLane";
import { NOTHING_CHOSEN } from "../laneSelection";
import type { GroupDragged, RampBent } from "./laneGestures";
import { lanePicture, type Gestures } from "./lanePicture";

const curve: Curve = [
  { tick: 0, value: 0.2 },
  { tick: 960, value: 0.4 },
  { tick: 1_920, value: 0.6 },
];

const NONE: Gestures = { dragged: null, groupDrag: null, bending: null, drawing: null };

const start = { tick: 0, which: "first" as const };
const middle = { tick: 960, which: "first" as const };

const dragMiddleTo = (setting: LaneSetting, tick: number, value: number): Gestures => ({
  ...NONE,
  dragged: { setting, ...middle, dragging: { to: { tick, value }, onto: null } },
});

describe("the picture of an automation lane", () => {
  it("shows the curve and the chosen points as they are, with no readout, while nothing is under way", () => {
    expect(lanePicture("volume", curve, NONE, [start])).toEqual({
      curve,
      chosen: [start],
      replaced: null,
      dragged: null,
      grabbed: null,
      bent: null,
      drawnAt: null,
    });
  });

  it("ignores a gesture under way in another lane", () => {
    const gestures: Gestures = {
      dragged: dragMiddleTo("pan", 480, 0.9).dragged,
      groupDrag: { setting: "pan", ...start, points: [start, middle], by: { byTicks: 120, byValue: 0.1 } },
      bending: { setting: "pan", ...start, bend: 0.5 },
      drawing: { setting: "pan", points: [{ tick: 480, value: 1 }], at: { tick: 480, value: 1 } },
    };
    expect(lanePicture("volume", curve, gestures, [start])).toEqual(lanePicture("volume", curve, NONE, [start]));
  });

  it("shows a dragged point where it is dragged to, chosen alone, with its readout", () => {
    const picture = lanePicture("volume", curve, dragMiddleTo("volume", 480, 0.9), [start]);
    expect(picture.curve).toEqual([
      { tick: 0, value: 0.2 },
      { tick: 480, value: 0.9 },
      { tick: 1_920, value: 0.6 },
    ]);
    expect(picture.chosen).toEqual([picture.dragged]);
    expect(picture.dragged).toMatchObject({ tick: 480, value: 0.9 });
    expect(picture.replaced).toBeNull();
  });

  it("shows the neighbour a dragged point would replace when dropped onto it", () => {
    const gestures: Gestures = { ...NONE, dragged: { setting: "volume", ...middle, dragging: { to: { tick: 0, value: 0.9 }, onto: start } } };
    expect(lanePicture("volume", curve, gestures, NOTHING_CHOSEN).replaced).toMatchObject({ tick: 0, value: 0.2 });
  });

  it("shows the chosen points moved together, the grabbed one with its readout", () => {
    const gestures: Gestures = { ...NONE, groupDrag: { setting: "volume", ...middle, points: [start, middle], by: { byTicks: 120, byValue: 0.1 } } };
    const picture = lanePicture("volume", curve, gestures, [start, middle]);
    expect(picture.curve).toEqual([
      { tick: 120, value: 0.3 },
      { tick: 1_080, value: 0.5 },
      { tick: 1_920, value: 0.6 },
    ]);
    expect(picture.chosen).toEqual([
      { tick: 120, which: "first" },
      { tick: 1_080, which: "first" },
    ]);
    expect(picture.grabbed).toMatchObject({ tick: 1_080, value: 0.5 });
  });

  it("shows a ramp bent, with the ramp's start and its bend for the readout", () => {
    const picture = lanePicture("volume", curve, { ...NONE, bending: { setting: "volume", ...start, bend: 0.5 } }, NOTHING_CHOSEN);
    expect(picture.curve[0]).toEqual({ tick: 0, value: 0.2, bend: 0.5 });
    expect(picture.bent).toEqual({ ramp: expect.objectContaining({ tick: 0, value: 0.2 }), bend: 0.5 });
  });

  it("shows a stroke drawn over the curve, with the point drawn last for the readout", () => {
    const at = { tick: 1_200, value: 1 };
    const picture = lanePicture("volume", curve, { ...NONE, drawing: { setting: "volume", points: [{ tick: 900, value: 1 }, at], at } }, NOTHING_CHOSEN);
    expect(picture.curve).toEqual([{ tick: 0, value: 0.2 }, { tick: 900, value: 1 }, at, { tick: 1_920, value: 0.6 }]);
    expect(picture.drawnAt).toEqual(at);
  });

  it("draws a point drag over a bend under way at once, and the bend keeps its readout", () => {
    const bending: RampBent = { setting: "volume", ...start, bend: 0.5 };
    const { dragged } = dragMiddleTo("volume", 480, 0.9);
    const picture = lanePicture("volume", curve, { ...NONE, bending, dragged }, NOTHING_CHOSEN);
    expect(picture.curve).toEqual(lanePicture("volume", curve, { ...NONE, dragged }, NOTHING_CHOSEN).curve);
    expect(picture.bent).not.toBeNull();
  });

  it("draws a group drag over a point drag under way at once, and shows the group's points as chosen", () => {
    const groupDrag: GroupDragged = { setting: "volume", ...start, points: [start], by: { byTicks: 120, byValue: 0.1 } };
    const { dragged } = dragMiddleTo("volume", 480, 0.9);
    const picture = lanePicture("volume", curve, { ...NONE, dragged, groupDrag }, NOTHING_CHOSEN);
    expect(picture.curve).toEqual(lanePicture("volume", curve, { ...NONE, groupDrag }, NOTHING_CHOSEN).curve);
    expect(picture.chosen).toEqual([{ tick: 120, which: "first" }]);
  });

  it("draws the stroke over any drag under way at once, and still shows the dragged point as chosen", () => {
    const at = { tick: 1_200, value: 1 };
    const gestures: Gestures = { ...dragMiddleTo("volume", 480, 0.9), drawing: { setting: "volume", points: [at], at } };
    const picture = lanePicture("volume", curve, gestures, NOTHING_CHOSEN);
    expect(picture.curve).toEqual([{ tick: 0, value: 0.2 }, { tick: 960, value: 0.4 }, at, { tick: 1_920, value: 0.6 }]);
    expect(picture.chosen).toEqual([picture.dragged]);
  });
});

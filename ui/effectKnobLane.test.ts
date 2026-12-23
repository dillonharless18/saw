import { describe, expect, it } from "vitest";

import { automatedOf, kindOf, knobLane, laneLine, laneOf, lanesFor, pointSet, valueAtY } from "./automationLane";
import { positionOf } from "./knobScale";
import { bus, effectKnobsOf, emptyProject, sawsFilterControls, sawsReverbControls, track } from "./testing/fakeBridge";

const KEYS = 3;
const ROOM = 7;
const FILTER_SLOT = 40;
const ROOM_REVERB_SLOT = 41;
const MASTER_FILTER_SLOT = 42;
const CUTOFF = 1;
const WOBBLE_RATE = 3;
const BAR = 3_840;
const meter = { ticksPerBar: BAR, ticksPerBeat: BAR / 4 };

const keysFilter = effectKnobsOf({ strip: "track", track: KEYS }, 0, FILTER_SLOT, "Filter (SAW)", sawsFilterControls(0, 400, 0), {
  [CUTOFF]: [{ tick: 0, value: 0.2 }, { tick: 4 * BAR, value: 0.9 }],
});
const roomReverb = effectKnobsOf({ strip: "bus", bus: ROOM }, 0, ROOM_REVERB_SLOT, "Reverb (SAW)", sawsReverbControls(50, 40));
const masterFilter = effectKnobsOf({ strip: "master" }, 0, MASTER_FILTER_SLOT, "Filter (SAW)", sawsFilterControls(0, 20000, 0));

const project = {
  ...emptyProject,
  buses: [bus(ROOM, "Room")],
  tracks: [track(KEYS, "Keys", { sends: [{ busId: ROOM, amount: 20, curve: [] }] }), track(4, "Bass")],
  effectKnobs: [keysFilter, roomReverb, masterFilter],
};

const cutoffLane = knobLane(FILTER_SLOT, CUTOFF);
const rateLane = knobLane(FILTER_SLOT, WOBBLE_RATE);
const cutoff = keysFilter.knobs[CUTOFF];

describe("the lanes of an effect's knobs", () => {
  it("are offered for the track's own effects, the buses it feeds, and the master, each knob in its effect's order", () => {
    const keys = lanesFor(project, KEYS);
    const filterLanes = [0, 1, 2, 3, 4, 5].map((control) => knobLane(FILTER_SLOT, control));
    const masterLanes = [0, 1, 2, 3, 4, 5].map((control) => knobLane(MASTER_FILTER_SLOT, control));

    expect(keys).toEqual(["volume", "pan", `send:${ROOM}`, ...filterLanes, knobLane(ROOM_REVERB_SLOT, 0), knobLane(ROOM_REVERB_SLOT, 1), "masterVolume", ...masterLanes]);
    expect(lanesFor(project, 4)).toEqual(["volume", "pan", "masterVolume", ...masterLanes]);
  });

  it("offers a bus's knobs to a track that outputs to it", () => {
    const routed = { ...project, tracks: [track(4, "Bass", { outputBus: ROOM })] };

    expect(lanesFor(routed, 4)).toContain(knobLane(ROOM_REVERB_SLOT, 1));
  });

  it("are named after the effect and the knob, a bus's and the master's with their strip", () => {
    expect(kindOf(cutoffLane, project).name).toBe("Filter (SAW) \u203a Cutoff");
    expect(kindOf(knobLane(ROOM_REVERB_SLOT, 1), project).name).toBe("Room: Reverb (SAW) \u203a Mix");
    expect(kindOf(knobLane(MASTER_FILTER_SLOT, CUTOFF), project).name).toBe("Master: Filter (SAW) \u203a Cutoff");
  });

  it("hold the knob's position and read it in the knob's units, the cutoff on a logarithmic scale", () => {
    const kind = kindOf(cutoffLane, project);

    expect([kind.low, kind.high]).toEqual([0, 1]);
    expect(kind.reads(0)).toBe("20 Hz");
    expect(kind.reads(0.5)).toBe("632 Hz");
    expect(kind.reads(1)).toBe("20 kHz");
    expect(kind.typed("400 Hz")).toBeCloseTo(positionOf(cutoff, 400));
    expect(kindOf(knobLane(ROOM_REVERB_SLOT, 1), project).reads(0.4)).toBe("40%");
  });

  it("take a typed value in the knob's units, and refuse one off its ends in them", () => {
    const room = { kind: kindOf(cutoffLane, project), lengthTicks: 8 * BAR, meter };
    const point = { tick: 0, which: "first" as const };

    const moved = pointSet(cutoff.curve, point, { value: "1 kHz", position: "1" }, room);
    expect(moved).toMatchObject({ type: "move", tick: 0 });
    expect(kindOf(cutoffLane, project).reads((moved as { value: number }).value)).toBe("1 kHz");
    expect(pointSet(cutoff.curve, point, { value: "30 kHz", position: "1" }, room)).toEqual({ type: "refused", words: "Filter (SAW) \u203a Cutoff takes 20 Hz to 20 kHz." });
  });

  it("are named for the core by their strip, effect slot and knob", () => {
    expect(automatedOf(cutoffLane, KEYS, project.effectKnobs)).toEqual({ setting: "control", of: { strip: "track", track: KEYS }, slot: FILTER_SLOT, control: CUTOFF });
    expect(automatedOf(knobLane(MASTER_FILTER_SLOT, 0), null, project.effectKnobs)).toEqual({ setting: "control", of: { strip: "master" }, slot: MASTER_FILTER_SLOT, control: 0 });
    expect(automatedOf(knobLane(99, 0), KEYS, project.effectKnobs)).toBeNull();
  });

  it("show the knob's curve, or its own place when it has none", () => {
    expect(laneOf(project, KEYS, cutoffLane)).toEqual({ curve: cutoff.curve, own: positionOf(cutoff, 400) });
    expect(laneOf(project, KEYS, knobLane(ROOM_REVERB_SLOT, 1))).toEqual({ curve: [], own: 0.4 });
    expect(laneOf(project, KEYS, knobLane(99, 0))).toEqual({ curve: [], own: 0 });
  });
});

describe("a stepped knob's lane", () => {
  const kind = kindOf(rateLane, project);
  const axis = { startTick: 0, endTick: 4 * BAR, width: 400 };
  const HEIGHT = 45;

  it("steps by its names and reads and takes them", () => {
    expect(kind.stepped).toBe(true);
    expect(kind.step).toBeCloseTo(1 / 9);
    expect(kind.reads(4 / 9)).toBe("1/8");
    expect(kind.typed("1/16")).toBeCloseTo(5 / 9);
    expect(valueAtY(HEIGHT * 0.55, kind, HEIGHT)).toBeCloseTo(4 / 9);
  });

  it("draws what plays: flat on each name, straight up or down where it changes", () => {
    const line = laneLine([{ tick: 0, value: 0 }, { tick: 4 * BAR, value: 1 }], axis, kind, HEIGHT);

    const levels = [...new Set(line.map((point) => point.y))];
    expect(levels).toHaveLength(10);
    line.slice(1).forEach((point, place) => expect(point.x === line[place].x || point.y === line[place].y).toBe(true));
    expect(line[0]).toEqual({ x: 0, y: HEIGHT });
    expect(line[line.length - 1]).toEqual({ x: 400, y: 0 });
  });

  it("keeps a knob that isn't stepped drawn as ramps", () => {
    expect(kindOf(cutoffLane, project).stepped).toBe(false);
    expect(laneLine(cutoff.curve, axis, kindOf(cutoffLane, project), HEIGHT)).toHaveLength(4);
  });
});

import { describe, expect, it } from "vitest";

import { MOST_KNOB_SWITCHES, automatedOf, emptyLaneHint, hintTop, kindOf, nowLineY, knobLane, laneLine, laneMarks, laneOf, laneRow, lanesFor, pointSet, readoutWords, valueAtY, wholeLabel } from "./automationLane";
import type { EffectControl, EffectKnobsView } from "./bridge";
import { positionOf } from "./knobScale";
import { bus, effectKnobsOf, emptyProject, knobNotOffered, sawsFilterControls, sawsReverbControls, track } from "./testing/fakeBridge";

const KEYS = 3;
const ROOM = 7;
const FILTER_SLOT = 40;
const ROOM_REVERB_SLOT = 41;
const MASTER_FILTER_SLOT = 42;
const CUTOFF = 1;
const WOBBLE_RATE = 3;
const WOBBLE_DEPTH = 4;
const WOBBLE_SHAPE = 5;
const MODE = 0;
const NO_SUCH_SLOT = 99;
const PLOT = 48;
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

  it("are labelled with the knob's own name first and the effect after it, so lanes of one effect differ from the first word", () => {
    const labelOf = (control: number) => kindOf(knobLane(FILTER_SLOT, control), project).label;

    expect([WOBBLE_RATE, WOBBLE_DEPTH, WOBBLE_SHAPE].map(labelOf)).toEqual(["Wobble Rate", "Wobble Depth", "Wobble Shape"]);
    expect(kindOf(cutoffLane, project)).toMatchObject({ label: "Cutoff", of: "Filter (SAW)" });
    expect(kindOf(knobLane(NO_SUCH_SLOT, 0), project)).toMatchObject({ label: "Knob", of: null });
    expect(kindOf(knobLane(ROOM_REVERB_SLOT, 1), project)).toMatchObject({ label: "Mix", of: "Room: Reverb (SAW)" });
    expect(wholeLabel(kindOf(knobLane(MASTER_FILTER_SLOT, CUTOFF), project))).toBe("Cutoff \u00b7 Master: Filter (SAW)");
  });

  it("mark the knob's top and bottom values in its own units", () => {
    expect(laneMarks(kindOf(cutoffLane, project), PLOT)).toEqual([
      { y: PLOT, words: "20 Hz", wraps: true },
      { y: 0, words: "20 kHz", wraps: true },
    ]);
    expect(laneMarks(kindOf(knobLane(ROOM_REVERB_SLOT, 1), project), PLOT)).toEqual([
      { y: PLOT, words: "0%", wraps: true },
      { y: 0, words: "100%", wraps: true },
    ]);
  });

  it("say where the knob is now in an empty lane, and how to start a curve", () => {
    const mix = knobLane(ROOM_REVERB_SLOT, 1);

    expect(emptyLaneHint(kindOf(mix, project), laneOf(project, KEYS, mix).own)).toBe("Now 40%. Click to add a point.");
  });

  it("put that hint just above the line it is about, or just under a line too near the top for it", () => {
    const HINT = 14;
    const CLEAR_OF_THE_LINE = 2;

    expect([hintTop(PLOT, HINT), hintTop(PLOT / 2, HINT), hintTop(HINT + CLEAR_OF_THE_LINE, HINT)]).toEqual([PLOT - HINT - CLEAR_OF_THE_LINE, PLOT / 2 - HINT - CLEAR_OF_THE_LINE, 0]);
    expect([hintTop(0, HINT), hintTop(HINT, HINT)]).toEqual([CLEAR_OF_THE_LINE, HINT + CLEAR_OF_THE_LINE]);
  });

  it("draw the line for where the knob is now inside the lane, whatever the knob says", () => {
    const kind = kindOf(cutoffLane, project);
    const OFF_THE_TOP = 1.4;
    const OFF_THE_BOTTOM = -1;

    expect([nowLineY(kind, 0.5, PLOT), nowLineY(kind, OFF_THE_TOP, PLOT), nowLineY(kind, OFF_THE_BOTTOM, PLOT)]).toEqual([PLOT / 2, 0, PLOT]);
  });

  it("read a point as its value first, then where it is", () => {
    expect(readoutWords({ tick: BAR, value: 0.5 }, kindOf(cutoffLane, project), meter)).toBe("632 Hz at 2.1.000");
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
    expect(automatedOf(cutoffLane, KEYS, project)).toEqual({ setting: "control", of: { strip: "track", track: KEYS }, slot: FILTER_SLOT, control: CUTOFF });
    expect(automatedOf(knobLane(MASTER_FILTER_SLOT, 0), null, project)).toEqual({ setting: "control", of: { strip: "master" }, slot: MASTER_FILTER_SLOT, control: 0 });
    expect(automatedOf(knobLane(99, 0), KEYS, project)).toBeNull();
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

  it("has a line for each name, labelled where the labels have room, the bottom and the top always", () => {
    const marks = laneMarks(kind, PLOT);

    expect(marks).toHaveLength(10);
    expect(marks.map((mark) => mark.words)).toEqual(["Off", null, null, "1/4", null, null, "1/4T", null, null, "1/8."]);
    expect([marks[0].y, marks[9].y]).toEqual([PLOT, 0]);
    expect(marks.some((mark) => mark.wraps)).toBe(false);
  });

  it("lets a label take two lines only when the next label is far enough away", () => {
    expect(laneMarks(kindOf(knobLane(FILTER_SLOT, MODE), project), PLOT)).toEqual([
      { y: PLOT, words: "Low-pass", wraps: true },
      { y: PLOT / 2, words: "Band-pass", wraps: true },
      { y: 0, words: "High-pass", wraps: true },
    ]);
    expect(laneMarks(kindOf(knobLane(FILTER_SLOT, WOBBLE_SHAPE), project), PLOT).map((mark) => [mark.words, mark.wraps])).toEqual([
      ["Sine", false],
      ["Triangle", false],
      ["Saw down", false],
      ["Square", false],
    ]);
  });

  it("keeps a knob that isn't stepped drawn as ramps", () => {
    expect(kindOf(cutoffLane, project).stepped).toBe(false);
    expect(laneLine(cutoff.curve, axis, kindOf(cutoffLane, project), HEIGHT)).toHaveLength(4);
  });
});

const LOWPASS_SLOT = 50;
const EQ_SLOT = 51;
const A_KNOB_TAKEN_AWAY = 7;
const KNOBS_OF_A_BIG_EQ = 40;
const BAND_3 = 2;
const BAND_9 = 8;
const ON_KEYS = { strip: "track", track: KEYS } as const;
const held = [{ tick: 0, value: 0.5 }];

const lowpassControls: EffectControl[] = [
  { id: 0, name: "Cutoff", unit: "Hz", least: 10, most: 21800, value: 1200, rest: 1200, valueNames: [], row: 0 },
  { id: 1, name: "Resonance", unit: "dB", least: -20, most: 40, value: 0, rest: 0, valueNames: [], row: 0 },
];
const eqControls: EffectControl[] = Array.from({ length: KNOBS_OF_A_BIG_EQ }, (_, band) => ({
  id: band,
  name: `Band ${band + 1} Gain`,
  unit: "dB",
  least: -24,
  most: 24,
  value: 0,
  rest: 0,
  valueNames: [],
  row: 0,
}));

const lowpass = (more: Partial<EffectKnobsView> = {}): EffectKnobsView => ({ ...effectKnobsOf(ON_KEYS, 0, LOWPASS_SLOT, "AULowpass (Apple)", lowpassControls), ...more });
const through = (...effectKnobs: EffectKnobsView[]) => ({ ...emptyProject, tracks: [track(KEYS, "Keys")], effectKnobs });

describe("a plugin's knobs in the lanes", () => {
  it("are offered and named as SAW's own effects' knobs are, in the plugin's units", () => {
    const open = through(lowpass());
    const kind = kindOf(knobLane(LOWPASS_SLOT, 0), open);

    expect(lanesFor(open, KEYS)).toEqual(["volume", "pan", knobLane(LOWPASS_SLOT, 0), knobLane(LOWPASS_SLOT, 1), "masterVolume"]);
    expect(kind.name).toBe("AULowpass (Apple) \u203a Cutoff");
    expect([kind.reads(0), kind.reads(1), kind.keptBecause]).toEqual(["10 Hz", "21.8 kHz", null]);
  });

  it("are kept and not played when the plugin is missing, each lane named by its knob's number and saying why", () => {
    const open = through(lowpass({ state: "missing", knobs: [knobNotOffered(0, held)] }));
    const kind = kindOf(knobLane(LOWPASS_SLOT, 0), open);

    expect(kind.name).toBe("AULowpass (Apple) \u203a Knob 0");
    expect(kind).toMatchObject({ label: "Knob 0", of: "AULowpass (Apple)" });
    expect(laneMarks(kind, PLOT)).toEqual([]);
    expect(kind.keptBecause).toBe("AULowpass (Apple) is missing: its curves are kept");
    expect(laneOf(open, KEYS, knobLane(LOWPASS_SLOT, 0)).curve).toEqual(held);
  });

  it("say the plugin isn't running when it didn't start or stopped", () => {
    const open = through(lowpass({ state: "notRunning", knobs: [knobNotOffered(0, held)] }));

    expect(kindOf(knobLane(LOWPASS_SLOT, 0), open).keptBecause).toBe("AULowpass (Apple) isn't running: its curves are kept");
  });

  it("say so on the one lane whose knob the plugin no longer offers, beside the knobs it still does", () => {
    const open = through(lowpass({ knobs: [...lowpass().knobs, knobNotOffered(A_KNOB_TAKEN_AWAY, held)] }));

    expect(kindOf(knobLane(LOWPASS_SLOT, A_KNOB_TAKEN_AWAY), open)).toMatchObject({
      name: "AULowpass (Apple) \u203a Knob 7",
      keptBecause: "The plugin no longer offers this knob: its curve is kept and not played",
    });
    expect(kindOf(knobLane(LOWPASS_SLOT, 0), open).keptBecause).toBeNull();
  });
});

describe("a named knob with more steps than the lane has room to rule", () => {
  const STEPS_OF_A_PROGRAM_KNOB = 128;
  const programs: EffectControl[] = [
    { id: 0, name: "Program", unit: "", least: 0, most: STEPS_OF_A_PROGRAM_KNOB - 1, value: 0, rest: 0, valueNames: Array.from({ length: STEPS_OF_A_PROGRAM_KNOB }, (_, step) => `P${step + 1}`), row: 0 },
  ];
  const open = { ...project, effectKnobs: [effectKnobsOf({ strip: "track", track: KEYS }, 0, FILTER_SLOT, "Sampler (Acme)", programs)] };

  it("has lines only for its bottom and top names, both labelled", () => {
    expect(laneMarks(kindOf(knobLane(FILTER_SLOT, 0), open), PLOT)).toEqual([
      { y: PLOT, words: "P1", wraps: true },
      { y: 0, words: "P128", wraps: true },
    ]);
  });
});

describe("the lanes' row for a plugin with many knobs", () => {
  const bigEq = (curves: Readonly<Record<number, typeof held>> = {}) => effectKnobsOf(ON_KEYS, 1, EQ_SLOT, "ACME EQ (ACME)", eqControls, curves);
  const aSwitch = (setting: string) => ({ type: "switch", setting });

  it("gives an effect of up to eight knobs a switch for each", () => {
    const row = laneRow(through(lowpass()), KEYS, []);

    expect(sawsFilterControls(0, 400, 0).length).toBeLessThanOrEqual(MOST_KNOB_SWITCHES);
    expect(row).toEqual(["volume", "pan", knobLane(LOWPASS_SLOT, 0), knobLane(LOWPASS_SLOT, 1), "masterVolume"].map(aSwitch));
  });

  it("shows switches only for a big effect's knobs that hold a curve or show a lane, and lists the rest in one menu after them", () => {
    const row = laneRow(through(lowpass(), bigEq({ [BAND_3]: held })), KEYS, [knobLane(EQ_SLOT, BAND_9)]);

    const more = row.find((each) => each.type === "more");
    expect(row.map((each) => (each.type === "switch" ? each.setting : `more:${each.slot}`))).toEqual([
      "volume",
      "pan",
      knobLane(LOWPASS_SLOT, 0),
      knobLane(LOWPASS_SLOT, 1),
      knobLane(EQ_SLOT, BAND_3),
      knobLane(EQ_SLOT, BAND_9),
      `more:${EQ_SLOT}`,
      "masterVolume",
    ]);
    expect(more).toMatchObject({ effect: "ACME EQ (ACME)" });
    expect(more?.type === "more" && more.lanes.length).toBe(KNOBS_OF_A_BIG_EQ - 2);
    expect(more?.type === "more" && more.lanes[0]).toEqual({ setting: knobLane(EQ_SLOT, 0), name: "Band 1 Gain" });
  });

  it("has no menu once every knob of a big effect is in the row", () => {
    const everyBand = Object.fromEntries(eqControls.map((knob) => [knob.id, held]));

    const row = laneRow(through(bigEq(everyBand)), KEYS, []);

    expect(row.filter((each) => each.type === "more")).toEqual([]);
    expect(row).toHaveLength(2 + KNOBS_OF_A_BIG_EQ + 1);
  });
});

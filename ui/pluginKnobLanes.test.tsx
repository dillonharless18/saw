import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { CurvePoint, EditCommand, EffectControl, EffectKnobsView, ProjectView } from "./bridge";
import { createFakeBridge, effectKnobsOf, knobNotOffered, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { GUTTER, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const LOWPASS = "au:aufx:lpas:appl";
const BIG_EQ = "au:aufx:bgeq:ACME";
const LOWPASS_SLOT = 30;
const EQ_SLOT = 31;
const CUTOFF = 0;
const A_KNOB_TAKEN_AWAY = 7;
const KNOBS_OF_A_BIG_EQ = 40;
const BAR = project.ticksPerBar;
const GRID_WIDTH = 768;
const PLOT_HEIGHT = 48;
const xOf = (tick: number) => GUTTER + (tick * GRID_WIDTH) / project.lengthTicks;
const ON_SYNTH = { strip: "track", track: SYNTH } as const;
const LOWPASS_LABEL = "AULowpass (Apple)";
const CUTOFF_LANE = `${LOWPASS_LABEL} \u203a Cutoff`;
const HERTZ_HALFWAY_THROUGH_THE_OCTAVES = "447 Hz";

const held: CurvePoint[] = [{ tick: 0, value: 0.5 }];

const lowpassControls: EffectControl[] = [
  { id: CUTOFF, name: "Cutoff", unit: "Hz", least: 10, most: 20000, value: 1200, rest: 1200, valueNames: [], row: 0 },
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

const lowpass = (curves: Readonly<Record<number, CurvePoint[]>> = {}, more: Partial<EffectKnobsView> = {}): EffectKnobsView => ({
  ...effectKnobsOf(ON_SYNTH, 0, LOWPASS_SLOT, LOWPASS_LABEL, lowpassControls, curves),
  ...more,
});

const through = (...effectKnobs: EffectKnobsView[]): ProjectView => ({
  ...project,
  tracks: [track(SYNTH, "Synth", { effects: [LOWPASS, BIG_EQ].slice(0, effectKnobs.length), effectsOn: effectKnobs.map(() => true) })],
  effectKnobs,
});

const curveEdits = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command) => command.type === "editCurve");

async function renderLanes(open: ProjectView) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const switches = () => screen.getByRole("toolbar", { name: "Show lanes" });
const switchNames = () => within(switches()).getAllByRole("button").map((button) => button.textContent);
const lane = (name: string) => screen.getByRole("group", { name: `${name} lane` });
const laneArea = (name: string) => lane(name).querySelector(".automation-lane-area") as HTMLElement;

async function show(name: string) {
  await act(async () => {
    fireEvent.click(within(switches()).getByRole("button", { name }));
  });
}

async function press(target: HTMLElement, at: { clientX: number; clientY: number }) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, ...at });
    fireEvent.mouseUp(window, { button: 0, ...at });
  });
}

describe("a plugin knob's lane", () => {
  it("is offered beside the track's own lanes, takes a click as a point at the knob's position, and reads it in the plugin's hertz", async () => {
    const { bridge } = await renderLanes(through(lowpass()));
    expect(switchNames()).toEqual(["Velocity", "Volume", "Pan", CUTOFF_LANE, `${LOWPASS_LABEL} \u203a Resonance`, "Master volume"]);
    await show(CUTOFF_LANE);

    await press(laneArea(CUTOFF_LANE), { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT / 2 });

    const of = { setting: "control", of: ON_SYNTH, slot: LOWPASS_SLOT, control: CUTOFF };
    expect(curveEdits(bridge)).toEqual([{ type: "editCurve", of, edit: { type: "add", tick: BAR, value: 0.5 } } as EditCommand]);
  });

  it("shows a point at the middle of the lane as the hertz the plugin is turned to there", async () => {
    await renderLanes(through(lowpass({ [CUTOFF]: held })));
    await show(CUTOFF_LANE);

    const points = within(lane(CUTOFF_LANE)).getAllByRole("button").filter((each) => each.classList.contains("automation-lane-point"));

    expect(points.map((point) => point.getAttribute("aria-label"))).toEqual([`${CUTOFF_LANE} point at 1.1.000: ${HERTZ_HALFWAY_THROUGH_THE_OCTAVES}`]);
  });
});

describe("a lane whose curve is kept and not played", () => {
  const KEPT_LANE = `${LOWPASS_LABEL} \u203a Knob ${CUTOFF}`;

  async function renderKept(effect: EffectKnobsView, name: string) {
    const rendered = await renderLanes(through(effect));
    await show(name);
    return rendered;
  }

  it("is greyed for a missing plugin, says why, shows its curve, and takes no click, key or Clear", async () => {
    const { bridge } = await renderKept(lowpass({}, { state: "missing", knobs: [knobNotOffered(CUTOFF, held)] }), KEPT_LANE);
    const kept = lane(KEPT_LANE);

    await press(laneArea(KEPT_LANE), { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT / 2 });
    fireEvent.keyDown(kept, { key: "Enter" });

    expect(kept.getAttribute("aria-disabled")).toBe("true");
    expect(kept.classList.contains("is-kept")).toBe(true);
    expect(within(kept).getByRole("note").textContent).toBe(`${LOWPASS_LABEL} is missing: its curves are kept`);
    expect([...kept.querySelectorAll(".automation-lane-label, .automation-lane-of")].map((each) => each.textContent)).toEqual([`Knob ${CUTOFF}`, LOWPASS_LABEL]);
    expect(kept.querySelectorAll(".automation-lane-mark-label")).toHaveLength(0);
    expect(within(kept).getAllByRole("img")).toHaveLength(held.length);
    expect(within(kept).queryByRole("button")).toBeNull();
    expect(curveEdits(bridge)).toEqual([]);
  });

  it("says the plugin isn't running when it didn't start or stopped", async () => {
    await renderKept(lowpass({}, { state: "notRunning", knobs: [knobNotOffered(CUTOFF, held)] }), KEPT_LANE);

    expect(within(lane(KEPT_LANE)).getByRole("note").textContent).toBe(`${LOWPASS_LABEL} isn't running: its curves are kept`);
  });

  it("is greyed for the one knob a running plugin no longer offers, while its other knobs' lanes still edit", async () => {
    const GONE_LANE = `${LOWPASS_LABEL} \u203a Knob ${A_KNOB_TAKEN_AWAY}`;
    const { bridge } = await renderKept(lowpass({}, { knobs: [...lowpass().knobs, knobNotOffered(A_KNOB_TAKEN_AWAY, held)] }), GONE_LANE);
    await show(CUTOFF_LANE);

    await press(laneArea(GONE_LANE), { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT / 2 });
    await press(laneArea(CUTOFF_LANE), { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT / 2 });

    expect(within(lane(GONE_LANE)).getByRole("note").textContent).toBe("The plugin no longer offers this knob: its curve is kept and not played");
    expect(curveEdits(bridge)).toHaveLength(1);
    expect(curveEdits(bridge)[0]).toMatchObject({ of: { control: CUTOFF } });
  });

  it("comes back to life when the plugin is read again", async () => {
    const { bridge } = await renderKept(lowpass({}, { state: "notRunning", knobs: [knobNotOffered(CUTOFF, held)] }), KEPT_LANE);

    act(() => bridge.editInPlugin(through(lowpass({ [CUTOFF]: held }))));

    expect(lane(CUTOFF_LANE).getAttribute("aria-disabled")).toBeNull();
    expect(within(lane(CUTOFF_LANE)).getByRole("button", { name: `Clear the ${CUTOFF_LANE} curve` })).toBeTruthy();
  });
});

describe("the lanes' row for a plugin with many knobs", () => {
  const BAND_3 = 2;
  const EQ_LABEL = "ACME EQ (ACME)";
  const bigEq = () => effectKnobsOf(ON_SYNTH, 1, EQ_SLOT, EQ_LABEL, eqControls, { [BAND_3]: held });
  const addALane = () => within(switches()).getByRole("combobox", { name: `${EQ_LABEL}: add a lane` });

  it("has switches for the knobs that hold a curve and one menu for the rest, which shows a lane and gives it a switch", async () => {
    const { user } = await renderLanes(through(lowpass(), bigEq()));
    expect(switchNames()).toEqual(["Velocity", "Volume", "Pan", CUTOFF_LANE, `${LOWPASS_LABEL} \u203a Resonance`, `${EQ_LABEL} \u203a Band 3 Gain`, "Master volume"]);
    expect(within(addALane()).getAllByRole("option")).toHaveLength(1 + KNOBS_OF_A_BIG_EQ - 1);

    await user.selectOptions(addALane(), "Band 9 Gain");

    expect(lane(`${EQ_LABEL} \u203a Band 9 Gain`)).toBeTruthy();
    expect(switchNames()).toContain(`${EQ_LABEL} \u203a Band 9 Gain`);
    expect(within(addALane()).queryByRole("option", { name: "Band 9 Gain" })).toBeNull();
  });
});

describe("a hand on a knob that follows a curve, in the plugin's own window", () => {
  const notice = () => screen.queryByRole("alert")?.textContent ?? null;

  it("is told in the notice line that the curve wins and how to change it", async () => {
    const { bridge } = await renderLanes(through(lowpass({ [CUTOFF]: held })));

    act(() => bridge.grabACurvedKnob("Cutoff follows its curve: edit or clear the curve to change it"));

    expect(notice()).toBe("Cutoff follows its curve: edit or clear the curve to change it");
    expect(screen.queryByRole("button", { name: "Restart" })).toBeNull();
  });
});

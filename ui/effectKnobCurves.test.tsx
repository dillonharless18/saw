import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { CurvePoint, EditCommand, ProjectView } from "./bridge";
import { SAWS_FILTER, SAWS_REVERB } from "./drawnEffects";
import { positionOf } from "./knobScale";
import { createFakeBridge, effectKnobsOf, sawsFilterControls, sawsReverbControls, track } from "./testing/fakeBridge";
import { renderLoaded, renderLoadedInMix } from "./testing/renderLoaded";
import { GUTTER, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const FILTER_SLOT = 30;
const MODE = 0;
const CUTOFF = 1;
const WOBBLE_RATE = 3;
const BAR = project.ticksPerBar;
const GRID_WIDTH = 768;
const LANE_HEIGHT = 48;
const xOf = (tick: number) => GUTTER + (tick * GRID_WIDTH) / project.lengthTicks;
const FILTER = { id: SAWS_FILTER, name: "Filter", maker: "SAW", kind: "Filter", drawn: true } as const;
const ON_SYNTH = { strip: "track", track: SYNTH } as const;
const CUTOFF_KNOB = { unit: "Hz", least: 20, most: 20000, logarithmic: true, valueNames: [] };
const MODE_KNOB = { unit: "", least: 0, most: 2, logarithmic: false, valueNames: ["Low-pass", "Band-pass", "High-pass"] };
const HIGH_PASS = 2;

const rising: CurvePoint[] = [
  { tick: 0, value: 0 },
  { tick: 2 * BAR, value: 1 },
];

function throughSawsFilter(curves: Readonly<Record<number, CurvePoint[]>> = {}, more: Partial<ProjectView> = {}): ProjectView {
  return {
    ...project,
    ...more,
    tracks: [track(SYNTH, "Synth", { effects: [SAWS_FILTER], effectsOn: [true] })],
    effectKnobs: [effectKnobsOf(ON_SYNTH, 0, FILTER_SLOT, "Filter (SAW)", sawsFilterControls(0, 400, 30), curves)],
  };
}

const control = (knob: number) => ({ setting: "control", of: ON_SYNTH, slot: FILTER_SLOT, control: knob });
const edit = (of: object, change: object): EditCommand => ({ type: "editCurve", of, edit: change }) as EditCommand;
const curveEdits = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command) => command.type === "editCurve");

describe("an effect knob's lane", () => {
  async function renderLanes(open: ProjectView = throughSawsFilter()) {
    const bridge = createFakeBridge(open);
    await renderLoaded(<App bridge={bridge} />);
    return { bridge, user: userEvent.setup() };
  }

  const switches = () => screen.getByRole("toolbar", { name: "Show automation lanes" });
  const laneSwitch = (name: string) => within(switches()).getByRole("button", { name });
  const lane = (name: string) => screen.getByRole("group", { name: `${name} lane` });
  const laneArea = (name: string) => lane(name).querySelector(".automation-lane-area") as HTMLElement;
  const CUTOFF_LANE = "Filter (SAW) \u203a Cutoff";
  const RATE_LANE = "Filter (SAW) \u203a Wobble Rate";

  async function show(name: string) {
    await act(async () => {
      fireEvent.click(laneSwitch(name));
    });
  }

  async function drawThrough(target: HTMLElement, path: readonly { clientX: number; clientY: number }[]) {
    await act(async () => {
      fireEvent.mouseDown(target, { button: 0, ...path[0] });
      for (const at of path.slice(1)) fireEvent.mouseMove(window, at);
      fireEvent.mouseUp(window, { button: 0, ...path[path.length - 1] });
    });
  }

  it("is offered for each of the Filter's knobs beside the track's own lanes", async () => {
    await renderLanes();

    const names = within(switches()).getAllByRole("button").map((button) => button.textContent);

    expect(names).toEqual([
      "Volume",
      "Pan",
      "Filter (SAW) \u203a Mode",
      CUTOFF_LANE,
      "Filter (SAW) \u203a Resonance",
      RATE_LANE,
      "Filter (SAW) \u203a Wobble Depth",
      "Filter (SAW) \u203a Wobble Shape",
      "Master volume",
    ]);
  });

  it("takes a click as a point at the knob's position, one undo step, read in hertz", async () => {
    const { bridge } = await renderLanes();
    await show(CUTOFF_LANE);

    await drawThrough(laneArea(CUTOFF_LANE), [{ clientX: xOf(BAR) + 2, clientY: LANE_HEIGHT / 2 }]);

    expect(curveEdits(bridge)).toEqual([edit(control(CUTOFF), { type: "add", tick: BAR, value: 0.5 })]);
  });

  it("shows its curve's points in the knob's units", async () => {
    await renderLanes(throughSawsFilter({ [CUTOFF]: rising }));
    await show(CUTOFF_LANE);

    const points = within(lane(CUTOFF_LANE)).getAllByRole("button").filter((each) => each.classList.contains("automation-lane-point"));

    expect(points.map((point) => point.getAttribute("aria-label"))).toEqual([`${CUTOFF_LANE} point at 1.1.000: 20 Hz`, `${CUTOFF_LANE} point at 3.1.000: 20 kHz`]);
  });

  it("draws a wobble with the Shape tool as one write, one undo step", async () => {
    const { bridge, user } = await renderLanes();
    await show(CUTOFF_LANE);
    await user.click(within(screen.getByRole("group", { name: "Automation tool" })).getByRole("button", { name: "Shape" }));
    await user.click(within(screen.getByRole("group", { name: "Shape" })).getByRole("button", { name: "Sine" }));

    await drawThrough(laneArea(CUTOFF_LANE), [
      { clientX: xOf(0) + 1, clientY: LANE_HEIGHT * 0.25 },
      { clientX: xOf(BAR), clientY: LANE_HEIGHT * 0.75 },
    ]);

    const edits = curveEdits(bridge);
    expect(edits).toHaveLength(1);
    expect(edits[0]).toMatchObject({ of: control(CUTOFF), edit: { type: "write" } });
    const values = (edits[0] as { edit: { points: CurvePoint[] } }).edit.points.map((point) => point.value);
    expect(Math.min(...values)).toBeGreaterThanOrEqual(0);
    expect(Math.max(...values)).toBeLessThanOrEqual(1);
    expect(new Set(values).size).toBeGreaterThan(1);
  });

  it("draws a straight sweep with the Line tool as one write, one undo step", async () => {
    const { bridge, user } = await renderLanes();
    await show(CUTOFF_LANE);
    await user.click(within(screen.getByRole("group", { name: "Automation tool" })).getByRole("button", { name: "Line" }));

    await drawThrough(laneArea(CUTOFF_LANE), [
      { clientX: xOf(0) + 1, clientY: LANE_HEIGHT },
      { clientX: xOf(BAR), clientY: 0 },
    ]);

    expect(curveEdits(bridge)).toEqual([edit(control(CUTOFF), { type: "write", points: [{ tick: 0, value: 0 }, { tick: BAR, value: 1 }] })]);
  });

  it("takes a value typed in hertz for a point, as one edit", async () => {
    const { bridge } = await renderLanes(throughSawsFilter({ [CUTOFF]: rising }));
    await show(CUTOFF_LANE);
    const first = within(lane(CUTOFF_LANE)).getByRole("button", { name: `${CUTOFF_LANE} point at 1.1.000: 20 Hz` });

    await act(async () => {
      fireEvent.contextMenu(first, { clientX: 100, clientY: 100 });
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "Set value\u2026" }));
    });
    const form = screen.getByRole("dialog", { name: /^Set the Filter \(SAW\) \u203a Cutoff point at 1\.1\.000/ });
    await act(async () => {
      fireEvent.change(within(form).getByRole("textbox", { name: "Value" }), { target: { value: "1 kHz" } });
      fireEvent.click(within(form).getByRole("button", { name: "Set" }));
    });

    const edits = curveEdits(bridge);
    expect(edits).toHaveLength(1);
    expect(edits[0]).toMatchObject({ of: control(CUTOFF), edit: { type: "move", fromTick: 0, tick: 0 } });
    expect((edits[0] as { edit: { value: number } }).edit.value).toBeCloseTo(positionOf(CUTOFF_KNOB, 1000), 4);
  });

  it("holds a stepped knob's points on its names and draws it as steps", async () => {
    const { bridge } = await renderLanes(throughSawsFilter({ [WOBBLE_RATE]: rising }));
    await show(RATE_LANE);

    await drawThrough(laneArea(RATE_LANE), [{ clientX: xOf(BAR) + 2, clientY: LANE_HEIGHT * 0.45 }]);

    expect(curveEdits(bridge)).toEqual([edit(control(WOBBLE_RATE), { type: "add", tick: BAR, value: Number((5 / 9).toFixed(6)) })]);
    const line = (lane(RATE_LANE).querySelector(".automation-lane-curve")?.getAttribute("points")?.split(" ") ?? []).map((xy) => xy.split(",").map(Number));
    const everyName = 10;
    expect(new Set(line.map(([, y]) => y)).size).toBe(everyName);
    line.slice(1).forEach(([x, y], place) => expect(x === line[place][0] || y === line[place][1]).toBe(true));
  });

  it("is hidden again from its switch", async () => {
    await renderLanes();
    await show(CUTOFF_LANE);
    await show(CUTOFF_LANE);

    expect(screen.queryByRole("group", { name: `${CUTOFF_LANE} lane` })).toBeNull();
  });

  it("goes when its effect is taken off the track, and comes back with it", async () => {
    const { bridge } = await renderLanes();
    await show(CUTOFF_LANE);

    await act(async () => bridge.editInPlugin({ ...throughSawsFilter(), effectKnobs: [], tracks: [track(SYNTH, "Synth")] }));
    expect(within(switches()).queryByRole("button", { name: CUTOFF_LANE })).toBeNull();

    await act(async () => bridge.editInPlugin(throughSawsFilter()));
    expect(screen.getByRole("group", { name: `${CUTOFF_LANE} lane` })).toBeTruthy();
  });
});

describe("SAW's Reverb's window with a curve on a knob", () => {
  it("greys the Mix knob and says it follows its curve", async () => {
    const REVERB = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb", drawn: true } as const;
    const bridge = createFakeBridge({
      ...project,
      arrangement: "mix",
      tracks: [track(SYNTH, "Synth", { effects: [SAWS_REVERB], effectsOn: [true] })],
      effectKnobs: [effectKnobsOf(ON_SYNTH, 0, FILTER_SLOT, "Reverb (SAW)", sawsReverbControls(50, 40), { 1: [{ tick: 0, value: 0.75 }] })],
    });
    bridge.pluginsView = { scanning: false, found: [], effects: [REVERB], notRunning: [] };
    await renderLoadedInMix(<App bridge={bridge} />);
    const strip = within(screen.getByRole("region", { name: "Mixer" })).getByRole("group", { name: "Synth strip" });
    await userEvent.setup().click(within(strip).getByRole("button", { name: "Synth: open effect 1, Reverb (SAW)" }));
    const window = within(await screen.findByRole("dialog", { name: "Synth: Reverb" }));

    const mix = window.getByRole("slider", { name: "Synth: Reverb: Mix" });
    expect(mix.classList.contains("slider-set-elsewhere")).toBe(true);
    expect(mix.getAttribute("aria-valuetext")).toBe("75%");
    expect(window.getByText("Mix follows its curve: edit or clear the curve to change it.")).toBeTruthy();
    expect(window.getByRole("slider", { name: "Synth: Reverb: Size" }).classList.contains("slider-set-elsewhere")).toBe(false);
  });
});

describe("SAW's Filter's window with a curve on a knob", () => {
  async function renderWindow(curves: Readonly<Record<number, CurvePoint[]>>) {
    const bridge = createFakeBridge(throughSawsFilter(curves, { arrangement: "mix" }));
    bridge.pluginsView = { scanning: false, found: [], effects: [FILTER], notRunning: [] };
    await renderLoadedInMix(<App bridge={bridge} />);
    const user = userEvent.setup();
    const strip = within(screen.getByRole("region", { name: "Mixer" })).getByRole("group", { name: "Synth strip" });
    await user.click(within(strip).getByRole("button", { name: "Synth: open effect 1, Filter (SAW)" }));
    const window = within(await screen.findByRole("dialog", { name: "Synth: Filter" }));
    return { bridge, user, window };
  }

  const playheadAt = (bridge: ReturnType<typeof createFakeBridge>, tick: number) => act(async () => bridge.emitPlayhead(tick));

  it("greys the knob, says it follows its curve, and moves it with the playhead", async () => {
    const { bridge, window } = await renderWindow({ [CUTOFF]: rising });
    const cutoff = window.getByRole("slider", { name: "Synth: Filter: Cutoff" });

    expect(cutoff.classList.contains("slider-set-elsewhere")).toBe(true);
    expect(cutoff.getAttribute("aria-readonly")).toBe("true");
    expect(cutoff.getAttribute("aria-valuetext")).toBe("20 Hz");
    expect(cutoff.getAttribute("title")).toBe("Cutoff follows its curve: 20 Hz here. Edit or clear the curve to change it.");
    expect(window.getByText("Cutoff follows its curve: edit or clear the curve to change it.")).toBeTruthy();

    await playheadAt(bridge, BAR);

    expect(cutoff.getAttribute("aria-valuetext")).toBe("632 Hz");
    expect(window.getByRole("slider", { name: "Synth: Filter: Resonance" }).classList.contains("slider-set-elsewhere")).toBe(false);
  });

  it("can't be turned by hand while the curve drives it", async () => {
    const { bridge, user, window } = await renderWindow({ [CUTOFF]: rising });
    const cutoff = window.getByRole("slider", { name: "Synth: Filter: Cutoff" });

    cutoff.focus();
    await user.keyboard("{ArrowUp}");
    await act(async () => {
      fireEvent.mouseDown(cutoff, { button: 0, clientY: 300 });
      fireEvent.mouseMove(globalThis.window, { buttons: 1, clientY: 200 });
    });

    expect(bridge.dragEffectControlCalls).toEqual([]);
  });

  it("shows a Mode with a curve chosen by it, its switches off for the hand", async () => {
    const { bridge, user, window } = await renderWindow({ [MODE]: [{ tick: 0, value: positionOf(MODE_KNOB, HIGH_PASS) }] });
    const mode = window.getByRole("group", { name: "Synth: Filter: Mode" });

    expect(within(mode).getAllByRole("button", { pressed: true }).map((button) => button.textContent)).toEqual(["High-pass"]);
    await user.click(within(mode).getByRole("button", { name: "Low-pass" }));

    expect(bridge.dragEffectControlCalls).toEqual([]);
    expect(window.getByText("Mode follows its curve: edit or clear the curve to change it.")).toBeTruthy();
  });
});

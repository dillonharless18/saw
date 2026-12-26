import { act, cleanup, fireEvent, screen, waitFor, within, type BoundFunctions, type queries } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { PluginsView, ProjectView } from "./bridge";
import { SAWS_FILTER, SAWS_REVERB } from "./drawnEffects";
import { frequencyInWords, hzAtStep } from "./frequencyScale";
import { KNOB_TRAVEL_PX } from "./sliderSteps";
import { createFakeBridge, sawsFilterControls, sawsReverbControls, track } from "./testing/fakeBridge";
import { renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false } as const;
const REVERB = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb", drawn: true } as const;
const found: PluginsView = { scanning: false, found: [], effects: [REVERB, LOWPASS], notRunning: [] };
const SYNTH = { strip: "track", track: 1 } as const;

const throughSawsReverb: ProjectView = {
  ...project,
  arrangement: "mix",
  tracks: [track(1, "Synth", { effects: [LOWPASS.id, SAWS_REVERB], effectsOn: [true, true] }), track(2, "Bass", { sound: "bass" })],
};

async function renderApp(start: ProjectView = throughSawsReverb) {
  const bridge = createFakeBridge(start);
  bridge.pluginsView = found;
  bridge.drawnControls.set(`${JSON.stringify(SYNTH)}:1`, sawsReverbControls(30, 20));
  await renderLoadedInMix(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const strip = (name: string) => within(screen.getByRole("region", { name: "Mixer" })).getByRole("group", { name: `${name} strip` });
const reverbWindow = () => screen.queryByRole("dialog", { name: "Synth: Reverb" });

async function opened(app: Awaited<ReturnType<typeof renderApp>>) {
  await app.user.click(within(strip("Synth")).getByRole("button", { name: "Synth: open effect 2, Reverb (SAW)" }));
  return within(await screen.findByRole("dialog", { name: "Synth: Reverb" }));
}

describe("SAW's Reverb's window", () => {
  it("opens from its slot, drawn by SAW, with a Size and a Mix knob where they are now", async () => {
    const app = await renderApp();

    const window = await opened(app);

    expect(app.bridge.openEffectWindowCalls).toEqual([]);
    expect(window.getByRole("slider", { name: "Synth: Reverb: Size" }).getAttribute("aria-valuetext")).toBe("30");
    expect(window.getByRole("slider", { name: "Synth: Reverb: Mix" }).getAttribute("aria-valuetext")).toBe("20%");
    expect(window.getAllByRole("slider")).toHaveLength(2);
  });

  it("leaves a plugin's slot opening the plugin's own window", async () => {
    const app = await renderApp();

    await app.user.click(within(strip("Synth")).getByRole("button", { name: "Synth: open effect 1, AULowpass (Apple)" }));

    expect(app.bridge.openEffectWindowCalls).toEqual([[SYNTH, 0]]);
    expect(reverbWindow()).toBeNull();
  });

  it("is heard as a knob is dragged, and the drag is one undo step", async () => {
    const app = await renderApp();
    const mix = (await opened(app)).getByRole("slider", { name: "Synth: Reverb: Mix" });

    await act(async () => {
      fireEvent.mouseDown(mix, { button: 0, clientY: 300 });
    });
    for (const travelled of [KNOB_TRAVEL_PX / 10, KNOB_TRAVEL_PX / 5]) {
      await act(async () => {
        fireEvent.mouseMove(window, { buttons: 1, clientY: 300 - travelled });
      });
    }
    await waitFor(() => expect(app.bridge.dragEffectControlCalls.at(-1)).toEqual([SYNTH, 1, 1, 40]));
    expect(app.bridge.endDragCalls).toBe(0);
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0 });
    });

    await waitFor(() => expect(app.bridge.endDragCalls).toBe(1));
    await waitFor(() => expect(screen.getByRole("slider", { name: "Synth: Reverb: Mix" }).getAttribute("aria-valuetext")).toBe("40%"));
  });

  it("takes an arrow key as one undo step", async () => {
    const app = await renderApp();
    const size = (await opened(app)).getByRole("slider", { name: "Synth: Reverb: Size" });

    size.focus();
    await app.user.keyboard("{ArrowUp}");

    await waitFor(() => expect(app.bridge.endDragCalls).toBe(1));
    expect(app.bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 0, 31]]);
  });

  it("puts a knob back to where SAW's Reverb starts on an Option-click", async () => {
    const app = await renderApp();
    const mix = (await opened(app)).getByRole("slider", { name: "Synth: Reverb: Mix" });

    await act(async () => {
      fireEvent.mouseDown(mix, { button: 0, altKey: true, clientY: 300 });
    });

    await waitFor(() => expect(app.bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 1, 40]]));
  });

  it("closes from its × and with Escape", async () => {
    const app = await renderApp();
    const window = await opened(app);

    await app.user.click(window.getByRole("button", { name: "Close Synth: Reverb" }));
    expect(reverbWindow()).toBeNull();

    await opened(app);
    await app.user.keyboard("{Escape}");
    expect(reverbWindow()).toBeNull();
  });

  it("follows a change made elsewhere, such as an undo or Claude's", async () => {
    const app = await renderApp();
    await opened(app);

    app.bridge.drawnControls.set(`${JSON.stringify(SYNTH)}:1`, sawsReverbControls(75, 60));
    act(() => app.bridge.editInPlugin({ ...throughSawsReverb, unsaved: true }));

    await waitFor(() => expect(screen.getByRole("slider", { name: "Synth: Reverb: Size" }).getAttribute("aria-valuetext")).toBe("75"));
    expect(screen.getByRole("slider", { name: "Synth: Reverb: Mix" }).getAttribute("aria-valuetext")).toBe("60%");
  });

  it("closes when SAW's Reverb is no longer in its place", async () => {
    const app = await renderApp();
    await opened(app);

    act(() => app.bridge.editInPlugin({ ...throughSawsReverb, tracks: [track(1, "Synth", { effects: [LOWPASS.id] }), track(2, "Bass", { sound: "bass" })] }));

    await waitFor(() => expect(reverbWindow()).toBeNull());
  });
});

const FILTER = { id: SAWS_FILTER, name: "Filter", maker: "SAW", kind: "Filter", drawn: true } as const;
const CUTOFF_SPAN = { least: 20, most: 20000 };
const HIGH_PASS = 2;
const EIGHTHS = 4;
const SQUARE = 3;

const throughSawsFilter: ProjectView = {
  ...project,
  arrangement: "mix",
  tracks: [track(1, "Synth", { effects: [LOWPASS.id, SAWS_FILTER], effectsOn: [true, true] }), track(2, "Bass", { sound: "bass" })],
};

async function renderWithSawsFilter() {
  const bridge = createFakeBridge(throughSawsFilter);
  bridge.pluginsView = { ...found, effects: [REVERB, FILTER, LOWPASS] };
  bridge.drawnControls.set(`${JSON.stringify(SYNTH)}:1`, sawsFilterControls(HIGH_PASS, 400, 30, [EIGHTHS, 70, SQUARE]));
  await renderLoadedInMix(<App bridge={bridge} />);
  const user = userEvent.setup();
  await user.click(within(strip("Synth")).getByRole("button", { name: "Synth: open effect 2, Filter (SAW)" }));
  const window = within(await screen.findByRole("dialog", { name: "Synth: Filter" }));
  return { bridge, user, window };
}

const pressed = (window: BoundFunctions<typeof queries>) => window.getAllByRole("button", { pressed: true }).map((button: HTMLElement) => button.textContent);

describe("SAW's Filter's window", () => {
  it("opens from its slot, drawn by SAW, with its Mode, a Cutoff knob in hertz, a Resonance knob and the wobble's three knobs", async () => {
    const { bridge, window } = await renderWithSawsFilter();

    expect(bridge.openEffectWindowCalls).toEqual([]);
    expect(window.getByRole("group", { name: "Synth: Filter: Mode" })).toBeTruthy();
    expect(pressed(window)).toEqual(["High-pass"]);
    expect(window.getByRole("slider", { name: "Synth: Filter: Cutoff" }).getAttribute("aria-valuetext")).toBe("400 Hz");
    expect(window.getByRole("slider", { name: "Synth: Filter: Resonance" }).getAttribute("aria-valuetext")).toBe("30");
    expect(window.getAllByRole("slider").map((knob: HTMLElement) => [knob.getAttribute("aria-label"), knob.getAttribute("aria-valuetext")])).toEqual([
      ["Synth: Filter: Cutoff", "400 Hz"],
      ["Synth: Filter: Resonance", "30"],
      ["Synth: Filter: Wobble Rate", "1/8"],
      ["Synth: Filter: Wobble Depth", "70"],
      ["Synth: Filter: Wobble Shape", "Square"],
    ]);
  });

  it("lays the wobble's three knobs in a row of their own under the Cutoff and Resonance", async () => {
    const { window } = await renderWithSawsFilter();
    const rowOf = (name: string) => window.getByRole("slider", { name: `Synth: Filter: ${name}` }).closest(".drawn-window-knobs");

    expect(rowOf("Resonance")).toBe(rowOf("Cutoff"));
    expect(rowOf("Wobble Depth")).toBe(rowOf("Wobble Rate"));
    expect(rowOf("Wobble Shape")).toBe(rowOf("Wobble Rate"));
    expect(rowOf("Wobble Rate")).not.toBe(rowOf("Cutoff"));
    expect(rowOf("Cutoff")?.compareDocumentPosition(rowOf("Wobble Rate") as Node)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(window.getAllByRole("group").map((group: HTMLElement) => group.getAttribute("aria-label"))).toEqual(["Synth: Filter: Mode"]);
  });

  it("lays both rows of knobs on the same three columns, each row from the left", async () => {
    const { window } = await renderWithSawsFilter();
    const body = window.getByRole("slider", { name: "Synth: Filter: Cutoff" }).closest(".drawn-window-body") as HTMLElement;
    const placeInRow = (name: string) => {
      const knob = window.getByRole("slider", { name: `Synth: Filter: ${name}` }).closest(".drawn-knob") as HTMLElement;
      return [...(knob.parentElement as HTMLElement).children].indexOf(knob);
    };

    expect(body.style.getPropertyValue("--knob-columns")).toBe("3");
    expect(["Cutoff", "Resonance", "Wobble Rate", "Wobble Depth", "Wobble Shape"].map(placeInRow)).toEqual([0, 1, 0, 1, 2]);
    expect(declares(".drawn-window-knobs", "grid-template-columns", "repeat\\(var\\(--knob-columns\\), var\\(--knob-column\\)\\)")).toBe(true);
  });

  it("steps the Wobble Rate and Shape through their names by keys, each press one undo step", async () => {
    const { bridge, user, window } = await renderWithSawsFilter();
    const rate = window.getByRole("slider", { name: "Synth: Filter: Wobble Rate" });
    const shape = window.getByRole("slider", { name: "Synth: Filter: Wobble Shape" });

    rate.focus();
    await user.keyboard("{ArrowDown}");
    await waitFor(() => expect(rate.getAttribute("aria-valuetext")).toBe("1/4"));
    await user.keyboard("{End}");
    await waitFor(() => expect(rate.getAttribute("aria-valuetext")).toBe("1/8."));
    shape.focus();
    await user.keyboard("{Home}");
    await waitFor(() => expect(shape.getAttribute("aria-valuetext")).toBe("Sine"));

    expect(bridge.dragEffectControlCalls).toEqual([
      [SYNTH, 1, 3, 3],
      [SYNTH, 1, 3, 9],
      [SYNTH, 1, 5, 0],
    ]);
    expect(bridge.endDragCalls).toBe(3);
  });

  it("puts the Wobble Rate back to Off on an Option-click", async () => {
    const { bridge, window } = await renderWithSawsFilter();

    await act(async () => {
      fireEvent.mouseDown(window.getByRole("slider", { name: "Synth: Filter: Wobble Rate" }), { button: 0, altKey: true, clientY: 300 });
    });

    await waitFor(() => expect(bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 3, 0]]));
  });

  it("takes a Mode chosen as one undo step", async () => {
    const { bridge, user, window } = await renderWithSawsFilter();

    await user.click(window.getByRole("button", { name: "Band-pass" }));

    await waitFor(() => expect(bridge.endDragCalls).toBe(1));
    expect(bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 0, 1]]);
    await waitFor(() => expect(pressed(window)).toEqual(["Band-pass"]));
  });

  it("sends nothing when the Mode already chosen is chosen again", async () => {
    const { bridge, user, window } = await renderWithSawsFilter();

    await user.click(window.getByRole("button", { name: "High-pass" }));

    expect(bridge.dragEffectControlCalls).toEqual([]);
  });

  it("sweeps the Cutoff on a logarithmic scale as it is dragged, and the drag is one undo step", async () => {
    const { bridge, window } = await renderWithSawsFilter();
    const cutoff = window.getByRole("slider", { name: "Synth: Filter: Cutoff" });

    await act(async () => {
      fireEvent.mouseDown(cutoff, { button: 0, clientY: 300 });
    });
    for (const travelled of [KNOB_TRAVEL_PX / 10, KNOB_TRAVEL_PX / 2]) {
      await act(async () => {
        fireEvent.mouseMove(document, { buttons: 1, clientY: 300 - travelled });
      });
    }
    await waitFor(() => expect(bridge.dragEffectControlCalls.map(([, , control, hz]) => [control, hz])).toEqual([[1, hzAtStep(CUTOFF_SPAN, 53)], [1, hzAtStep(CUTOFF_SPAN, 93)]]));
    expect(bridge.endDragCalls).toBe(0);
    await act(async () => {
      fireEvent.mouseUp(document, { button: 0 });
    });

    await waitFor(() => expect(bridge.endDragCalls).toBe(1));
    await waitFor(() => expect(window.getByRole("slider", { name: "Synth: Filter: Cutoff" }).getAttribute("aria-valuetext")).toBe("12.3 kHz"));
  });

  it("steps the Cutoff by keys as the Reverb's knobs step, each press one undo step", async () => {
    const { bridge, user, window } = await renderWithSawsFilter();
    const cutoff = window.getByRole("slider", { name: "Synth: Filter: Cutoff" });

    const shows = (hz: number) => waitFor(() => expect(cutoff.getAttribute("aria-valuetext")).toBe(frequencyInWords(hz)));

    cutoff.focus();
    await user.keyboard("{ArrowUp}");
    await shows(hzAtStep(CUTOFF_SPAN, 44));
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    await shows(hzAtStep(CUTOFF_SPAN, 34));
    await user.keyboard("{End}");
    await shows(20000);

    expect(bridge.endDragCalls).toBe(3);

    expect(bridge.dragEffectControlCalls).toEqual([
      [SYNTH, 1, 1, hzAtStep(CUTOFF_SPAN, 44)],
      [SYNTH, 1, 1, hzAtStep(CUTOFF_SPAN, 34)],
      [SYNTH, 1, 1, 20000],
    ]);
  });

  it("puts the Cutoff back fully open on an Option-click", async () => {
    const { bridge, window } = await renderWithSawsFilter();

    await act(async () => {
      fireEvent.mouseDown(window.getByRole("slider", { name: "Synth: Filter: Cutoff" }), { button: 0, altKey: true, clientY: 300 });
    });

    await waitFor(() => expect(bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 1, 20000]]));
  });

  it("closes when another effect SAW draws takes its place, rather than turning into that one's window", async () => {
    const { bridge } = await renderWithSawsFilter();

    act(() => bridge.editInPlugin({ ...throughSawsFilter, tracks: [track(1, "Synth", { effects: [SAWS_REVERB, SAWS_FILTER], effectsOn: [true, true] }), track(2, "Bass", { sound: "bass" })] }));
    act(() => bridge.editInPlugin({ ...throughSawsFilter, tracks: [track(1, "Synth", { effects: [SAWS_REVERB, SAWS_REVERB], effectsOn: [true, true] }), track(2, "Bass", { sound: "bass" })] }));

    await waitFor(() => expect(screen.queryByRole("dialog", { name: /^Synth: / })).toBeNull());
  });

  it("follows Claude's change to its Mode, Cutoff, Resonance and wobble", async () => {
    const { bridge, window } = await renderWithSawsFilter();

    bridge.drawnControls.set(`${JSON.stringify(SYNTH)}:1`, sawsFilterControls(0, 1500, 60, [7, 25, 1]));
    act(() => bridge.editInPlugin({ ...throughSawsFilter, unsaved: true }));

    await waitFor(() => expect(window.getByRole("slider", { name: "Synth: Filter: Cutoff" }).getAttribute("aria-valuetext")).toBe("1.5 kHz"));
    expect(window.getByRole("slider", { name: "Synth: Filter: Resonance" }).getAttribute("aria-valuetext")).toBe("60");
    expect(pressed(window)).toEqual(["Low-pass"]);
    expect(window.getByRole("slider", { name: "Synth: Filter: Wobble Rate" }).getAttribute("aria-valuetext")).toBe("1/8T");
    expect(window.getByRole("slider", { name: "Synth: Filter: Wobble Depth" }).getAttribute("aria-valuetext")).toBe("25");
    expect(window.getByRole("slider", { name: "Synth: Filter: Wobble Shape" }).getAttribute("aria-valuetext")).toBe("Triangle");
  });
});

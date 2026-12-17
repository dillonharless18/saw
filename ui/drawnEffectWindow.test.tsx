import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { PluginsView, ProjectView } from "./bridge";
import { SAWS_REVERB } from "./drawnEffects";
import { KNOB_TRAVEL_PX } from "./sliderSteps";
import { createFakeBridge, sawsReverbControls, track } from "./testing/fakeBridge";
import { renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter" } as const;
const REVERB = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb" } as const;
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

    await waitFor(() => expect(app.bridge.dragEffectControlCalls).toEqual([[SYNTH, 1, 1, 50]]));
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

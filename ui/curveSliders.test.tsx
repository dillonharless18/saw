import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { CurvePoint, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, GUTTER, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BAR = project.ticksPerBar;
const BAR_1 = 0;
const BAR_2 = BAR;
const HALF_WAY_THROUGH_BAR_2 = BAR + BAR / 2;
const BAR_3 = 2 * BAR;
const SLIDER_WIDTH = 200;
const A_WAY_INTO_THE_RULER_PX = 500;

const ramp = (from: number, to: number): CurvePoint[] => [
  { tick: BAR_2, value: from },
  { tick: BAR_3, value: to },
];

const withSynth = (settings: Parameters<typeof track>[2] = {}, more: Partial<ProjectView> = {}): ProjectView => ({
  ...project,
  ...more,
  tracks: [track(SYNTH, "Synth", settings)],
});

async function renderApp(open: ProjectView) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const slider = (name: string) => within(trackList()).getByRole("slider", { name });
const shown = (name: string) => Number(slider(name).getAttribute("aria-valuenow"));
const playheadAt = (bridge: ReturnType<typeof createFakeBridge>, tick: number) => act(async () => bridge.emitPlayhead(tick));

function laidOut(name: string) {
  const element = slider(name);
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const dragAcross = (name: string, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(name), { button: 0, clientX: SLIDER_WIDTH / 4, ...init });
    fireEvent.mouseMove(window, { buttons: 1, clientX: SLIDER_WIDTH / 2 });
    fireEvent.mouseUp(window);
  });
const pressKey = (name: string, key: string) =>
  act(async () => {
    fireEvent.keyDown(slider(name), { key });
  });

function sent(bridge: ReturnType<typeof createFakeBridge>) {
  return { live: bridge.dragCalls.length, ends: bridge.endDragCalls, settings: bridge.trackSettingCalls.length };
}
const NO_CALLS = { live: 0, ends: 0, settings: 0 };

describe("a slider whose setting has a curve", () => {
  it("shows the curve's value at the playhead as it moves", async () => {
    const { bridge } = await renderApp(
      withSynth(
        { volume: 1, volumeCurve: ramp(0, 1), pan: 0, panCurve: ramp(-100, 100), reverbSend: 0, reverbSendCurve: ramp(100, 0) },
        { masterVolume: 100, masterVolumeCurve: ramp(100, 20) },
      ),
    );
    const all = () => [shown("Synth: volume"), shown("Synth: pan"), shown("Synth: reverb send"), shown("Master: volume")];

    await playheadAt(bridge, BAR_1);
    expect(all()).toEqual([0, -100, 100, 100]);

    await playheadAt(bridge, HALF_WAY_THROUGH_BAR_2);
    expect(all()).toEqual([50, 0, 50, 60]);

    await playheadAt(bridge, BAR_3);
    expect(all()).toEqual([100, 100, 0, 20]);
  });

  it("shows the curve's value where a seek puts the playhead", async () => {
    const acrossTheSong: CurvePoint[] = [
      { tick: BAR_1, value: 0 },
      { tick: project.lengthTicks, value: 1 },
    ];
    const { bridge } = await renderApp(withSynth({ volumeCurve: acrossTheSong }));
    expect(shown("Synth: volume")).toBe(0);

    await click(screen.getByLabelText("Ruler"), { clientX: GUTTER + A_WAY_INTO_THE_RULER_PX });

    const [sought] = bridge.seekCalls;
    expect(sought).toBeGreaterThan(BAR_1);
    expect(shown("Synth: volume")).toBe(Math.round((100 * sought) / project.lengthTicks));
  });

  it("can't be dragged, stepped with the keys or put back with Option-click", async () => {
    const { bridge } = await renderApp(
      withSynth({ volumeCurve: ramp(0.5, 0.5), panCurve: ramp(-40, -40), reverbSendCurve: ramp(30, 30) }, { masterVolumeCurve: ramp(70, 70) }),
    );
    const names = ["Synth: volume", "Synth: pan", "Synth: reverb send", "Master: volume"];

    for (const name of names) {
      await dragAcross(name);
      await dragAcross(name, { altKey: true });
      await pressKey(name, "ArrowRight");
      await pressKey(name, "Home");
    }

    expect(sent(bridge)).toEqual(NO_CALLS);
    expect(names.map(shown)).toEqual([50, -40, 30, 70]);
  });

  it("says in its tooltip that the curve sets it, and is read-only", async () => {
    await renderApp(withSynth({ panCurve: ramp(-40, -40) }, { masterVolumeCurve: ramp(70, 70) }));

    expect(slider("Synth: pan").getAttribute("title")).toBe("Synth’s pan follows its curve: L40 here. Clear the curve to set it by hand.");
    expect(slider("Master: volume").getAttribute("title")).toBe("The master volume follows its curve: −6.2 dB here. Clear the curve to set it by hand.");
    expect(slider("Synth: pan").getAttribute("aria-readonly")).toBe("true");
    expect(slider("Synth: volume").getAttribute("aria-readonly")).toBeNull();
  });
});

describe("clearing the curve", () => {
  it("gives the slider back: it shows its own value and can be dragged again", async () => {
    const { bridge, user } = await renderApp(withSynth({ volume: 0.8, volumeCurve: ramp(0.2, 0.2) }));
    expect(shown("Synth: volume")).toBe(20);
    expect(slider("Synth: volume").getAttribute("aria-readonly")).toBe("true");
    bridge.respondHistory = () => ({ project: withSynth({ volume: 0.8 }), notes: [] });

    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(shown("Synth: volume")).toBe(80));
    expect(slider("Synth: volume").getAttribute("aria-readonly")).toBeNull();
    expect(slider("Synth: volume").getAttribute("title")).toBe("Synth’s volume: all the way up is as written. Option-click to put it back there.");
    await dragAcross("Synth: volume");
    expect(sent(bridge).settings).toBeGreaterThan(0);
  });
});

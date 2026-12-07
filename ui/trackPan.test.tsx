// Seam: each track row's pan slider, through the UI.
//
// The bridge is faked at the IPC boundary: its `dragSetting` plays the core
// panning a track live during a drag, `endDrag` keeps the drag as one undo
// step, and `applyCommand` takes an arrow key's or an Option-click's step.

import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SLIDER_END_INSET } from "./Slider";
import type { EditCommand, ProjectView } from "./bridge";
import { askClaudeAndLeaveTheBox } from "./testing/askClaude";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { discardPrompt, letTheAppTakeInTheAnswer, WROTE, writeCall } from "./testing/discardPrompt";
import { renderLoaded } from "./testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SLIDER_WIDTH = 200;
const SYNTH = 1;
const HATS = 2;

const withHats = (hatsPan = 0): ProjectView => ({
  ...project,
  tracks: [track(SYNTH, "Synth"), track(HATS, "Hats", { sound: "drums", pan: hatsPan })],
});

const pannedFrom = (pan: number) => (command: EditCommand) => ({
  project: withHats(command.type === "setTrackPan" ? command.pan : pan),
  notes: [],
});

async function renderApp(open: ProjectView = withHats()) {
  const bridge = createFakeBridge(open);
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const hatsPan = () => within(trackList()).getByRole("slider", { name: "Hats: pan" });
const position = () => Number(hatsPan().getAttribute("aria-valuenow"));
const readout = () => hatsPan().getAttribute("aria-valuetext");

function laidOut() {
  const element = hatsPan();
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (pan: number) => ({ clientX: SLIDER_END_INSET + ((pan + 100) / 200) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });
const press = (pan: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(), { button: 0, ...at(pan), ...init });
  });
const dragTo = (pan: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(pan) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
const key = (name: string, init: object = {}) =>
  act(async () => {
    fireEvent.keyDown(hatsPan(), { key: name, ...init });
  });

async function dragThePanThrough(...pans: number[]) {
  const [first, ...rest] = pans;
  await press(first);
  for (const pan of rest) await dragTo(pan);
  await letGo();
}

describe("a track row's pan slider", () => {
  it("runs from L100 to R100, resting at the centre, and sits under the row's fader", async () => {
    await renderApp();

    const mix = within(trackList()).getByRole("group", { name: "Hats: mix" });
    const sliders = within(mix).getAllByRole("slider");
    expect(sliders.map((slider) => slider.getAttribute("aria-label"))).toEqual(["Hats: volume", "Hats: pan", "Hats: reverb send"]);
    expect(hatsPan().getAttribute("aria-valuemin")).toBe("-100");
    expect(hatsPan().getAttribute("aria-valuemax")).toBe("100");
    expect(position()).toBe(0);
  });

  it.each([
    [-30, "L30"],
    [0, "C"],
    [30, "R30"],
  ])("reads %i as %s", async (pan, words) => {
    await renderApp(withHats(pan));

    expect(readout()).toBe(words);
  });
});

describe("dragging a pan slider", () => {
  it("sends each value live and then one end, so the core keeps the drag as one undo step", async () => {
    const { bridge } = await renderApp();

    await dragThePanThrough(-10, -20, -30);

    expect(bridge.dragCalls).toEqual([-10, -20, -30].map((pan) => ({ type: "trackPan", trackId: HATS, pan })));
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(readout()).toBe("L30");
  });

  it("is put back by Command-Z afterwards", async () => {
    const { bridge, user } = await renderApp();
    await dragThePanThrough(-10, -30);
    bridge.respondHistory = () => ({ project: withHats(0), notes: [] });

    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    expect(readout()).toBe("C");
  });
});

describe("a pan slider's keys and Option-click", () => {
  it("make one undo step for each arrow press, 1 at a time or 10 with Shift", async () => {
    const { bridge } = await renderApp(withHats(-30));
    bridge.respond = pannedFrom(-30);

    await key("ArrowRight");
    await key("ArrowRight", { shiftKey: true });

    expect(bridge.commands).toEqual([
      { type: "setTrackPan", trackId: HATS, pan: -29 },
      { type: "setTrackPan", trackId: HATS, pan: -19 },
    ]);
    expect(bridge.dragCalls).toEqual([]);
    expect(readout()).toBe("L19");
  });

  it("centre the pan on an Option-click, as one step and no drag", async () => {
    const { bridge } = await renderApp(withHats(40));
    bridge.respond = pannedFrom(40);

    await press(-80, { altKey: true });

    expect(bridge.commands).toEqual([{ type: "setTrackPan", trackId: HATS, pan: 0 }]);
    expect(bridge.dragCalls).toEqual([]);
    expect(bridge.endDragCalls).toBe(0);
    expect(readout()).toBe("C");
  });
});

describe("a pan slider with a proposal open", () => {
  it("asks nothing when dragged or stepped with the keys, and the proposal stays open", async () => {
    const { bridge, user } = await renderApp();
    await askClaudeAndLeaveTheBox(user, "make this busier", WROTE);
    bridge.respond = (command) => {
      const { project: panned, notes } = pannedFrom(0)(command);
      return { project: { ...panned, proposal: bridge.openProposal }, notes };
    };

    await dragThePanThrough(-20, -40);
    await key("ArrowLeft");
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([{ type: "setTrackPan", trackId: HATS, pan: -41 }]);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: { type: "setTrackPan", trackId: HATS, pan: -41 } }]);
  });
});

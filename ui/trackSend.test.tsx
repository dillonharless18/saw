// Seam: each track row's reverb send slider, through the UI.
//
// The bridge is faked at the IPC boundary: its `dragSetting` plays the core
// setting a track's send live during a drag, `endDrag` keeps the drag as one
// undo step, and `applyCommand` takes an arrow key's or an Option-click's step.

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
const SNARE = 2;

const withSnare = (snareSend = 0): ProjectView => ({
  ...project,
  tracks: [track(SYNTH, "Synth"), track(SNARE, "Snare", { sound: "drums", reverbSend: snareSend })],
});

const sentFrom = (send: number) => (command: EditCommand) => ({
  project: withSnare(command.type === "setTrackSend" ? command.send : send),
  notes: [],
});

async function renderApp(open: ProjectView = withSnare()) {
  const bridge = createFakeBridge(open);
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const snareSend = () => within(trackList()).getByRole("slider", { name: "Snare: reverb send" });
const position = () => Number(snareSend().getAttribute("aria-valuenow"));
const readout = () => snareSend().getAttribute("aria-valuetext");

function laidOut() {
  const element = snareSend();
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (send: number) => ({ clientX: SLIDER_END_INSET + (send / 100) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });
const press = (send: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(), { button: 0, ...at(send), ...init });
  });
const dragTo = (send: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(send) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
const key = (name: string, init: object = {}) =>
  act(async () => {
    fireEvent.keyDown(snareSend(), { key: name, ...init });
  });

async function dragTheSendThrough(...sends: number[]) {
  const [first, ...rest] = sends;
  await press(first);
  for (const send of rest) await dragTo(send);
  await letGo();
}

describe("a track row's reverb send slider", () => {
  it("runs from 0 to 100, resting at 0, and sits under the row's pan", async () => {
    await renderApp();

    const mix = within(trackList()).getByRole("group", { name: "Snare: mix" });
    const sliders = within(mix).getAllByRole("slider");
    expect(sliders.map((slider) => slider.getAttribute("aria-label"))).toEqual(["Snare: volume", "Snare: pan", "Snare: reverb send"]);
    expect(snareSend().getAttribute("aria-valuemin")).toBe("0");
    expect(snareSend().getAttribute("aria-valuemax")).toBe("100");
    expect(position()).toBe(0);
    expect(readout()).toBe("0");
  });

  it("reads the track's send", async () => {
    await renderApp(withSnare(25));

    expect(readout()).toBe("25");
  });
});

describe("dragging a reverb send slider", () => {
  it("sends each value live and then one end, so the core keeps the drag as one undo step", async () => {
    const { bridge } = await renderApp();

    await dragTheSendThrough(10, 20, 25);

    expect(bridge.dragCalls).toEqual([10, 20, 25].map((send) => ({ type: "trackSend", trackId: SNARE, send })));
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(readout()).toBe("25");
  });

  it("is put back by Command-Z afterwards", async () => {
    const { bridge, user } = await renderApp();
    await dragTheSendThrough(10, 25);
    bridge.respondHistory = () => ({ project: withSnare(0), notes: [] });

    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    expect(readout()).toBe("0");
  });
});

describe("a reverb send slider's keys and Option-click", () => {
  it("make one undo step for each arrow press, 1 at a time or 10 with Shift", async () => {
    const { bridge } = await renderApp(withSnare(25));
    bridge.respond = sentFrom(25);

    await key("ArrowRight");
    await key("ArrowRight", { shiftKey: true });

    expect(bridge.commands).toEqual([
      { type: "setTrackSend", trackId: SNARE, send: 26 },
      { type: "setTrackSend", trackId: SNARE, send: 36 },
    ]);
    expect(bridge.dragCalls).toEqual([]);
    expect(readout()).toBe("36");
  });

  it("return it to 0 on an Option-click, as one step and no drag", async () => {
    const { bridge } = await renderApp(withSnare(40));
    bridge.respond = sentFrom(40);

    await press(80, { altKey: true });

    expect(bridge.commands).toEqual([{ type: "setTrackSend", trackId: SNARE, send: 0 }]);
    expect(bridge.dragCalls).toEqual([]);
    expect(bridge.endDragCalls).toBe(0);
    expect(readout()).toBe("0");
  });
});

describe("a reverb send slider with a proposal open", () => {
  it("asks nothing when dragged or stepped with the keys, and the proposal stays open", async () => {
    const { bridge, user } = await renderApp();
    await askClaudeAndLeaveTheBox(user, "make this busier", WROTE);
    bridge.respond = (command) => {
      const { project: sent, notes } = sentFrom(0)(command);
      return { project: { ...sent, proposal: bridge.openProposal }, notes };
    };

    await dragTheSendThrough(20, 40);
    await key("ArrowRight");
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([{ type: "setTrackSend", trackId: SNARE, send: 41 }]);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: { type: "setTrackSend", trackId: SNARE, send: 41 } }]);
  });
});

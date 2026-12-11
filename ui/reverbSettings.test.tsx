import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SLIDER_END_INSET } from "./Slider";
import type { ProjectView, ReverbPart } from "./bridge";
import { askClaudeAndLeaveTheBox } from "./testing/askClaude";
import { createFakeBridge, REVERB_AT_REST } from "./testing/fakeBridge";
import { discardPrompt, letTheAppTakeInTheAnswer, WROTE, writeCall } from "./testing/discardPrompt";
import { renderLoaded } from "./testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SLIDER_WIDTH = 200;
const PARTS: readonly ReverbPart[] = ["size", "mix"];
const VIEW_KEY = { size: "reverbSize", mix: "reverbMix" } as const;

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const reverbRow = () => within(trackList()).getByRole("group", { name: "Reverb" });
const masterRow = () => within(trackList()).getByRole("group", { name: "Master" });
const slider = (part: ReverbPart) => within(reverbRow()).getByRole("slider", { name: `Reverb: ${part}` });
const position = (part: ReverbPart) => Number(slider(part).getAttribute("aria-valuenow"));

function laidOut(part: ReverbPart) {
  const element = slider(part);
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (percent: number) => ({ clientX: SLIDER_END_INSET + (percent / 100) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });
const press = (part: ReverbPart, percent: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(part), { button: 0, ...at(percent), ...init });
  });
const dragTo = (percent: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(percent) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
const key = (part: ReverbPart, name: string, init: object = {}) =>
  act(async () => {
    fireEvent.keyDown(slider(part), { key: name, ...init });
  });

async function drag(part: ReverbPart, ...percents: number[]) {
  const [first, ...rest] = percents;
  await press(part, first);
  for (const percent of rest) await dragTo(percent);
  await letGo();
}

describe("the Reverb row", () => {
  it("sits just above the Master row, with a Size and a Mix slider from 0 to 100 at the project's values", async () => {
    await renderApp({ ...project, reverbSize: 80, reverbMix: 30 });

    expect(reverbRow().nextElementSibling).toBe(masterRow());
    expect(within(reverbRow()).getByText("Size")).toBeTruthy();
    expect(within(reverbRow()).getByText("Mix")).toBeTruthy();
    for (const part of PARTS) {
      expect(slider(part).getAttribute("aria-valuemin")).toBe("0");
      expect(slider(part).getAttribute("aria-valuemax")).toBe("100");
    }
    expect([position("size"), position("mix")]).toEqual([80, 30]);
  });

  it("starts at size 50 and mix 50", async () => {
    await renderApp();

    expect([position("size"), position("mix")]).toEqual([REVERB_AT_REST, REVERB_AT_REST]);
  });
});

describe.each(PARTS)("dragging the reverb's %s slider", (part) => {
  it("sends each value live and then one end, so the core keeps the drag as one undo step", async () => {
    const { bridge } = await renderApp();

    await drag(part, 60, 75, 80);

    expect(bridge.dragCalls).toEqual([60, 75, 80].map((percent) => ({ type: "reverb", part, percent })));
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(position(part)).toBe(80);
  });

  it("is put back by Command-Z afterwards", async () => {
    const { bridge, user } = await renderApp();
    await drag(part, 70, 90);
    bridge.respondHistory = () => ({ project: { ...project, [VIEW_KEY[part]]: REVERB_AT_REST }, notes: [] });

    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    await waitFor(() => expect(position(part)).toBe(REVERB_AT_REST));
  });
});

describe("the reverb sliders' keys and Option-click", () => {
  it("make one undo step for each arrow press, 1 at a time or 10 with Shift", async () => {
    const { bridge } = await renderApp();
    bridge.respond = (command) => ({
      project: { ...project, reverbSize: command.type === "setReverb" && command.part === "size" ? command.percent : REVERB_AT_REST },
      notes: [],
    });

    await key("size", "ArrowUp");
    await key("size", "ArrowUp", { shiftKey: true });

    expect(bridge.commands).toEqual([
      { type: "setReverb", part: "size", percent: 51 },
      { type: "setReverb", part: "size", percent: 61 },
    ]);
    expect(bridge.dragCalls).toEqual([]);
    expect(position("size")).toBe(61);
  });

  it("put the mix back at 50 on an Option-click, as one step and no drag", async () => {
    const { bridge } = await renderApp({ ...project, reverbMix: 20 });

    await press("mix", 90, { altKey: true });

    expect(bridge.commands).toEqual([{ type: "setReverb", part: "mix", percent: REVERB_AT_REST }]);
    expect(bridge.dragCalls).toEqual([]);
    expect(bridge.endDragCalls).toBe(0);
  });
});

describe("the reverb sliders with a proposal open", () => {
  it("ask nothing when the size and the mix are dragged or stepped with the keys, and the proposal stays open", async () => {
    const { bridge, user } = await renderApp();
    await askClaudeAndLeaveTheBox(user, "make this busier", WROTE);
    bridge.respond = () => ({ project: { ...project, proposal: bridge.openProposal }, notes: [] });

    await key("size", "ArrowDown");
    await key("mix", "ArrowUp");
    await drag("size", 70, 80);
    await drag("mix", 40, 30);
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.endDragCalls).toBe(2);
    expect(bridge.commands).toEqual([
      { type: "setReverb", part: "size", percent: 49 },
      { type: "setReverb", part: "mix", percent: 51 },
    ]);
    expect(bridge.wouldSetAsideCalls).toEqual([
      { type: "command", command: { type: "setReverb", part: "size", percent: 49 } },
      { type: "command", command: { type: "setReverb", part: "mix", percent: 51 } },
    ]);
    expect(bridge.openProposal).not.toBeNull();
  });
});

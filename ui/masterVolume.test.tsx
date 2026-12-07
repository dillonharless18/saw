// Seam: the Master row at the foot of the track list, through the UI.
//
// The bridge is faked at the IPC boundary: its `dragSetting` plays the core
// setting the master live during a drag, `endDrag` keeps the drag as one undo
// step, and `applyCommand` takes an arrow key's or an Option-click's step.

import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SLIDER_END_INSET } from "./Slider";
import type { ProjectView } from "./bridge";
import { askClaudeAndLeaveTheBox } from "./testing/askClaude";
import { createFakeBridge, MASTER_AT_REST } from "./testing/fakeBridge";
import { discardPrompt, letTheAppTakeInTheAnswer, WROTE, writeCall } from "./testing/discardPrompt";
import { renderLoaded } from "./testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SLIDER_WIDTH = 200;

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const masterRow = () => within(trackList()).getByRole("group", { name: "Master" });
const master = () => within(masterRow()).getByRole("slider", { name: "Master: volume" });
const position = () => Number(master().getAttribute("aria-valuenow"));

function laidOut() {
  const element = master();
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (percent: number) => ({ clientX: SLIDER_END_INSET + (percent / 100) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });
const press = (percent: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(), { button: 0, ...at(percent), ...init });
  });
const dragTo = (percent: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(percent) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
const key = (name: string, init: object = {}) =>
  act(async () => {
    fireEvent.keyDown(master(), { key: name, ...init });
  });

async function dragTheMasterThrough(...percents: number[]) {
  const [first, ...rest] = percents;
  await press(first);
  for (const percent of rest) await dragTo(percent);
  await letGo();
}

describe("the Master row", () => {
  it("sits at the foot of the track list with a slider from 0 to 100, at the project's master volume", async () => {
    await renderApp({ ...project, masterVolume: 70 });

    expect(trackList().lastElementChild).toBe(masterRow());
    expect(master().getAttribute("aria-valuemin")).toBe("0");
    expect(master().getAttribute("aria-valuemax")).toBe("100");
    expect(position()).toBe(70);
    expect(master().getAttribute("aria-valuetext")).toBe("70%");
  });

  it("starts at 100, as written", async () => {
    await renderApp();

    expect(position()).toBe(MASTER_AT_REST);
  });
});

describe("dragging the master fader", () => {
  it("sends each value live and then one end, so the core keeps the drag as one undo step", async () => {
    const { bridge } = await renderApp();

    await dragTheMasterThrough(90, 70, 40);

    expect(bridge.dragCalls).toEqual([90, 70, 40].map((percent) => ({ type: "masterVolume", percent })));
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(position()).toBe(40);
  });

  it("sends the end only after the last live value has reached the core", async () => {
    const { bridge } = await renderApp();
    const order: string[] = [];
    const drag = bridge.dragSetting;
    bridge.dragSetting = async (setting) => {
      await new Promise((resolve) => setTimeout(resolve, 1));
      if (setting.type === "masterVolume") order.push(`live ${setting.percent}`);
      return drag(setting);
    };
    const end = bridge.endDrag;
    bridge.endDrag = async () => {
      order.push("end");
      return end();
    };

    await dragTheMasterThrough(60, 30);
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    expect(order.at(-1)).toBe("end");
    expect(order).toContain("live 30");
  });

  it("is put back by Command-Z afterwards", async () => {
    const { bridge, user } = await renderApp();
    await dragTheMasterThrough(80, 50);
    bridge.respondHistory = () => ({ project: { ...project, masterVolume: MASTER_AT_REST }, notes: [] });

    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    expect(position()).toBe(MASTER_AT_REST);
  });
});

describe("the master fader's keys and Option-click", () => {
  it("make one undo step for each arrow press, 1 at a time or 10 with Shift", async () => {
    const { bridge } = await renderApp({ ...project, masterVolume: 70 });
    bridge.respond = (command) => ({ project: { ...project, masterVolume: command.type === "setMasterVolume" ? command.percent : 70 }, notes: [] });

    await key("ArrowDown");
    await key("ArrowDown", { shiftKey: true });

    expect(bridge.commands).toEqual([
      { type: "setMasterVolume", percent: 69 },
      { type: "setMasterVolume", percent: 59 },
    ]);
    expect(bridge.dragCalls).toEqual([]);
    expect(position()).toBe(59);
  });

  it("put the master back at 100 on an Option-click, as one step and no drag", async () => {
    const { bridge } = await renderApp({ ...project, masterVolume: 40 });

    await press(10, { altKey: true });

    expect(bridge.commands).toEqual([{ type: "setMasterVolume", percent: MASTER_AT_REST }]);
    expect(bridge.dragCalls).toEqual([]);
    expect(bridge.endDragCalls).toBe(0);
  });
});

describe("the master fader with a proposal open", () => {
  it("asks nothing when dragged or stepped with the keys, and the proposal stays open", async () => {
    const { bridge, user } = await renderApp();
    await askClaudeAndLeaveTheBox(user, "make this busier", WROTE);
    bridge.respond = () => ({ project: { ...project, proposal: bridge.openProposal }, notes: [] });

    await dragTheMasterThrough(80, 60);
    await key("ArrowUp");
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([{ type: "setMasterVolume", percent: 61 }]);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: { type: "setMasterVolume", percent: 61 } }]);
  });
});

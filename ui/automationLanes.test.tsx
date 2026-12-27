import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { CurvePoint, EditCommand, ProjectView } from "./bridge";
import { askClaudeAndLeaveTheBox } from "./testing/askClaude";
import { discardPrompt, letTheAppTakeInTheAnswer, WROTE, writeCall } from "./testing/discardPrompt";
import { bus, createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { GRID_STEP, GUTTER, low, pinchOver, pressKey, project, ref, sentDuring, tickANoteIsAddedAt, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BAR = project.ticksPerBar;
const GRID_WIDTH = 768;
const TICKS_PER_PX = project.lengthTicks / GRID_WIDTH;
const PLOT_HEIGHT = 48;
const THREE_QUARTERS_UP = PLOT_HEIGHT / 4;
const HALF_WAY_UP = PLOT_HEIGHT / 2;
const xOf = (tick: number) => GUTTER + tick / TICKS_PER_PX;

const withSynth = (settings: Parameters<typeof track>[2] = {}, more: Partial<ProjectView> = {}): ProjectView => ({
  ...project,
  ...more,
  tracks: [track(SYNTH, "Synth", settings)],
});

async function renderApp(open: ProjectView) {
  const bridge = createFakeBridge(open);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const switches = () => screen.getByRole("toolbar", { name: "Show lanes" });
const laneSwitch = (name: string) => within(switches()).getByRole("button", { name });
const lane = (name: string) => screen.getByRole("group", { name: `${name} lane` });
const laneArea = (name: string) => lane(name).querySelector(".automation-lane-area") as HTMLElement;
const point = (name: RegExp) => screen.getByRole("button", { name });
const curveEdits = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command) => command.type === "editCurve");

async function show(name: string) {
  await act(async () => {
    fireEvent.click(laneSwitch(name));
  });
}

async function press(target: HTMLElement, at: { clientX: number; clientY: number }, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, ...at, ...init });
  });
}

async function click(target: HTMLElement, at: { clientX: number; clientY: number }, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, ...at, ...init });
    fireEvent.mouseUp(window, { button: 0, ...at, ...init });
  });
}

async function dragPoint(target: HTMLElement, from: { clientX: number; clientY: number }, to: { clientX: number; clientY: number }, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, ...from, ...init });
    fireEvent.mouseMove(window, { ...to, ...init });
    fireEvent.mouseUp(window, { button: 0, ...to, ...init });
  });
}

async function drawThrough(target: HTMLElement, path: readonly { clientX: number; clientY: number }[], init: object = {}, letGo = true) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, ...path[0], ...init });
    for (const at of path.slice(1)) fireEvent.mouseMove(window, { ...at, ...init });
    if (letGo) fireEvent.mouseUp(window, { button: 0, ...path[path.length - 1], ...init });
  });
}

async function key(target: HTMLElement, name: string, init: object = {}) {
  await act(async () => {
    fireEvent.keyDown(target, { key: name, ...init });
  });
}

const twoPoints: CurvePoint[] = [
  { tick: BAR, value: 0.5 },
  { tick: 2 * BAR, value: 1 },
];

const edit = (of: object, change: object): EditCommand => ({ type: "editCurve", of, edit: change }) as EditCommand;
const synthVolume = { setting: "volume", trackId: SYNTH };

const VERB = 5;
const withASendToVerb = (curve: CurvePoint[] = []): ProjectView =>
  withSynth({ sends: [{ busId: VERB, amount: 20, curve }] }, { buses: [bus(VERB, "Verb")] });
const synthToVerb = { setting: "send", trackId: SYNTH, busId: VERB };

describe("a send's own lane", () => {
  it("is offered for each send as Send to its bus, and a click there draws on that send's curve", async () => {
    const { bridge } = await renderApp(withASendToVerb());
    await show("Send to Verb");

    await click(laneArea("Send to Verb"), { clientX: xOf(BAR) + 2, clientY: HALF_WAY_UP });

    expect(curveEdits(bridge)).toEqual([edit(synthToVerb, { type: "add", tick: BAR, value: 50 })]);
  });

  it("shows the send's curve and reads its points in percent", async () => {
    await renderApp(withASendToVerb(twoPoints.map((each) => ({ ...each, value: each.value * 100 }))));
    await show("Send to Verb");

    expect(point(/^Send to Verb point at 2\.1.*: 50%$/)).toBeTruthy();
  });

  it("goes when its send is removed and comes back with it", async () => {
    const { bridge } = await renderApp(withASendToVerb());
    await show("Send to Verb");
    await show("Volume");
    bridge.respond = () => ({ project: withSynth({}, { buses: [bus(VERB, "Verb")] }), notes: [] });

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: HALF_WAY_UP });
    await waitFor(() => expect(within(switches()).queryByRole("button", { name: "Send to Verb" })).toBeNull());
    expect(screen.queryByRole("group", { name: "Send to Verb lane" })).toBeNull();

    bridge.respondHistory = () => ({ project: withASendToVerb(), notes: [] });
    await act(async () => {
      fireEvent.keyDown(window, { key: "z", metaKey: true });
    });

    await waitFor(() => expect(lane("Send to Verb")).toBeTruthy());
  });
});

describe("editing a lane's points by hand", () => {
  it("adds a point where you click, on the grid, as one edit", async () => {
    const { bridge } = await renderApp(withSynth());
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: THREE_QUARTERS_UP });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "add", tick: BAR, value: 0.75 })]);
  });

  it("drags a point to a new place as one edit, snapping to the grid unless Option is held", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const from = { clientX: xOf(BAR), clientY: HALF_WAY_UP };

    await dragPoint(point(/^Volume point at 2\.1/), from, { clientX: xOf(1.5 * BAR) + 2, clientY: 0 });
    await dragPoint(point(/^Volume point at 2\.1/), from, { clientX: xOf(1.5 * BAR) + 2, clientY: 0 }, { altKey: true });

    const [snapped, free] = curveEdits(bridge);
    expect(snapped).toEqual(edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: 1.5 * BAR, value: 1 }));
    expect(free).toEqual(edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: Math.round(1.5 * BAR + 2 * TICKS_PER_PX), value: 1 }));
  });

  it("deletes the point you chose with Delete, and nothing else", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const chosen = point(/^Volume point at 3\.1/);
    await press(chosen, { clientX: xOf(2 * BAR), clientY: 0 });
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0 });
    });

    const sent = await sentDuring(bridge, () => key(chosen, "Delete"));

    expect(sent).toEqual([edit(synthVolume, { type: "delete", tick: 2 * BAR, which: "first" })]);
  });

  it("clears the lane's whole curve with its Clear button", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await act(async () => {
      fireEvent.click(within(lane("Volume")).getByRole("button", { name: "Clear the volume curve" }));
    });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "clear" })]);
  });

  it("sends each edit as its own step, so undo takes back one at a time", async () => {
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR / 2), clientY: 0 });
    await dragPoint(point(/^Volume point at 2\.1/), { clientX: xOf(BAR), clientY: 0 }, { clientX: xOf(1.5 * BAR), clientY: 0 });
    await key(point(/^Volume point at 3\.1/), "Backspace");
    await act(async () => {
      lane("Volume").focus();
    });
    await user.keyboard("{Meta>}z{/Meta}");

    expect(curveEdits(bridge).map((command) => command.type === "editCurve" && command.edit.type)).toEqual(["add", "move", "delete"]);
    expect(bridge.batches).toEqual([]);
    expect(bridge.undoCalls).toBe(1);
  });
});

describe("deleting a point with the mouse", () => {
  const at = { clientX: xOf(BAR), clientY: HALF_WAY_UP };
  const deleteAtBar2 = edit(synthVolume, { type: "delete", tick: BAR, which: "first" });
  const pointMenu = () => screen.queryByRole("menu", { name: /^Volume point at 2\.1\.000/ });

  async function release(init: object = {}) {
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...at, ...init });
    });
  }

  async function rightClick(target: HTMLElement) {
    await act(async () => {
      fireEvent.contextMenu(target, at);
    });
  }

  async function choose(item: string) {
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: item }));
    });
  }

  it("deletes the point chosen from its right-click menu, as one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const sent = await sentDuring(bridge, async () => {
      await rightClick(point(/^Volume point at 2\.1/));
      await choose("Delete point");
    });

    expect(sent).toEqual([deleteAtBar2]);
    expect(bridge.batches).toEqual([]);
    expect(pointMenu()).toBeNull();
  });

  it("takes Space in its right-click menu as choosing the item, and starts nothing playing", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const user = userEvent.setup();

    const sent = await sentDuring(bridge, async () => {
      await rightClick(point(/^Volume point at 2\.1/));
      await user.keyboard(" ");
    });

    expect(sent).toEqual([deleteAtBar2]);
    expect(bridge.toggleCalls).toBe(0);
  });

  it("deletes a point double-clicked, as one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const dot = point(/^Volume point at 2\.1/);

    const sent = await sentDuring(bridge, async () => {
      await press(dot, at, { detail: 1 });
      await release();
      await press(dot, at, { detail: 2 });
      await release();
      await act(async () => {
        fireEvent.doubleClick(dot, at);
      });
    });

    expect(sent).toEqual([deleteAtBar2]);
    expect(bridge.batches).toEqual([]);
  });

  it("deletes nothing on a double-click whose first press was on empty lane, as when the second lands on the point the first just added", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const dot = point(/^Volume point at 2\.1/);

    const sent = await sentDuring(bridge, async () => {
      await press(laneArea("Volume"), at, { detail: 1 });
      await release();
      await press(dot, at, { detail: 2 });
      await release();
      await act(async () => {
        fireEvent.doubleClick(dot, at);
      });
    });

    expect(sent.map((command) => command.type === "editCurve" && command.edit.type)).toEqual(["add"]);
  });

  it("deletes a point Option-clicked, as one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const sent = await sentDuring(bridge, async () => {
      await press(point(/^Volume point at 2\.1/), at, { altKey: true });
      await release({ altKey: true });
    });

    expect(sent).toEqual([deleteAtBar2]);
    expect(bridge.batches).toEqual([]);
  });

  it("moves an Option-dragged point without snapping, and deletes nothing", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const to = { clientX: xOf(1.5 * BAR) + 2, clientY: HALF_WAY_UP };

    const sent = await sentDuring(bridge, () => dragPoint(point(/^Volume point at 2\.1/), at, to, { altKey: true }));

    expect(sent).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: Math.round(1.5 * BAR + 2 * TICKS_PER_PX), value: 0.5 })]);
  });

  it("deletes nothing on a plain click", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const sent = await sentDuring(bridge, async () => {
      await press(point(/^Volume point at 2\.1/), at, { detail: 1 });
      await release();
    });

    expect(sent).toEqual([]);
  });

  it("deletes only once on an Option-double-click, adding nothing where the point was", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const sent = await sentDuring(bridge, async () => {
      await press(point(/^Volume point at 2\.1/), at, { altKey: true, detail: 1 });
      await release({ altKey: true });
      await press(laneArea("Volume"), at, { altKey: true, detail: 2 });
      await release({ altKey: true });
    });

    expect(sent).toEqual([deleteAtBar2]);
  });

  it("opens the menu on a Control-click, as a Mac does, without moving or deleting the point", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const dot = point(/^Volume point at 2\.1/);
    const wobbled = { clientX: at.clientX + 10, clientY: at.clientY + 10 };

    const sent = await sentDuring(bridge, async () => {
      await act(async () => {
        fireEvent.mouseDown(dot, { button: 0, ctrlKey: true, altKey: true, ...at });
        fireEvent.contextMenu(dot, at);
        fireEvent.mouseMove(window, { ctrlKey: true, ...wobbled });
        fireEvent.mouseUp(window, { button: 0, ctrlKey: true, altKey: true, ...wobbled });
      });
    });

    expect(sent).toEqual([]);
    expect(pointMenu()).not.toBeNull();
  });

  it("closes the menu when its point goes by a change elsewhere, and doesn't bring it back", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    await rightClick(point(/^Volume point at 2\.1/));

    await act(async () => bridge.editInPlugin(withSynth({ volumeCurve: [twoPoints[1]] })));
    await waitFor(() => expect(screen.queryByRole("button", { name: /^Volume point at 2\.1/ })).toBeNull());
    expect(screen.queryByRole("menu")).toBeNull();
    await act(async () => bridge.editInPlugin(withSynth({ volumeCurve: twoPoints })));
    await waitFor(() => expect(point(/^Volume point at 2\.1/)).toBeTruthy());

    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("names the ways to delete in the lane's tooltip", async () => {
    await renderApp(withSynth());
    await show("Volume");

    expect(lane("Volume").title).toMatch(/double-click/i);
    expect(lane("Volume").title).toMatch(/Option-click/);
    expect(lane("Volume").title).toMatch(/right-click/i);
    expect(lane("Volume").title).toMatch(/Delete/);
  });

  describe("Set value\u2026", () => {
    const form = () => screen.getByRole("dialog", { name: /^Set the volume point at 2\.1\.000/ });
    const field = (name: string) => within(form()).getByRole("textbox", { name }) as HTMLInputElement;

    async function openSetValue() {
      await rightClick(point(/^Volume point at 2\.1/));
      await choose("Set value\u2026");
    }

    async function setTo(value: string, position: string) {
      await act(async () => {
        fireEvent.change(field("Value"), { target: { value } });
        fireEvent.change(field("Position (bar.beat.tick)"), { target: { value: position } });
        fireEvent.click(within(form()).getByRole("button", { name: "Set" }));
      });
    }

    it("starts from the point's own value and position", async () => {
      await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");

      await openSetValue();

      expect(field("Value").value).toBe("50%");
      expect(field("Position (bar.beat.tick)").value).toBe("2.1.000");
    });

    it("sets the value and position typed, as one edit", async () => {
      const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");

      const sent = await sentDuring(bridge, async () => {
        await openSetValue();
        await setTo("30", "2.3");
      });

      expect(sent).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR + 2 * project.ticksPerBeat, value: 0.3 })]);
      expect(bridge.batches).toEqual([]);
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("refuses an out-of-range value in words, sends nothing and stays open", async () => {
      const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");
      await openSetValue();

      const sent = await sentDuring(bridge, () => setTo("150%", "2.1.000"));

      expect(sent).toEqual([]);
      expect(within(form()).getByRole("alert").textContent).toBe("Volume takes 0% to 100%.");
    });

    it("refuses an out-of-range position in words, sends nothing and stays open", async () => {
      const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");
      await openSetValue();
      const end = `The song ends at ${project.lengthTicks / BAR + 1}.1.000.`;

      const sent = await sentDuring(bridge, () => setTo("50%", "99"));

      expect(sent).toEqual([]);
      expect(within(form()).getByRole("alert").textContent).toBe(end);
    });

    it("closes on Cancel or Escape, sending nothing, and gives focus back to the point", async () => {
      const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");

      const sent = await sentDuring(bridge, async () => {
        await openSetValue();
        await act(async () => {
          fireEvent.click(within(form()).getByRole("button", { name: "Cancel" }));
        });
        await openSetValue();
        await pressKey("Escape", {}, field("Value"));
      });

      expect(sent).toEqual([]);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(document.activeElement).toBe(point(/^Volume point at 2\.1/));
    });
  });

  describe("the point's menu from the keyboard", () => {
    it.each([
      ["the context-menu key", "ContextMenu", {}],
      ["Shift-F10", "F10", { shiftKey: true }],
    ])("opens with %s on a focused point, its first item focused, and deletes from there", async (_, name, init) => {
      const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");
      const dot = point(/^Volume point at 2\.1/);
      await act(async () => {
        dot.focus();
      });

      await key(dot, name, init);
      const firstItem = within(screen.getByRole("menu", { name: /^Volume point at 2\.1\.000/ })).getByRole("menuitem", { name: "Delete point" });
      const focused = document.activeElement;
      const sent = await sentDuring(bridge, () => choose("Delete point"));

      expect(focused).toBe(firstItem);
      expect(sent).toEqual([deleteAtBar2]);
    });

    it("closes on Escape and gives focus back to the point", async () => {
      await renderApp(withSynth({ volumeCurve: twoPoints }));
      await show("Volume");
      const dot = point(/^Volume point at 2\.1/);
      await act(async () => {
        dot.focus();
      });

      await key(dot, "ContextMenu");
      await pressKey("Escape", {}, document.activeElement as Element);

      expect(pointMenu()).toBeNull();
      expect(document.activeElement).toBe(point(/^Volume point at 2\.1/));
    });
  });
});

describe("dragging a lane's point", () => {
  const from = { clientX: xOf(BAR), clientY: HALF_WAY_UP };

  async function pressAndMove(to: { clientX: number; clientY: number }) {
    await act(async () => {
      fireEvent.mouseDown(point(/^Volume point at 2\.1/), { button: 0, ...from });
      fireEvent.mouseMove(window, to);
    });
  }

  it("sends nothing on Escape mid-drag, and the point goes back", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const to = { clientX: xOf(1.5 * BAR) + 2, clientY: 0 };

    await pressAndMove(to);
    const whileDragged = screen.queryByRole("button", { name: /^Volume point at 2\.1/ });
    await pressKey("Escape");
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...to });
    });

    expect(whileDragged).toBeNull();
    expect(curveEdits(bridge)).toEqual([]);
    expect(point(/^Volume point at 2\.1/)).toBeTruthy();
  });

  it("sends nothing for a press that hardly moves", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await dragPoint(point(/^Volume point at 2\.1/), from, { clientX: from.clientX + 2, clientY: from.clientY - 2 });

    expect(curveEdits(bridge)).toEqual([]);
  });

  const readout = () => screen.queryByRole("status", { name: "Dragged point" });
  const dots = () => lane("Volume").querySelectorAll(".automation-lane-point");

  async function dropAt(to: { clientX: number; clientY: number }) {
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...to });
    });
  }

  it("stops at the neighbour's moment when dragged past it, and a drop there makes a jump", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const past = { clientX: xOf(3 * BAR), clientY: HALF_WAY_UP };

    await pressAndMove(past);
    const shownWhileDragged = [point(/^Volume point at 3\.1\.000, before the jump: 50%/), point(/^Volume point at 3\.1\.000, after the jump: 100%/)];
    await dropAt(past);

    expect(shownWhileDragged).toHaveLength(2);
    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: 2 * BAR, value: 0.5 })]);
  });

  it("dropped right onto the neighbour, marks it while dragged and replaces it in one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const onto = { clientX: xOf(2 * BAR) - 2, clientY: 2 };

    await pressAndMove(onto);
    const marked = screen.getByRole("img", { name: "Volume point at 3.1.000: 100%, replaced if dropped here" });
    const dotsWhileDragged = dots().length;
    await dropAt(onto);

    expect(marked.dataset.replaced).toBe("true");
    expect([document.activeElement?.getAttribute("data-tick"), document.activeElement?.getAttribute("data-which")]).toEqual([String(2 * BAR), "first"]);
    expect(dotsWhileDragged).toBe(twoPoints.length);
    expect(curveEdits(bridge)).toEqual([
      edit(synthVolume, { type: "moveOnto", fromTick: BAR, fromWhich: "first", ontoTick: 2 * BAR, ontoWhich: "first", value: 0.96 }),
    ]);
  });

  it("hides no dot while dragged anywhere", async () => {
    await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const counts: number[] = [];

    await act(async () => {
      fireEvent.mouseDown(point(/^Volume point at 2\.1/), { button: 0, ...from });
    });
    for (const tick of [0, BAR / 2, BAR, 1.5 * BAR, 2 * BAR, 3 * BAR]) {
      for (const clientY of [0, 2, HALF_WAY_UP, PLOT_HEIGHT]) {
        await act(async () => {
          fireEvent.mouseMove(window, { clientX: xOf(tick), clientY });
        });
        counts.push(dots().length);
      }
    }
    await dropAt(from);

    expect(new Set(counts)).toEqual(new Set([twoPoints.length]));
  });

  it("reads out the dragged point's place and value beside it, until the drag ends", async () => {
    await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const to = { clientX: xOf(1.5 * BAR) + 2, clientY: THREE_QUARTERS_UP };

    const before = readout();
    await pressAndMove(to);
    const during = readout()?.textContent;
    await dropAt(to);

    expect(before).toBeNull();
    expect(during).toBe("75% at 2.3.000");
    expect(readout()).toBeNull();
  });

  it("reads out nothing more after Escape", async () => {
    await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await pressAndMove({ clientX: xOf(1.5 * BAR), clientY: 0 });
    await pressKey("Escape");

    expect(readout()).toBeNull();
  });

  it("counts a move straight up or down as a drag, as much as one sideways", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await dragPoint(point(/^Volume point at 2\.1/), from, { clientX: from.clientX, clientY: 0 });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 1 })]);
  });
});

describe("the room around a point that takes hold of it", () => {
  const TEN_PX_ON = Math.round(10 * TICKS_PER_PX);
  const NEARER_THE_FIRST = 3;
  const OFF_ITS_MIDDLE = { x: 6, y: 5 };
  const HEAD_ABOVE_THE_PLOT = -10;
  const twoClose: CurvePoint[] = [
    { tick: BAR, value: 0.5 },
    { tick: BAR + TEN_PX_ON, value: 0.5 },
  ];
  const first = () => point(/^Volume point at 2\.1\.000/);
  const second = () => point(new RegExp(`^Volume point at 2\\.1\\.${TEN_PX_ON}`));
  const readout = () => lane("Volume").querySelector(".automation-lane-readout")?.textContent ?? null;

  it("gives a press to the nearer of two points whose rooms overlap, though the other is drawn over it", async () => {
    await renderApp(withSynth({ volumeCurve: twoClose }));
    await show("Volume");

    await click(second(), { clientX: xOf(BAR) + NEARER_THE_FIRST, clientY: HALF_WAY_UP });

    expect([first().dataset.selected, second().dataset.selected]).toEqual(["true", "false"]);
    expect(document.activeElement).toBe(first());
  });

  it("reads the nearer point's value while the pointer is over both rooms", async () => {
    await renderApp(withSynth({ volumeCurve: [twoClose[0], { ...twoClose[1], value: 1 }] }));
    await show("Volume");

    fireEvent.mouseMove(second(), { clientX: xOf(BAR) + NEARER_THE_FIRST, clientY: HALF_WAY_UP });

    expect(readout()).toBe("50% at 2.1.000");
  });

  it("keeps hold of a point where it was grabbed, so it does not jump to the pointer", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const grabbed = { clientX: xOf(BAR) + OFF_ITS_MIDDLE.x, clientY: HALF_WAY_UP + OFF_ITS_MIDDLE.y };

    await dragPoint(point(/^Volume point at 2\.1/), grabbed, { clientX: xOf(1.5 * BAR) + OFF_ITS_MIDDLE.x, clientY: grabbed.clientY }, { altKey: true });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: 1.5 * BAR, value: 0.5 })]);
  });

  it("reads a point's value beside it while the keyboard is on it", async () => {
    await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const before = readout();
    await act(async () => point(/^Volume point at 2\.1/).focus());
    const focused = readout();
    await act(async () => point(/^Volume point at 2\.1/).blur());

    expect([before, focused, readout()]).toEqual([null, "50% at 2.1.000", null]);
  });

  it("adds no point for a press on the lane's name, above the plot", async () => {
    const { bridge } = await renderApp(withSynth());
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: HEAD_ABOVE_THE_PLOT });

    expect(curveEdits(bridge)).toEqual([]);
  });

  it("keeps points that are out of view from widening the page", () => {
    expect(declares(".automation-lane", "overflow-x", "clip")).toBe(true);
  });
});

describe("a lane lines up with the bars of the editor above it", () => {
  it("puts a click on the lane in the grid cell a note added at the same place starts in, before and after zooming and scrolling", async () => {
    const { bridge, canvas } = await renderApp(withSynth());
    await show("Volume");
    const laneTickAt = async (gridX: number) => {
      const sent = await sentDuring(bridge, () => click(laneArea("Volume"), { clientX: GUTTER + gridX, clientY: 0 }, { altKey: true }));
      const added = sent.find((command) => command.type === "editCurve");
      if (added?.type !== "editCurve" || added.edit.type !== "add") throw new Error("the click did not add a point");
      return added.edit.tick;
    };
    const cellOf = (tick: number) => Math.floor(tick / GRID_STEP) * GRID_STEP;
    const lineUp = async (gridX: number) => [cellOf(await laneTickAt(gridX)), await tickANoteIsAddedAt(bridge, canvas, gridX)];

    const [laneBefore, noteBefore] = await lineUp(300);
    await pinchOver(canvas);
    const [laneZoomed, noteZoomed] = await lineUp(300);
    await act(async () => {
      fireEvent.wheel(canvas, { deltaX: 400, clientX: GUTTER + 300, clientY: 200 });
    });
    const [laneScrolled, noteScrolled] = await lineUp(300);

    expect(laneBefore).toBe(noteBefore);
    expect(laneZoomed).toBe(noteZoomed);
    expect(laneScrolled).toBe(noteScrolled);
    expect(new Set([laneBefore, laneZoomed, laneScrolled]).size).toBe(3);
  });

  it("draws each point at the x of its tick in the editor's view", async () => {
    await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    const left = Number.parseFloat(point(/^Volume point at 2\.1/).style.left);
    const width = Number.parseFloat(point(/^Volume point at 2\.1/).style.width);

    expect(left + width / 2).toBeCloseTo(xOf(BAR) - GUTTER);
  });
});

describe("showing and hiding lanes", () => {
  it("shows or hides each lane on its own, none but the velocity lane shown at first", async () => {
    await renderApp(withSynth());
    expect(screen.queryAllByRole("group", { name: / lane$/ }).map((each) => each.getAttribute("aria-label"))).toEqual(["Velocity lane"]);

    await show("Pan");
    await show("Master volume");
    expect(screen.getAllByRole("group", { name: / lane$/ }).map((each) => each.getAttribute("aria-label"))).toEqual(["Velocity lane", "Pan lane", "Master volume lane"]);
    expect(laneSwitch("Pan").getAttribute("aria-pressed")).toBe("true");
    expect(laneSwitch("Volume").getAttribute("aria-pressed")).toBe("false");

    await show("Pan");
    expect(screen.getAllByRole("group", { name: / lane$/ }).map((each) => each.getAttribute("aria-label"))).toEqual(["Velocity lane", "Master volume lane"]);
  });

  it("leaves a hidden lane's curve alone, still playing: its slider still follows it", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    const volume = () => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("slider", { name: "Synth: volume" });

    await show("Volume");
    await show("Volume");
    await act(async () => bridge.emitPlayhead(2 * BAR));

    expect(bridge.commands).toEqual([]);
    expect(volume().getAttribute("aria-valuenow")).toBe("100");
    expect(volume().getAttribute("aria-readonly")).toBe("true");
  });

  it("says on its switch that a lane has a curve", async () => {
    await renderApp(withSynth({ panCurve: twoPoints }));

    expect(laneSwitch("Pan").getAttribute("title")).toBe("Show the pan lane (it has a curve)");
    expect(laneSwitch("Volume").getAttribute("title")).toBe("Show the volume lane");
  });
});

describe("two shown lanes", () => {
  it("are edited each on its own", async () => {
    const { bridge } = await renderApp(withSynth({ panCurve: [{ tick: BAR, value: 0 }] }));
    await show("Pan");
    await show("Master volume");

    await click(laneArea("Master volume"), { clientX: xOf(BAR), clientY: HALF_WAY_UP });
    await key(point(/^Pan point at 2\.1/), "ArrowUp");

    expect(curveEdits(bridge)).toEqual([
      edit({ setting: "masterVolume" }, { type: "add", tick: BAR, value: 50 }),
      edit({ setting: "pan", trackId: SYNTH }, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 1 }),
    ]);
  });
});

describe("keyboard users", () => {
  it("show and hide lanes from their switches", async () => {
    const { user } = await renderApp(withSynth());
    laneSwitch("Pan").focus();

    await user.keyboard("{Enter}");
    expect(screen.getByRole("group", { name: "Pan lane" })).toBeTruthy();

    await user.keyboard("{Enter}");
    expect(screen.queryByRole("group", { name: "Pan lane" })).toBeNull();
  });

  it("add a point at the playhead with Enter, with the value the curve has there", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    await act(async () => bridge.emitPlayhead(1.5 * BAR));

    const sent = await sentDuring(bridge, () => key(lane("Volume"), "Enter"));

    expect(sent).toEqual([edit(synthVolume, { type: "add", tick: 1.5 * BAR, value: 0.75 })]);
  });

  it("add a point at the track's own value where there is no curve yet", async () => {
    const { bridge } = await renderApp(withSynth({ pan: -30 }));
    await show("Pan");

    await key(lane("Pan"), "Enter");

    expect(curveEdits(bridge)).toEqual([edit({ setting: "pan", trackId: SYNTH }, { type: "add", tick: 0, value: -30 })]);
  });

  it("move a point with the arrows, by a grid step sideways and a step of its setting up and down, and keep it chosen", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    const chosen = point(/^Volume point at 2\.1/);
    chosen.focus();

    const sent = await sentDuring(bridge, async () => {
      await key(chosen, "ArrowRight");
      await key(chosen, "ArrowDown", { shiftKey: true });
    });

    expect(sent).toEqual([
      edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR + GRID_STEP, value: 0.5 }),
      edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.4 }),
    ]);
    expect(bridge.toggleCalls).toBe(0);
  });
});

describe("a lane edit with a proposal open", () => {
  it("asks nothing, and the proposal stays open", async () => {
    const bridge = createFakeBridge(withSynth());
    bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
    const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    await askClaudeAndLeaveTheBox(userEvent.setup(), "make this busier", WROTE);
    bridge.respond = () => ({ project: { ...withSynth(), proposal: bridge.openProposal }, notes: [] });
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: THREE_QUARTERS_UP });
    await letTheAppTakeInTheAnswer();

    const added = edit(synthVolume, { type: "add", tick: BAR, value: 0.75 });
    expect(discardPrompt()).toBeNull();
    expect(curveEdits(bridge)).toEqual([added]);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: added }]);
  });
});

describe("an instant jump", () => {
  const jumpAtBar2: CurvePoint[] = [
    { tick: BAR, value: 0 },
    { tick: BAR, value: 1 },
    { tick: 2 * BAR, value: 0.5 },
  ];
  const before = () => point(/^Volume point at 2\.1\.000, before the jump: 0%$/);
  const after = () => point(/^Volume point at 2\.1\.000, after the jump: 100%$/);

  it("is drawn as a vertical line between its two dots", async () => {
    await renderApp(withSynth({ volumeCurve: jumpAtBar2 }));
    await show("Volume");

    const line = (lane("Volume").querySelector(".automation-lane-curve") as SVGPolylineElement).getAttribute("points") ?? "";
    const [, bottom, top] = line.split(" ").map((pair) => pair.split(",").map(Number));
    expect(bottom[0]).toBeCloseTo(top[0]);
    expect([bottom[1], top[1]]).toEqual([PLOT_HEIGHT, 0]);
    expect(Number.parseFloat(before().style.left)).toBeCloseTo(Number.parseFloat(after().style.left));
  });

  it("is made by clicking where a point already is", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: THREE_QUARTERS_UP });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "add", tick: BAR, value: 0.75 })]);
    expect(screen.queryByRole("status", { name: "Automation lane refused" })).toBeNull();
  });

  it("takes no third point, by click or by Enter, and says why", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: jumpAtBar2 }));
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(BAR) + 2, clientY: THREE_QUARTERS_UP });
    await act(async () => bridge.emitPlayhead(BAR));
    await key(lane("Volume"), "Enter");

    expect(curveEdits(bridge)).toEqual([]);
    expect(screen.getByRole("status", { name: "Automation lane refused" }).textContent).toBe("2.1.000 already holds two points, the most one moment can hold.");
  });

  it("lets keyboard users focus, nudge and delete each of its two points on its own", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: jumpAtBar2 }));
    await show("Volume");

    const sent = await sentDuring(bridge, async () => {
      after().focus();
      await key(after(), "ArrowDown");
      before().focus();
      await key(before(), "ArrowUp");
      await key(before(), "Delete");
      await key(after(), "Backspace");
    });

    expect(sent).toEqual([
      edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "second", tick: BAR, value: 0.99 }),
      edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: BAR, value: 0.01 }),
      edit(synthVolume, { type: "delete", tick: BAR, which: "first" }),
      edit(synthVolume, { type: "delete", tick: BAR, which: "second" }),
    ]);
  });

  it("is not passed by a nudged point, and the lane says why", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: [{ tick: BAR - GRID_STEP, value: 0.5 }, ...jumpAtBar2] }));
    await show("Volume");
    const lone = point(/^Volume point at 1\.4/);
    lone.focus();

    await key(lone, "ArrowRight");

    expect(curveEdits(bridge)).toEqual([]);
    expect(screen.getByRole("status", { name: "Automation lane refused" }).textContent).toBe("2.1.000 already holds two points, the most one moment can hold.");
  });

  it("keeps the nudged point chosen, not its partner", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: jumpAtBar2 }));
    await show("Volume");
    after().focus();

    await key(after(), "ArrowDown");

    expect(curveEdits(bridge)).toHaveLength(1);
    expect(after().dataset.selected).toBe("true");
    expect(before().dataset.selected).toBe("false");
  });
});

describe("several points chosen together", () => {
  const HALF = BAR / 2;
  const four: CurvePoint[] = [
    { tick: 0, value: 0.5 },
    { tick: HALF, value: 0.25 },
    { tick: BAR, value: 0.75 },
    { tick: 1.5 * BAR, value: 0.5 },
  ];
  const dots = () => within(lane("Volume")).getAllByRole("button", { name: /^Volume point/ });
  const chosenNow = () => dots().filter((dot) => dot.dataset.selected === "true").map((dot) => Number(dot.dataset.tick));
  const second = () => point(/^Volume point at 1\.3/);
  const third = () => point(/^Volume point at 2\.1/);
  const named = (...ticks: number[]) => ticks.map((tick) => ({ tick, which: "first" }));

  async function drawBox(from: { clientX: number; clientY: number }, to: { clientX: number; clientY: number }, init: object = {}) {
    await act(async () => {
      fireEvent.mouseDown(laneArea("Volume"), { button: 0, ...from, ...init });
      fireEvent.mouseMove(window, { ...to, ...init });
      fireEvent.mouseUp(window, { button: 0, ...to, ...init });
    });
  }

  async function boxTheMiddleTwo() {
    await drawBox({ clientX: xOf(HALF / 2), clientY: 0 }, { clientX: xOf(1.25 * BAR), clientY: PLOT_HEIGHT });
  }

  it("are chosen by a box dragged across empty lane, while a click without a drag still adds a point", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");

    const boxed = await sentDuring(bridge, boxTheMiddleTwo);
    const clicked = await sentDuring(bridge, () => click(laneArea("Volume"), { clientX: xOf(1.75 * BAR), clientY: HALF_WAY_UP }));

    expect(boxed).toEqual([]);
    expect(clicked).toEqual([edit(synthVolume, { type: "add", tick: 1.75 * BAR, value: 0.5 })]);
  });

  it("show which are chosen once boxed", async () => {
    await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");

    await boxTheMiddleTwo();

    expect(chosenNow()).toEqual([HALF, BAR]);
  });

  it("are added to and taken from with Shift-click, and let go with Escape", async () => {
    await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");

    await click(second(), { clientX: xOf(HALF), clientY: 0 });
    await click(third(), { clientX: xOf(BAR), clientY: 0 }, { shiftKey: true });
    const both = chosenNow();
    await click(second(), { clientX: xOf(HALF), clientY: 0 }, { shiftKey: true });
    const one = chosenNow();
    await key(third(), "Escape");

    expect(both).toEqual([HALF, BAR]);
    expect(one).toEqual([BAR]);
    expect(chosenNow()).toEqual([]);
  });

  it("keep the rest chosen when Shift-click takes one away, so Delete still deletes the rest", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");
    await drawBox({ clientX: xOf(HALF / 2), clientY: 0 }, { clientX: xOf(1.75 * BAR), clientY: PLOT_HEIGHT });

    await click(second(), { clientX: xOf(HALF), clientY: 0 }, { shiftKey: true });
    const sent = await sentDuring(bridge, () => key(document.activeElement as HTMLElement, "Delete"));

    expect(sent).toEqual([edit(synthVolume, { type: "deleteSeveral", points: named(BAR, 1.5 * BAR) })]);
  });

  it("move together when one is dragged, held by the unchosen neighbours, as one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");
    await boxTheMiddleTwo();

    const sent = await sentDuring(bridge, () => dragPoint(second(), { clientX: xOf(HALF), clientY: 36 }, { clientX: xOf(1.9 * BAR), clientY: 36 }));

    expect(sent).toEqual([edit(synthVolume, { type: "moveSeveral", points: named(HALF, BAR), byTicks: HALF, byValue: 0 })]);
    expect(bridge.batches).toEqual([]);
  });

  it("nudge together with the arrows and go together with Delete, one edit each", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");
    await boxTheMiddleTwo();

    const nudged = await sentDuring(bridge, () => key(document.activeElement as HTMLElement, "ArrowUp"));
    const deleted = await sentDuring(bridge, () => key(document.activeElement as HTMLElement, "Delete"));

    expect(nudged).toEqual([edit(synthVolume, { type: "moveSeveral", points: named(HALF, BAR), byTicks: 0, byValue: 0.01 })]);
    expect(deleted).toEqual([edit(synthVolume, { type: "deleteSeveral", points: named(HALF, BAR) })]);
  });

  it("go together by a double-click, an Option-click or the menu on one of them", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");
    await boxTheMiddleTwo();

    await act(async () => {
      fireEvent.contextMenu(third(), { clientX: xOf(BAR), clientY: 0 });
    });
    const fromTheMenu = await sentDuring(bridge, async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "Delete 2 points" }));
    });
    await boxTheMiddleTwo();
    const optionClicked = await sentDuring(bridge, () => click(second(), { clientX: xOf(HALF), clientY: 36 }, { altKey: true }));
    await boxTheMiddleTwo();
    const doubleClicked = await sentDuring(bridge, async () => {
      await click(third(), { clientX: xOf(BAR), clientY: 0 }, { detail: 1 });
      await click(third(), { clientX: xOf(BAR), clientY: 0 }, { detail: 2 });
      fireEvent.doubleClick(third(), { clientX: xOf(BAR), clientY: 0 });
    });

    const both = edit(synthVolume, { type: "deleteSeveral", points: named(HALF, BAR) });
    expect([fromTheMenu, optionClicked, doubleClicked]).toEqual([[both], [both], [both]]);
  });

  it("copy with Command-C and paste with Command-V at the playhead as one write, which replaces the points under it", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");
    await boxTheMiddleTwo();
    await act(async () => bridge.emitPlayhead(BAR));

    const copied = await sentDuring(bridge, () => key(second(), "c", { metaKey: true }));
    const pasted = await sentDuring(bridge, () => key(second(), "v", { metaKey: true }));

    expect(copied).toEqual([]);
    expect(pasted).toEqual([edit(synthVolume, { type: "write", points: [{ tick: BAR, value: 0.25 }, { tick: 1.5 * BAR, value: 0.75 }] })]);
  });

  it("leave Command-V alone when nothing was copied from a lane", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: four }));
    await show("Volume");

    const sent = await sentDuring(bridge, () => key(lane("Volume"), "v", { metaKey: true }));

    expect(sent).toEqual([]);
  });
});

describe("a curved ramp", () => {
  const atTheMiddleOfTheRamp = { clientX: xOf(1.5 * BAR), clientY: THREE_QUARTERS_UP };
  const drawnPoints = () => ((lane("Volume").querySelector(".automation-lane-curve") as SVGPolylineElement).getAttribute("points") ?? "").split(" ");
  const bentUpByHalf: CurvePoint[] = [{ ...twoPoints[0], bend: 0.5 }, twoPoints[1]];
  const onTheBentLine = { clientX: xOf(1.5 * BAR), clientY: PLOT_HEIGHT * (1 - (0.5 + 0.5 * (1 - 0.5 ** 2 ** 1.5))) };

  it("bends when Option-dragged up, drawn bent while dragged, as one edit", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    expect(drawnPoints()).toHaveLength(4);

    await press(laneArea("Volume"), atTheMiddleOfTheRamp, { altKey: true });
    await act(async () => {
      fireEvent.mouseMove(window, { clientX: atTheMiddleOfTheRamp.clientX, clientY: 0, altKey: true });
    });
    expect(drawnPoints().length).toBeGreaterThan(4);
    expect(screen.getByRole("status", { name: "Bent ramp" }).textContent).toBe("Ramp from Volume point at 2.1.000: 50%, bent up 50%");
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, clientX: atTheMiddleOfTheRamp.clientX, clientY: 0, altKey: true });
    });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "bend", tick: BAR, which: "first", bend: 0.5 })]);
    expect(drawnPoints()).toHaveLength(4);
    expect(screen.queryByRole("status", { name: "Bent ramp" })).toBeNull();
  });

  it("bends down when Option-dragged down", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await dragPoint(laneArea("Volume"), atTheMiddleOfTheRamp, { clientX: atTheMiddleOfTheRamp.clientX, clientY: THREE_QUARTERS_UP + PLOT_HEIGHT / 4 }, { altKey: true });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "bend", tick: BAR, which: "first", bend: -0.5 })]);
  });

  it("is drawn bent, and Option-dragged from where it is drawn", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: bentUpByHalf }));
    await show("Volume");
    expect(drawnPoints().length).toBeGreaterThan(4);

    await dragPoint(laneArea("Volume"), onTheBentLine, { clientX: onTheBentLine.clientX, clientY: onTheBentLine.clientY + PLOT_HEIGHT / 8 }, { altKey: true });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "bend", tick: BAR, which: "first", bend: 0.25 })]);
  });

  it("straightens when Option-double-clicked, as one edit, adding no point", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: bentUpByHalf }));
    await show("Volume");

    await act(async () => {
      for (const detail of [1, 2]) {
        fireEvent.mouseDown(laneArea("Volume"), { button: 0, detail, altKey: true, ...onTheBentLine });
        fireEvent.mouseUp(window, { button: 0, detail, altKey: true, ...onTheBentLine });
      }
      fireEvent.doubleClick(laneArea("Volume"), { altKey: true, ...onTheBentLine });
    });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "bend", tick: BAR, which: "first", bend: 0 })]);
  });

  it("is not bent by a plain drag, which still draws a box", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await dragPoint(laneArea("Volume"), atTheMiddleOfTheRamp, { clientX: atTheMiddleOfTheRamp.clientX, clientY: 0 });

    expect(curveEdits(bridge)).toEqual([]);
  });

  it("still takes an unsnapped point from an Option-click away from any ramp", async () => {
    const { bridge } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");

    await click(laneArea("Volume"), { clientX: xOf(1.5 * BAR), clientY: PLOT_HEIGHT - 2 }, { altKey: true });

    expect(curveEdits(bridge)).toHaveLength(1);
    expect(curveEdits(bridge)[0]).toMatchObject({ edit: { type: "add" } });
  });

  it("names the gestures in the lane's tooltip", async () => {
    await renderApp(withSynth());
    await show("Volume");

    expect(lane("Volume").title).toContain("Option-drag a ramp up or down to bend it; Option-double-click it to straighten it.");
  });
});

describe("drawing on a lane with Pencil or Line", () => {
  const tools = () => screen.getByRole("group", { name: "Automation tool" });
  const tool = (name: string) => within(tools()).getByRole("button", { name });
  const waveY = (step: number) => HALF_WAY_UP + 16 * Math.sin(step / 12);
  const MOVES = 200;

  async function pick(name: string, user: ReturnType<typeof userEvent.setup>) {
    tool(name).focus();
    await user.keyboard("{Enter}");
  }

  const wave = Array.from({ length: MOVES }, (_, step) => ({ clientX: xOf(BAR) + step * 0.5, clientY: waveY(step) }));
  const writes = (bridge: ReturnType<typeof createFakeBridge>) =>
    curveEdits(bridge).map((command) => (command as Extract<EditCommand, { type: "editCurve" }>).edit as { type: string; points: CurvePoint[] });

  it("picks the tool from the keyboard, Pointer to start with, and only one at a time, as no edit", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    expect(tool("Pointer").getAttribute("aria-pressed")).toBe("true");

    await pick("Pencil", user);

    expect(tool("Pencil").getAttribute("aria-pressed")).toBe("true");
    expect(tool("Pointer").getAttribute("aria-pressed")).toBe("false");
    expect(tool("Line").getAttribute("aria-pressed")).toBe("false");
    expect(bridge.commands).not.toContainEqual(expect.objectContaining({ type: "undo" }));
    expect(curveEdits(bridge)).toEqual([]);
  });

  it("draws freehand with Pencil as one write that follows the drag with far fewer points than moves", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Pencil", user);

    await drawThrough(laneArea("Volume"), wave, { altKey: true });

    const sent = writes(bridge);
    expect(sent).toHaveLength(1);
    expect(sent[0].type).toBe("write");
    const { points } = sent[0];
    expect(points.length).toBeLessThan(MOVES / 5);
    expect(points[0].tick).toBe(Math.round(BAR));
    for (const [step, at] of wave.entries()) {
      const tick = (at.clientX - GUTTER) * TICKS_PER_PX;
      const after = points.findIndex((point) => point.tick > tick);
      const from = points[Math.max(0, after - 1)];
      const to = points[after === -1 ? points.length - 1 : after];
      const value = to.tick === from.tick ? from.value : from.value + ((to.value - from.value) * (tick - from.tick)) / (to.tick - from.tick);
      expect(Math.abs((1 - value) * PLOT_HEIGHT - waveY(step))).toBeLessThan(2.5);
    }
  });

  it("snaps a Pencil drawing to the grid unless Option is held", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Pencil", user);

    await drawThrough(laneArea("Volume"), wave);

    expect(writes(bridge)[0].points.every((point) => point.tick % GRID_STEP === 0)).toBe(true);
  });

  it("replaces only the points under its stretch while drawing and when dropped", async () => {
    const curve: CurvePoint[] = [
      { tick: BAR / 2, value: 0.5 },
      { tick: 1.25 * BAR, value: 0.5 },
      { tick: 1.75 * BAR, value: 0.5 },
    ];
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: curve }));
    await show("Volume");
    await pick("Pencil", user);

    await drawThrough(laneArea("Volume"), wave, {}, false);

    expect(screen.getByRole("button", { name: /^Volume point at 1\.3/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Volume point at 2\.2: 50%/ })).toBeNull();
    expect(screen.getByRole("button", { name: /^Volume point at 2\.4/ })).toBeTruthy();
    expect(screen.getByRole("status", { name: "Drawn point" }).textContent).toMatch(/^\d+% at \d/);

    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...wave[wave.length - 1] });
    });
    const { points } = writes(bridge)[0];
    expect(points[0].tick).toBe(BAR);
    expect(points[points.length - 1].tick).toBeLessThan(1.75 * BAR);
  });

  it("draws a straight ramp from press to release with Line, as one write", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Line", user);

    await drawThrough(laneArea("Volume"), [
      { clientX: xOf(2 * BAR) + 2, clientY: 0 },
      { clientX: xOf(1.5 * BAR), clientY: HALF_WAY_UP },
      { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT },
    ]);

    expect(curveEdits(bridge)).toEqual([
      edit(synthVolume, {
        type: "write",
        points: [
          { tick: BAR, value: 0 },
          { tick: 2 * BAR, value: 1 },
        ],
      }),
    ]);
  });

  it("sends nothing when the drawing is let go with Escape", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Pencil", user);

    await drawThrough(laneArea("Volume"), wave, {}, false);
    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      fireEvent.mouseUp(window, { button: 0, ...wave[wave.length - 1] });
    });

    expect(curveEdits(bridge)).toEqual([]);
  });

  it("still adds a point with a click on empty lane, and draws when the drag starts on a point", async () => {
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    await pick("Line", user);

    await click(laneArea("Volume"), { clientX: xOf(BAR / 2) + 2, clientY: THREE_QUARTERS_UP });
    await drawThrough(point(/^Volume point at 2\.1/), [
      { clientX: xOf(BAR), clientY: HALF_WAY_UP },
      { clientX: xOf(1.5 * BAR), clientY: 0 },
    ]);

    expect(curveEdits(bridge)).toEqual([
      edit(synthVolume, { type: "add", tick: BAR / 2, value: 0.75 }),
      edit(synthVolume, {
        type: "write",
        points: [
          { tick: BAR, value: 0.5 },
          { tick: 1.5 * BAR, value: 1 },
        ],
      }),
    ]);
  });

  it("draws off the grid with Option held, Line too", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Line", user);

    await drawThrough(laneArea("Volume"), [{ clientX: xOf(BAR) + 2, clientY: 0 }, { clientX: xOf(1.5 * BAR) + 2, clientY: PLOT_HEIGHT }], { altKey: true });

    expect(writes(bridge)[0].points.map((each) => each.tick)).toEqual([Math.round(BAR + 2 * TICKS_PER_PX), Math.round(1.5 * BAR + 2 * TICKS_PER_PX)]);
  });

  it("reads out the point under the pointer, also when Line is drawn leftwards", async () => {
    const { user } = await renderApp(withSynth());
    await show("Volume");
    await pick("Line", user);

    await drawThrough(laneArea("Volume"), [{ clientX: xOf(1.5 * BAR) + 2, clientY: 0 }, { clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT }], {}, false);

    expect(screen.getByRole("status", { name: "Drawn point" }).textContent).toBe("0% at 2.1.000");
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, clientX: xOf(BAR) + 2, clientY: PLOT_HEIGHT });
    });
  });

  it("still deletes a point with an Option-click, and straightens a ramp with an Option-double-click adding no point", async () => {
    const bentUpByHalf: CurvePoint[] = [{ ...twoPoints[0], bend: 0.5 }, twoPoints[1]];
    const onTheBentLine = { clientX: xOf(1.5 * BAR), clientY: PLOT_HEIGHT * (1 - (0.5 + 0.5 * (1 - 0.5 ** 2 ** 1.5))) };
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: bentUpByHalf }));
    await show("Volume");
    await pick("Pencil", user);

    await click(point(/^Volume point at 3\.1/), { clientX: xOf(2 * BAR), clientY: 0 }, { altKey: true });
    await act(async () => {
      for (const detail of [1, 2]) {
        fireEvent.mouseDown(laneArea("Volume"), { button: 0, detail, altKey: true, ...onTheBentLine });
        fireEvent.mouseUp(window, { button: 0, detail, altKey: true, ...onTheBentLine });
      }
      fireEvent.doubleClick(laneArea("Volume"), { altKey: true, ...onTheBentLine });
    });

    expect(curveEdits(bridge)).toEqual([
      edit(synthVolume, { type: "delete", tick: 2 * BAR, which: "first" }),
      edit(synthVolume, { type: "bend", tick: BAR, which: "first", bend: 0 }),
    ]);
  });

  it("names the picked tool's gesture in the lane's tooltip", async () => {
    const { user } = await renderApp(withSynth());
    await show("Volume");

    await pick("Line", user);

    expect(lane("Volume").title).toContain("Line: drag to draw a straight ramp; it replaces the points under it (hold Option not to snap).");
  });

  it("moves points as before once Pointer is picked again", async () => {
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    await pick("Pencil", user);
    await pick("Pointer", user);

    await dragPoint(point(/^Volume point at 2\.1/), { clientX: xOf(BAR), clientY: HALF_WAY_UP }, { clientX: xOf(1.5 * BAR) + 2, clientY: 0 });

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "move", fromTick: BAR, fromWhich: "first", tick: 1.5 * BAR, value: 1 })]);
  });
});

describe("drawing a repeating shape on a lane", () => {
  const tools = () => screen.getByRole("group", { name: "Automation tool" });
  const shapes = () => screen.queryByRole("group", { name: "Shape" });
  const shapeGroup = () => screen.getByRole("group", { name: "Shape" });
  const pressed = (group: HTMLElement) => within(group).getAllByRole("button").filter((button) => button.getAttribute("aria-pressed") === "true").map((button) => button.textContent);

  async function pick(group: HTMLElement, name: string, user: ReturnType<typeof userEvent.setup>) {
    within(group).getByRole("button", { name }).focus();
    await user.keyboard("{Enter}");
  }

  async function pickShape(name: string, user: ReturnType<typeof userEvent.setup>) {
    await pick(tools(), "Shape", user);
    await pick(shapeGroup(), name, user);
  }

  const drag = (from: { clientX: number; clientY: number }, to: { clientX: number; clientY: number }, init: object = {}, letGo = true) =>
    drawThrough(laneArea("Volume"), [from, to], init, letGo);

  const pressMiddle = { clientX: xOf(BAR) + 2, clientY: HALF_WAY_UP };
  const twoStepsOnAndUp = { clientX: xOf(BAR + 2 * GRID_STEP) + 2, clientY: THREE_QUARTERS_UP };

  it("picks Shape and then a shape from the keyboard, Square to start with, the shapes shown only while Shape is picked, as no edit", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    expect(shapes()).toBeNull();

    await pick(tools(), "Shape", user);
    expect(pressed(tools())).toEqual(["Shape"]);
    expect(pressed(shapeGroup())).toEqual(["Square"]);

    await pick(shapeGroup(), "Sine", user);
    expect(pressed(shapeGroup())).toEqual(["Sine"]);

    await pick(tools(), "Pencil", user);
    expect(shapes()).toBeNull();
    expect(curveEdits(bridge)).toEqual([]);
  });

  it("draws a square a cycle per grid step at the height dragged, its edges instant jumps, as one write", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Square", user);

    await drag(pressMiddle, twoStepsOnAndUp);

    const half = GRID_STEP / 2;
    expect(curveEdits(bridge)).toEqual([
      edit(synthVolume, {
        type: "write",
        points: [
          { tick: BAR, value: 0.75 },
          { tick: BAR + half, value: 0.75 },
          { tick: BAR + half, value: 0.25 },
          { tick: BAR + 2 * half, value: 0.25 },
          { tick: BAR + 2 * half, value: 0.75 },
          { tick: BAR + 3 * half, value: 0.75 },
          { tick: BAR + 3 * half, value: 0.25 },
          { tick: BAR + 4 * half, value: 0.25 },
        ],
      }),
    ]);
  });

  it("draws a triangle a cycle per grid step around where it was pressed", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Triangle", user);

    await drag(pressMiddle, twoStepsOnAndUp);

    const quarter = GRID_STEP / 4;
    const [sent] = curveEdits(bridge) as Extract<EditCommand, { type: "editCurve" }>[];
    expect(sent.edit).toEqual({
      type: "write",
      points: [0.5, 0.75, 0.25, 0.5, 0.75, 0.25, 0.5].map((value, place) => ({ tick: BAR + [0, 1, 3, 4, 5, 7, 8][place] * quarter, value })),
    });
  });

  const pointsSent = (bridge: ReturnType<typeof createFakeBridge>) =>
    (curveEdits(bridge) as Extract<EditCommand, { type: "editCurve" }>[]).map((command) => (command.edit as { points: CurvePoint[] }).points);

  it("draws a sine a cycle per grid step, peaking at the height dragged", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Sine", user);

    await drag(pressMiddle, twoStepsOnAndUp);

    const [sine] = pointsSent(bridge);
    expect(sine.filter((each) => each.value === 0.75).map((each) => each.tick)).toEqual([BAR + GRID_STEP / 4, BAR + (5 * GRID_STEP) / 4]);
    expect(sine.filter((each) => each.value === 0.25).map((each) => each.tick)).toEqual([BAR + (3 * GRID_STEP) / 4, BAR + (7 * GRID_STEP) / 4]);
    expect(sine[sine.length - 1]).toEqual({ tick: BAR + 2 * GRID_STEP, value: 0.5 });
  });

  it("draws a saw that rises to the height dragged across each grid step and jumps back down", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Saw", user);

    await drag(pressMiddle, twoStepsOnAndUp);

    expect(pointsSent(bridge)).toEqual([
      [
        { tick: BAR, value: 0.25 },
        { tick: BAR + GRID_STEP, value: 0.75 },
        { tick: BAR + GRID_STEP, value: 0.25 },
        { tick: BAR + 2 * GRID_STEP, value: 0.75 },
      ],
    ]);
  });

  it("replaces only the points under its stretch, while drawing and when dropped", async () => {
    const curve: CurvePoint[] = [
      { tick: BAR - GRID_STEP, value: 0.1 },
      { tick: BAR + GRID_STEP, value: 0.1 },
      { tick: BAR + 3 * GRID_STEP, value: 0.1 },
    ];
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: curve }));
    await show("Volume");
    await pickShape("Square", user);

    await drag(pressMiddle, twoStepsOnAndUp, {}, false);

    const tenPercent = within(lane("Volume")).getAllByRole("button", { name: /^Volume point at .*: 10%$/ });
    expect(tenPercent.map((dot) => Number(dot.dataset.tick))).toEqual([BAR - GRID_STEP, BAR + 3 * GRID_STEP]);
    expect(screen.getByRole("status", { name: "Drawn point" }).textContent).toMatch(/^75% at /);

    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...twoStepsOnAndUp });
    });
    const [sent] = curveEdits(bridge) as Extract<EditCommand, { type: "editCurve" }>[];
    const { points } = sent.edit as { points: CurvePoint[] };
    expect(points[0].tick).toBe(BAR);
    expect(points[points.length - 1].tick).toBe(BAR + 2 * GRID_STEP);
  });

  it("ends off the grid, part way through a cycle, with Option held", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Triangle", user);

    await drag(pressMiddle, { clientX: xOf(BAR + 1.5 * GRID_STEP) + 2, clientY: THREE_QUARTERS_UP }, { altKey: true });

    const [sent] = curveEdits(bridge) as Extract<EditCommand, { type: "editCurve" }>[];
    const { points } = sent.edit as { points: CurvePoint[] };
    expect(points[0].tick).toBe(Math.round(BAR + 2 * TICKS_PER_PX));
    expect(points[points.length - 1]).toEqual({ tick: Math.round(BAR + 1.5 * GRID_STEP + 2 * TICKS_PER_PX), value: 0.5 });
  });

  it("sends nothing when let go with Escape, and still adds a point with a click on empty lane", async () => {
    const { bridge, user } = await renderApp(withSynth());
    await show("Volume");
    await pickShape("Square", user);

    await drag(pressMiddle, twoStepsOnAndUp, {}, false);
    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      fireEvent.mouseUp(window, { button: 0, ...twoStepsOnAndUp });
    });
    await click(laneArea("Volume"), pressMiddle);

    expect(curveEdits(bridge)).toEqual([edit(synthVolume, { type: "add", tick: BAR, value: 0.5 })]);
  });

  it("keeps the chosen points when a drag straight up draws nothing", async () => {
    const { bridge, user } = await renderApp(withSynth({ volumeCurve: twoPoints }));
    await show("Volume");
    await click(point(/^Volume point at 2\.1/), { clientX: xOf(BAR), clientY: HALF_WAY_UP });
    await pickShape("Square", user);

    await drag(pressMiddle, { clientX: pressMiddle.clientX, clientY: 0 });

    expect(curveEdits(bridge)).toEqual([]);
    expect(point(/^Volume point at 2\.1/).dataset.selected).toBe("true");
  });

  it("names the shape gesture in the lane's tooltip", async () => {
    const { user } = await renderApp(withSynth());
    await show("Volume");

    await pick(tools(), "Shape", user);

    expect(lane("Volume").title).toContain("Shape: drag across to draw the picked shape, one cycle per grid step");
  });
});

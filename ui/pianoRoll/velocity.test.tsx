// Seam: changing how hard the selected notes are played, by the Velocity
// field and by Option-Up/Down, end to end through the UI.
//
// The bridge is faked at the IPC boundary; `respond` plays the Rust core.

import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProposalView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, high, low, onHigh, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

// The fixture's notes are both played at 100. These stand for a quiet note, and the size of one key step.
const QUIET = 40;
const STEP = 10;
const quietHigh: NoteView = { ...high, velocity: QUIET };

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas, user: userEvent.setup() };
}

const field = () => screen.queryByLabelText("Velocity") as HTMLInputElement | null;
const louderKey = (init: KeyboardEventInit = {}) => pressKey("ArrowUp", { altKey: true, ...init });
const quieterKey = (init: KeyboardEventInit = {}) => pressKey("ArrowDown", { altKey: true, ...init });
/** `note` as the core is asked to set it. */
const set = (note: NoteView, velocity: number) => ({ ...ref(note), velocity });

describe("the Velocity field", () => {
  it("is shown only while notes are selected, with the velocity of the selected note", async () => {
    const { canvas } = await renderApp();
    expect(field()).toBeNull();

    await click(canvas, onLow);

    expect(field()?.value).toBe(String(low.velocity));
  });

  it("is empty and says mixed when the selected notes differ", async () => {
    const { canvas } = await renderApp(createFakeBridge({ ...project, notes: [low, quietHigh] }));
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    expect(field()?.value).toBe("");
    expect(field()?.placeholder).toBe("mixed");
  });

  it("sets every selected note to the number typed, as one edit", async () => {
    const { bridge, canvas, user } = await renderApp(createFakeBridge({ ...project, notes: [low, quietHigh] }));
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await user.type(field()!, "64{Enter}");

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(low, 64), set(quietHigh, 64)] }]);
  });

  it("shows what the core returns and keeps the selection", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    bridge.respond = () => ({ project: { ...project, notes: [{ ...low, velocity: 64 }, high] }, notes: [ref(low)] });

    await user.clear(field()!);
    await user.type(field()!, "64{Enter}");

    expect(field()?.value).toBe("64");
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it.each(["0", "128", "loud"])("refuses %s, says the range and sends nothing", async (typed) => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);

    await user.clear(field()!);
    await user.type(field()!, `${typed}{Enter}`);

    expect(bridge.commands).toEqual([]);
    expect(screen.getByRole("alert").textContent).toContain("1 to 127");
    expect(field()?.value).toBe(String(low.velocity));
  });

  it("drops a refusal when the selection changes", async () => {
    const { canvas, user } = await renderApp();
    await click(canvas, onLow);
    await user.clear(field()!);
    await user.type(field()!, "0{Enter}");
    expect(screen.queryByRole("alert")).not.toBeNull();

    await click(canvas, onHigh);

    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("leaves mixed notes as they are when left empty", async () => {
    const { bridge, canvas, user } = await renderApp(createFakeBridge({ ...project, notes: [low, quietHigh] }));
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await user.click(field()!);
    await user.keyboard("{Enter}");

    expect(bridge.commands).toEqual([]);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("Option-Up and Option-Down", () => {
  it("make every selected note a step louder or quieter, each from where it was", async () => {
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [low, quietHigh] }));
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    const up = await louderKey();
    await quieterKey();

    expect(bridge.commands).toEqual([
      { type: "setVelocities", notes: [set(low, low.velocity + STEP), set(quietHigh, QUIET + STEP)] },
      { type: "setVelocities", notes: [set(low, low.velocity - STEP), set(quietHigh, QUIET - STEP)] },
    ]);
    expect(up.defaultPrevented).toBe(true);
  });

  it("stop a note at the loudest it can be while the others go on", async () => {
    const loudLow: NoteView = { ...low, velocity: 125 };
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [loudLow, quietHigh] }));
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await louderKey();

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(loudLow, 127), set(quietHigh, QUIET + STEP)] }]);
  });

  it("send nothing when no selected note can go further", async () => {
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [{ ...low, velocity: 127 }, high] }));
    await click(canvas, onLow);

    const up = await louderKey();

    expect(bridge.commands).toEqual([]);
    // Still ours: the page does not scroll instead.
    expect(up.defaultPrevented).toBe(true);
  });

  it("change it again for each repeat of a held key, from where the last one left it", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    // The core does as asked.
    bridge.respond = (command) => {
      const velocity = command.type === "setVelocities" ? command.notes[0].velocity : low.velocity;
      return { project: { ...project, notes: [{ ...low, velocity }, high] }, notes: [ref(low)] };
    };

    await louderKey();
    await louderKey({ repeat: true });

    expect(bridge.commands).toEqual([
      { type: "setVelocities", notes: [set(low, low.velocity + STEP)] },
      { type: "setVelocities", notes: [set(low, low.velocity + 2 * STEP)] },
    ]);
  });

  it("do nothing with no selection, and leave the key to the page", async () => {
    const { bridge } = await renderApp();

    const up = await louderKey();

    expect(bridge.commands).toEqual([]);
    expect(up.defaultPrevented).toBe(false);
  });

  it.each([{ metaKey: true }, { ctrlKey: true }, { shiftKey: true }])("do nothing with %o held as well", async (init) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await louderKey(init);

    // Shift-Option-Up is not a move either.
    expect(bridge.commands).toEqual([]);
  });

  it("do nothing while a proposal is open, so a stray key cannot discard it", async () => {
    const open: ProposalView = {
      id: 1,
      variations: [{ label: "", added: 0, removed: 0 }],
      selected: 0,
      range: { startTick: 0, endTick: 3_840 },
      removed: [],
      added: [],
      hearing: "proposal",
    };
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, proposal: open }));
    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await louderKey();

    expect(bridge.commands).toEqual([]);
  });

  it("are left to the Velocity field when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const up = await pressKey("ArrowUp", { altKey: true }, field()!);

    expect(bridge.commands).toEqual([]);
    expect(up.defaultPrevented).toBe(false);
  });

  it("are left to the chat box when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const up = await pressKey("ArrowUp", { altKey: true }, await screen.findByLabelText("Ask Claude"));

    expect(bridge.commands).toEqual([]);
    expect(up.defaultPrevented).toBe(false);
  });
});

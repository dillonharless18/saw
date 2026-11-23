// Seam: moving the selection with the arrow keys, end to end through the UI.
//
// The bridge is faked at the IPC boundary; `respond` plays the Rust core,
// which is where a move that cannot be made is refused.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProposalView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import {
  click,
  GRID_STEP,
  high,
  low,
  onHigh,
  onLow,
  pressKey,
  project,
  ref,
  useFixedRollSize,
} from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SEMITONE = 1;
// Written out, not imported: the expectation stands apart from the code.
const OCTAVE = 12;

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas };
}

const moved = (deltaTicks: number, deltaPitch: number, notes = [ref(low)]) => ({
  type: "moveNotes",
  notes,
  deltaTicks,
  deltaPitch,
});

describe("moving the selection with the arrow keys", () => {
  it.each([
    ["ArrowUp", {}, moved(0, SEMITONE)],
    ["ArrowDown", {}, moved(0, -SEMITONE)],
    ["ArrowUp", { shiftKey: true }, moved(0, OCTAVE)],
    ["ArrowDown", { shiftKey: true }, moved(0, -OCTAVE)],
    ["ArrowRight", {}, moved(GRID_STEP, 0)],
    ["ArrowLeft", {}, moved(-GRID_STEP, 0)],
  ])("%s %o moves it", async (key, init, command) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey(key, init);

    expect(bridge.commands).toEqual([command]);
    // The page does not scroll as well.
    expect(event.defaultPrevented).toBe(true);
  });

  it("moves every selected note together", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([moved(0, SEMITONE, [ref(low), ref(high)])]);
  });

  it("nudges by the step the Grid is set to", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "480" } });

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual([moved(480, 0)]);
  });

  it("keeps the selection and shows the notes where the core put them", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D3 · /);
    bridge.respond = () => ({ project: { ...project, notes: [{ ...low, pitch: low.pitch + SEMITONE }, high] }, notes: [ref(low)] });

    await pressKey("ArrowUp");

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D#3 · /);
  });

  it("is undone like any other edit, one press at a time", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("ArrowUp");

    await pressKey("z", { metaKey: true });

    expect(bridge.commands).toHaveLength(1);
    expect(bridge.undoCalls).toBe(1);
  });

  it("moves again for each repeat of a held key", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowUp");
    await pressKey("ArrowUp", { repeat: true });

    expect(bridge.commands).toHaveLength(2);
  });

  it("leaves every note where it was when the core refuses the move", async () => {
    const bridge = createFakeBridge(project);
    const { canvas } = await renderApp(bridge);
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    const before = screen.getByLabelText("Selected notes").textContent;
    const asked = bridge.projectCalls;
    bridge.respond = () => {
      // As Tauri does: the command's error text.
      throw "note 1 would be out of range";
    };

    await pressKey("ArrowDown", { shiftKey: true });

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(screen.getByLabelText("Selected notes").textContent).toBe(before);
    // The app looks again at what the core holds rather than assume.
    expect(bridge.projectCalls).toBe(asked + 1);
  });
});

describe("arrow keys that are not for the notes", () => {
  it("do nothing with no selection, and leave the key to the page", async () => {
    const { bridge } = await renderApp();

    const event = await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  // (Option-Up and Option-Down change velocity: see velocity.test.tsx.)
  it("do nothing sideways with Option held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const right = await pressKey("ArrowRight", { altKey: true });

    expect(bridge.commands).toEqual([]);
    expect(right.defaultPrevented).toBe(false);
  });

  it.each([{ metaKey: true }, { ctrlKey: true }])("do nothing with %o held", async (init) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const up = await pressKey("ArrowUp", init);
    const right = await pressKey("ArrowRight", init);

    expect(bridge.commands).toEqual([]);
    expect(up.defaultPrevented || right.defaultPrevented).toBe(false);
  });

  it("do nothing sideways with Shift held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowRight", { shiftKey: true });

    expect(bridge.commands).toEqual([]);
  });

  it("move the cursor in the chat box, not the notes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));

    await user.keyboard("up{ArrowUp}{ArrowLeft}");

    expect(bridge.commands).toEqual([]);
  });

  it("are left to the Grid menu when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("ArrowDown", {}, screen.getByLabelText("Grid"));

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("are left to the Tempo field when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("ArrowUp", {}, screen.getByLabelText("Tempo"));

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("do nothing while a proposal is open, so a stray arrow cannot discard it", async () => {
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

    await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([]);
  });
});

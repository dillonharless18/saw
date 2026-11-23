// Seam: quantising the selection with Q, end to end through the UI.
//
// The bridge is faked at the IPC boundary; `respond` plays the Rust core,
// which is where the snapping itself is done and tested.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProposalView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, GRID_STEP, high, low, onHigh, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas };
}

const quantised = (notes: NoteView[], stepTicks = GRID_STEP) => ({ type: "quantiseNotes", notes: notes.map(ref), stepTicks });

describe("quantising the selection", () => {
  it("asks the core to snap the selected notes to the grid's step", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    const event = await pressKey("q");

    expect(bridge.commands).toEqual([quantised([low, high])]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("uses the step the Grid is set to", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "960" } });

    await pressKey("Q");

    expect(bridge.commands).toEqual([quantised([low], 960)]);
  });

  it("keeps the selection and shows the notes where the core put them", async () => {
    // `low` a little late; the core brings it back to the start of the bar.
    const late: NoteView = { ...low, startTick: 30 };
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [late, high] }));
    await click(canvas, onLow);
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D3 · 1\.1\.030/);
    bridge.respond = () => ({ project, notes: [ref(low)] });

    await pressKey("q");

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(screen.getByLabelText("Selected notes").textContent).toMatch(/^D3 · 1\.1\.000/);
  });
});

describe("Q when it is not for the notes", () => {
  it("does nothing with no selection", async () => {
    const { bridge } = await renderApp();

    const event = await pressKey("q");

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("does not repeat while the key is held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("q");
    await pressKey("q", { repeat: true });

    expect(bridge.commands).toHaveLength(1);
  });

  it.each([{ metaKey: true }, { ctrlKey: true }, { altKey: true }])("does nothing with %o held", async (init) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("q", init);

    // ⌘Q in particular is Quit, and must stay the menu's.
    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("does nothing while a proposal is open, so a stray key cannot discard it", async () => {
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

    await pressKey("q");

    expect(bridge.commands).toEqual([]);
  });

  it.each(["Ask Claude", "Tempo"])("types a q in the %s field", async (label) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("q", {}, await screen.findByLabelText(label));

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("is left to the Grid menu when it has the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("q", {}, screen.getByLabelText("Grid"));

    expect(bridge.commands).toEqual([]);
  });
});

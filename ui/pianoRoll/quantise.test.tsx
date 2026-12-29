import { cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import {
  click,
  GRID_STEP,
  high,
  low,
  onHigh,
  onLow,
  openProposal,
  pressKey,
  setTheGrid,
  project,
  ref,
  useFixedRollSize,
} from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(bridge = createFakeBridge(project)) {
  const canvas = await renderLoaded(<App bridge={bridge} />);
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
    await setTheGrid(960);

    await pressKey("Q");

    expect(bridge.commands).toEqual([quantised([low], 960)]);
  });

  it("keeps the selection and shows the notes where the core put them", async () => {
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

describe("Q with nothing selected", () => {
  it("quantises every note of the track shown as one edit and leaves nothing selected", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: { ...project, doneSteps: [1] }, notes: [ref(low), ref(high)] });

    const event = await pressKey("q");

    expect(bridge.commands).toEqual([quantised([low, high])]);
    expect(event.defaultPrevented).toBe(true);
    expect(screen.queryByText(/notes? selected/)).toBeNull();
  });

  it("leaves nothing selected when it is undone and redone", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: { ...project, doneSteps: [1] }, notes: [ref(low), ref(high)] });
    await pressKey("q");
    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [], redoStep: 1 }, notes: [ref(low), ref(high)] });
    await pressKey("z", { metaKey: true });
    expect(screen.queryByText(/notes? selected/)).toBeNull();
    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [1], redoStep: null }, notes: [ref(low), ref(high)] });

    await pressKey("Z", { metaKey: true, shiftKey: true });

    expect(bridge.redoCalls).toBe(1);
    expect(screen.queryByText(/notes? selected/)).toBeNull();
  });

  it("does nothing on a track with no notes", async () => {
    const { bridge } = await renderApp(createFakeBridge({ ...project, notes: [] }));

    const event = await pressKey("q");

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

const snapped = (notes: NoteView[], stepTicks = GRID_STEP) => ({ type: "snapNoteEnds", notes: notes.map(ref), stepTicks });
const optionQ = { altKey: true, code: "KeyQ" };

describe("snapping lengths with ⌥Q", () => {
  it("snaps the selected notes' lengths to the grid's step and keeps them selected", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respond = () => ({ project, notes: [ref(low)] });

    const event = await pressKey("œ", optionQ);

    expect(bridge.commands).toEqual([snapped([low])]);
    expect(event.defaultPrevented).toBe(true);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("snaps every note of the track shown with nothing selected and leaves nothing selected", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: { ...project, doneSteps: [1] }, notes: [ref(low), ref(high)] });

    await pressKey("œ", optionQ);

    expect(bridge.commands).toEqual([snapped([low, high])]);
    expect(screen.queryByText(/notes? selected/)).toBeNull();
  });

  it("leaves Q's own command alone: Q sends no length", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("q");

    expect(bridge.commands).toEqual([{ type: "quantiseNotes", notes: [ref(low)], stepTicks: GRID_STEP }]);
  });
});

describe("Q when it is not for the notes", () => {
  it("does not repeat while the key is held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("q");
    await pressKey("q", { repeat: true });

    expect(bridge.commands).toHaveLength(1);
  });

  it.each([{ metaKey: true }, { ctrlKey: true }])("does nothing with %o held, so ⌘Q stays the menu's Quit", async (init) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressKey("q", init);

    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(false);
  });

  it("does nothing while a proposal is open, so a stray key cannot discard it", async () => {
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, proposal: openProposal }));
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

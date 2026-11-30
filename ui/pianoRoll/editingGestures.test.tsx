// Seam: hand-editing gestures in the piano roll, end to end through the UI.
//
// The bridge is faked at the IPC boundary; `respond` plays the Rust core.
// The roll is laid out and clicked through `testing/rollFixture.ts`.

import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import {
  addNoteByHand,
  click,
  doubleClick,
  drag,
  GRID_STEP,
  GUTTER,
  high,
  highEnd,
  low,
  onHigh,
  onLow,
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

describe("adding notes", () => {
  it("adds a one-step note on the grid cell clicked and selects it", async () => {
    const { bridge, canvas } = await renderApp();
    const added: NoteView = { clipId: 1, noteId: 3, trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100 };
    bridge.respond = () => ({ project: { ...project, notes: [low, high, added] }, notes: [ref(added)] });

    // Grid x 250 = tick 2_500, snapped down to the 1/16 step at 2_400;
    // y 230 is row 11 from the top: pitch 60.
    await addNoteByHand(canvas, { clientX: GUTTER + 250, clientY: 230 });

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100 },
    ]);
    expect(await screen.findByText("1 note selected")).toBeTruthy();
  });

  it("adds nothing for a single click on empty grid, and lets go of the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await click(canvas, { clientX: GUTTER + 250, clientY: 230 }, { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(screen.queryByText(/selected/)).toBeNull();
  });

  it("adds one note a grid step long at the snapped cell double-clicked", async () => {
    const { bridge, canvas } = await renderApp();

    await doubleClick(canvas, { clientX: GUTTER + 250, clientY: 230 });

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100 },
    ]);
  });

  it("only selects a double-clicked note", async () => {
    const { bridge, canvas } = await renderApp();

    await doubleClick(canvas, onLow);

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });
});

describe("selecting notes", () => {
  it("selects a clicked note, and shift-click adds another, without editing", async () => {
    const { bridge, canvas } = await renderApp();

    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await click(canvas, onHigh, { shiftKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
  });

  it("box-selects the notes a drag over empty grid touches", async () => {
    const { bridge, canvas } = await renderApp();

    // Grid x 300–500, y 0–100 covers `high` only.
    await drag(canvas, { clientX: GUTTER + 300, clientY: 0 }, { clientX: GUTTER + 500, clientY: 100 });

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
  });

  it("clicking one note of a selection, without dragging, selects just that note", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await click(canvas, onHigh);

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
  });

  it("shift-clicking empty grid neither adds a note nor drops the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await click(canvas, { clientX: GUTTER + 250, clientY: 230 }, { shiftKey: true });

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("clears the selection on Escape", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);

    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });

    expect(screen.queryByText(/selected/)).toBeNull();
  });
});

describe("moving, resizing and deleting", () => {
  it("drags the whole selection by whole grid steps and semitones", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    // 30 px right = 300 ticks, rounding to one 1/16 step; 2 rows up.
    await drag(canvas, onHigh, { clientX: onHigh.clientX + 30, clientY: onHigh.clientY - 40 });

    expect(bridge.commands).toEqual([
      { type: "moveNotes", notes: [ref(low), ref(high)], deltaTicks: GRID_STEP, deltaPitch: 2 },
    ]);
  });

  it("dragging an unselected note moves just that note", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await drag(canvas, onHigh, { clientX: onHigh.clientX + 30, clientY: onHigh.clientY });

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: GRID_STEP, deltaPitch: 0 }]);
  });

  it("drags a note's right edge to resize it", async () => {
    const { bridge, canvas } = await renderApp();

    // 50 px right = 500 ticks, rounding to two 1/16 steps.
    await drag(canvas, highEnd, { clientX: highEnd.clientX + 50, clientY: highEnd.clientY });

    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [ref(high)], deltaTicks: 480 }]);
  });

  it("sends no edit for a drag that rounds to no change", async () => {
    const { bridge, canvas } = await renderApp();

    await drag(canvas, onHigh, { clientX: onHigh.clientX + 5, clientY: onHigh.clientY });

    expect(bridge.commands).toEqual([]);
  });

  it("deletes the selection with Delete and redraws from what the core returns", async () => {
    const { bridge, canvas } = await renderApp();
    bridge.respond = () => ({ project: { ...project, notes: [high] }, notes: [] });
    await click(canvas, onLow);

    await act(async () => {
      fireEvent.keyDown(window, { key: "Delete", code: "Delete" });
    });

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low)] }]);
    expect(screen.queryByText(/selected/)).toBeNull();
  });

  it("uses the chosen grid size for new notes", async () => {
    const { bridge, canvas } = await renderApp();

    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "480" } });
    await addNoteByHand(canvas, { clientX: GUTTER + 300, clientY: 230 });

    // Grid x 300 = tick 3_000, snapped down to 2_880 on the 1/8 grid; the note is 1/8 long.
    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_880, durationTicks: 480, velocity: 100 },
    ]);
  });
});

describe("undo and redo", () => {
  const pressZ = (init: object = {}) =>
    act(async () => {
      fireEvent.keyDown(window, { key: "z", code: "KeyZ", metaKey: true, ...init });
    });

  it("undoes with ⌘Z, redraws from what the core returns and selects the notes that came back", async () => {
    const { bridge } = await renderApp(createFakeBridge({ ...project, notes: [high] }));
    // The core undoes a delete: `low` is back.
    bridge.respondHistory = () => ({ project, notes: [ref(low)] });

    await pressZ();

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.redoCalls).toBe(0);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("redoes with ⇧⌘Z", async () => {
    const { bridge } = await renderApp();

    // With Shift held the key reports itself as an upper-case Z.
    await pressZ({ key: "Z", shiftKey: true });

    expect(bridge.redoCalls).toBe(1);
    expect(bridge.undoCalls).toBe(0);
  });

  it("drops notes an undo removed from the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    // The core undoes the add of `high`.
    bridge.respondHistory = () => ({ project: { ...project, notes: [low] }, notes: [] });

    await pressZ();

    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("leaves Z without ⌘, and ⌘Z in a text field, alone", async () => {
    const bridge = createFakeBridge(project);
    await renderLoaded(
      <>
        <App bridge={bridge} />
        <input aria-label="chat" />
      </>,
    );

    await pressZ({ metaKey: false });
    await act(async () => {
      fireEvent.keyDown(screen.getByLabelText("chat"), { key: "z", code: "KeyZ", metaKey: true });
    });

    expect(bridge.undoCalls).toBe(0);
    expect(bridge.redoCalls).toBe(0);
  });
});

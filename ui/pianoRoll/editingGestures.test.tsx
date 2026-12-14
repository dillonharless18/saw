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

const ROW_PX = 20;
const EIGHTH = 480;
const atTick2500OnPitch60 = { clientX: GUTTER + 250, clientY: 230 };

describe("adding notes", () => {
  it("adds a one-step note on the grid cell clicked and selects it", async () => {
    const { bridge, canvas } = await renderApp();
    const added: NoteView = { clipId: 1, noteId: 3, trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100, lyric: "" };
    bridge.respond = () => ({ project: { ...project, notes: [low, high, added] }, notes: [ref(added)] });

    await addNoteByHand(canvas, atTick2500OnPitch60);

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100 },
    ]);
    expect(await screen.findByText("1 note selected")).toBeTruthy();
  });

  it("adds nothing for a single click on empty grid, and lets go of the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await click(canvas, atTick2500OnPitch60, { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(screen.queryByText(/selected/)).toBeNull();
  });

  it("adds one note a grid step long at the snapped cell double-clicked", async () => {
    const { bridge, canvas } = await renderApp();

    await doubleClick(canvas, atTick2500OnPitch60);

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

    const cornerOfABoxAroundHighOnly = { clientX: GUTTER + 300, clientY: 0 };
    const itsOtherCorner = { clientX: GUTTER + 500, clientY: 100 };
    await drag(canvas, cornerOfABoxAroundHighOnly, itsOtherCorner);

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

    await click(canvas, atTick2500OnPitch60, { shiftKey: true });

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

    const threeHundredTicksRightAndTwoRowsUp = { clientX: onHigh.clientX + 30, clientY: onHigh.clientY - 2 * ROW_PX };
    await drag(canvas, onHigh, threeHundredTicksRightAndTwoRowsUp);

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

    const fiveHundredTicksRight = { clientX: highEnd.clientX + 50, clientY: highEnd.clientY };
    await drag(canvas, highEnd, fiveHundredTicksRight);

    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [ref(high)], deltaTicks: 2 * GRID_STEP }]);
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

  it("uses the chosen grid size for new notes, snapping to it and as long as it", async () => {
    const { bridge, canvas } = await renderApp();

    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: String(EIGHTH) } });
    const atTick3000 = { clientX: GUTTER + 300, clientY: 230 };
    await addNoteByHand(canvas, atTick3000);

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_880, durationTicks: EIGHTH, velocity: 100 },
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
    const undoingTheDeleteOfLow = () => ({ project, notes: [ref(low)] });
    bridge.respondHistory = undoingTheDeleteOfLow;

    await pressZ();

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.redoCalls).toBe(0);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("redoes with ⇧⌘Z", async () => {
    const { bridge } = await renderApp();

    const upperCaseZAsShiftReportsIt = { key: "Z", shiftKey: true };
    await pressZ(upperCaseZAsShiftReportsIt);

    expect(bridge.redoCalls).toBe(1);
    expect(bridge.undoCalls).toBe(0);
  });

  it("drops notes an undo removed from the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    const undoingTheAddOfHigh = () => ({ project: { ...project, notes: [low] }, notes: [] });
    bridge.respondHistory = undoingTheAddOfHigh;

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

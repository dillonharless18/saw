// Seam: hand-editing gestures in the piano roll, end to end through the UI.
//
// The transport is faked at the IPC boundary; `respond` plays the Rust core.
// jsdom has no layout, so the canvas is given a fixed size and sits at the
// page origin: clientX/clientY are canvas pixels. The 44 px key gutter comes
// first, so grid x = clientX − 44.
//
// The project below fits the view to pitches 48–71 over 2 bars:
// 768 px wide (0.1 px per tick) and 24 rows of 20 px.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeTransport, emptyProject } from "../testing/fakeTransport";
import type { NoteView, ProjectView } from "../transport";

const GUTTER = 44;
const low: NoteView = { clipId: 1, noteId: 1, pitch: 50, startTick: 0, durationTicks: 960, velocity: 100 };
const high: NoteView = { clipId: 1, noteId: 2, pitch: 69, startTick: 3_840, durationTicks: 480, velocity: 100 };
const project: ProjectView = { ...emptyProject, notes: [low, high] };

// Centres and right edges on screen: `low` spans x 44–140, y 420–440;
// `high` spans x 428–476, y 40–60.
const onLow = { clientX: 90, clientY: 430 };
const onHigh = { clientX: 450, clientY: 50 };
const highEnd = { clientX: 474, clientY: 50 };

const ref = (n: NoteView) => ({ clipId: n.clipId, noteId: n.noteId });

/** jsdom has no ResizeObserver; report a fixed canvas size instead. */
class FixedSizeObserver {
  constructor(private callback: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
  observe() {
    this.callback([{ contentRect: { width: GUTTER + 768, height: 480 } }]);
  }
  disconnect() {}
}

beforeEach(() => {
  globalThis.ResizeObserver = FixedSizeObserver as unknown as typeof ResizeObserver;
});
afterEach(cleanup);

async function renderApp(transport = createFakeTransport(project)) {
  render(<App transport={transport} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // The canvas appears before the roll has rendered with its measured size;
  // let that render land so presses hit a laid-out grid.
  await act(async () => {});
  return { transport, canvas };
}

/** Press at `from`, move to `to`, release there — all with the left button. */
async function drag(canvas: HTMLElement, from: object, to: object, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(canvas, { button: 0, ...from, ...init });
    fireEvent.mouseMove(window, { ...to, ...init });
    fireEvent.mouseUp(window, { ...to, ...init });
  });
}

const click = (canvas: HTMLElement, at: object, init: object = {}) => drag(canvas, at, at, init);

describe("adding notes", () => {
  it("adds a one-step note on the grid cell clicked and selects it", async () => {
    const { transport, canvas } = await renderApp();
    const added: NoteView = { clipId: 1, noteId: 3, pitch: 60, startTick: 2_400, durationTicks: 240, velocity: 100 };
    transport.respond = () => ({ project: { ...project, notes: [low, high, added] }, notes: [ref(added)] });

    // Grid x 250 = tick 2_500, snapped down to the 1/16 step at 2_400;
    // y 230 is row 11 from the top: pitch 60.
    await click(canvas, { clientX: GUTTER + 250, clientY: 230 });

    expect(transport.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: 240, velocity: 100 },
    ]);
    expect(await screen.findByText("1 note selected")).toBeTruthy();
  });
});

describe("selecting notes", () => {
  it("selects a clicked note, and shift-click adds another, without editing", async () => {
    const { transport, canvas } = await renderApp();

    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await click(canvas, onHigh, { shiftKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(transport.commands).toEqual([]);
  });

  it("box-selects the notes a drag over empty grid touches", async () => {
    const { transport, canvas } = await renderApp();

    // Grid x 300–500, y 0–100 covers `high` only.
    await drag(canvas, { clientX: GUTTER + 300, clientY: 0 }, { clientX: GUTTER + 500, clientY: 100 });

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(transport.commands).toEqual([]);
  });

  it("clicking one note of a selection, without dragging, selects just that note", async () => {
    const { transport, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await click(canvas, onHigh);

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(transport.commands).toEqual([]);
  });

  it("shift-clicking empty grid neither adds a note nor drops the selection", async () => {
    const { transport, canvas } = await renderApp();
    await click(canvas, onLow);

    await click(canvas, { clientX: GUTTER + 250, clientY: 230 }, { shiftKey: true });

    expect(transport.commands).toEqual([]);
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
    const { transport, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    // 30 px right = 300 ticks, rounding to one 1/16 step; 2 rows up.
    await drag(canvas, onHigh, { clientX: onHigh.clientX + 30, clientY: onHigh.clientY - 40 });

    expect(transport.commands).toEqual([
      { type: "moveNotes", notes: [ref(low), ref(high)], deltaTicks: 240, deltaPitch: 2 },
    ]);
  });

  it("dragging an unselected note moves just that note", async () => {
    const { transport, canvas } = await renderApp();
    await click(canvas, onLow);

    await drag(canvas, onHigh, { clientX: onHigh.clientX + 30, clientY: onHigh.clientY });

    expect(transport.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: 240, deltaPitch: 0 }]);
  });

  it("drags a note's right edge to resize it", async () => {
    const { transport, canvas } = await renderApp();

    // 50 px right = 500 ticks, rounding to two 1/16 steps.
    await drag(canvas, highEnd, { clientX: highEnd.clientX + 50, clientY: highEnd.clientY });

    expect(transport.commands).toEqual([{ type: "resizeNotes", notes: [ref(high)], deltaTicks: 480 }]);
  });

  it("sends no edit for a drag that rounds to no change", async () => {
    const { transport, canvas } = await renderApp();

    await drag(canvas, onHigh, { clientX: onHigh.clientX + 5, clientY: onHigh.clientY });

    expect(transport.commands).toEqual([]);
  });

  it("deletes the selection with Delete and redraws from what the core returns", async () => {
    const { transport, canvas } = await renderApp();
    transport.respond = () => ({ project: { ...project, notes: [high] }, notes: [] });
    await click(canvas, onLow);

    await act(async () => {
      fireEvent.keyDown(window, { key: "Delete", code: "Delete" });
    });

    expect(transport.commands).toEqual([{ type: "deleteNotes", notes: [ref(low)] }]);
    expect(screen.queryByText(/selected/)).toBeNull();
  });

  it("uses the chosen grid size for new notes", async () => {
    const { transport, canvas } = await renderApp();

    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "480" } });
    await click(canvas, { clientX: GUTTER + 300, clientY: 230 });

    // Grid x 300 = tick 3_000, snapped down to 2_880 on the 1/8 grid; the note is 1/8 long.
    expect(transport.commands).toEqual([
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
    const { transport } = await renderApp(createFakeTransport({ ...project, notes: [high] }));
    // The core undoes a delete: `low` is back.
    transport.respondHistory = () => ({ project, notes: [ref(low)] });

    await pressZ();

    expect(transport.undoCalls).toBe(1);
    expect(transport.redoCalls).toBe(0);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("redoes with ⇧⌘Z", async () => {
    const { transport } = await renderApp();

    // With Shift held the key reports itself as an upper-case Z.
    await pressZ({ key: "Z", shiftKey: true });

    expect(transport.redoCalls).toBe(1);
    expect(transport.undoCalls).toBe(0);
  });

  it("drops notes an undo removed from the selection", async () => {
    const { transport, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    // The core undoes the add of `high`.
    transport.respondHistory = () => ({ project: { ...project, notes: [low] }, notes: [] });

    await pressZ();

    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("leaves Z without ⌘, and ⌘Z in a text field, alone", async () => {
    const transport = createFakeTransport(project);
    render(
      <>
        <App transport={transport} />
        <input aria-label="chat" />
      </>,
    );
    await screen.findByLabelText("Piano roll");

    await pressZ({ metaKey: false });
    await act(async () => {
      fireEvent.keyDown(screen.getByLabelText("chat"), { key: "z", code: "KeyZ", metaKey: true });
    });

    expect(transport.undoCalls).toBe(0);
    expect(transport.redoCalls).toBe(0);
  });
});

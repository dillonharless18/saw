// Seam: duplicating the selection with ⌘D, end to end through the UI.
//
// The bridge is faked at the IPC boundary; `respondBatch` plays the Rust
// core, which makes the copies as one undo step or none at all.

import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, high, low, onHigh, onLow, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

// `low` is a quarter note at the very start: its copy starts where it ends.
const LOW_END = low.startTick + low.durationTicks;
const copyOfLow: NoteView = { ...low, noteId: 3, startTick: LOW_END };
/** The project once the core has made the copy, as its step 1. */
const withCopy: ProjectView = { ...project, notes: [low, high, copyOfLow], doneSteps: [1] };

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas };
}

/** Press a key with focus on the window. */
async function press(key: string, init: KeyboardEventInit = {}) {
  let event!: KeyboardEvent;
  await act(async () => {
    event = new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true, ...init });
    window.dispatchEvent(event);
  });
  return event;
}
const pressDuplicate = (init: KeyboardEventInit = {}) => press("d", { metaKey: true, ...init });

const readout = () => screen.getByLabelText("Selected notes").textContent;
const alert = () => screen.queryByRole("alert")?.textContent ?? null;

describe("duplicating the selection", () => {
  it("copies the selected note straight after itself, as one edit", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const event = await pressDuplicate();

    expect(bridge.batches).toEqual([
      [{ type: "addNote", trackId: 1, pitch: low.pitch, startTick: LOW_END, durationTicks: low.durationTicks, velocity: low.velocity }],
    ]);
    expect(bridge.commands).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("copies several notes together, keeping their spacing", async () => {
    // A second note an eighth long, a beat after `low` ends: the pair spans 0 to 2_400.
    const later: NoteView = { clipId: 1, noteId: 2, pitch: 69, startTick: 1_920, durationTicks: 480, velocity: 80 };
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [low, later] }));
    await click(canvas, onLow);
    await click(canvas, { clientX: 44 + 200, clientY: 50 }, { shiftKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();

    await pressDuplicate();

    expect(bridge.batches).toEqual([
      [
        { type: "addNote", trackId: 1, pitch: 50, startTick: 2_400, durationTicks: 960, velocity: 100 },
        { type: "addNote", trackId: 1, pitch: 69, startTick: 4_320, durationTicks: 480, velocity: 80 },
      ],
    ]);
  });

  it("selects the copies, so pressing again repeats the phrase", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });

    await pressDuplicate();
    expect(readout()).toMatch(/^D3 · 1\.2/);
    await pressDuplicate();

    expect(bridge.batches[1]).toEqual([
      { type: "addNote", trackId: 1, pitch: low.pitch, startTick: 2 * LOW_END, durationTicks: low.durationTicks, velocity: low.velocity },
    ]);
  });

  it("selects the originals again when the duplicate is undone", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });
    await pressDuplicate();
    // The core undoes step 1: the copy is gone, and the step can be redone.
    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [], redoStep: 1 }, notes: [] });

    await press("z", { metaKey: true });

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(readout()).toMatch(/^D3 · 1\.1/);
  });

  it("walks the selection back one phrase at a time as repeated duplicates are undone", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    const second: NoteView = { ...low, noteId: 4, startTick: 2 * LOW_END };
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });
    await pressDuplicate();
    const withBoth = { ...withCopy, notes: [...withCopy.notes, second], doneSteps: [1, 2] };
    bridge.respondBatch = () => ({ project: withBoth, notes: [ref(second)] });
    await pressDuplicate();

    // Undo step 2: the second copy goes, the first copy (what it was made from) is selected.
    bridge.respondHistory = () => ({ project: { ...withCopy, redoStep: 2 }, notes: [] });
    await press("z", { metaKey: true });
    expect(readout()).toMatch(/^D3 · 1\.2/);

    // Undo step 1: the first copy goes, the original is selected.
    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [], redoStep: 1 }, notes: [] });
    await press("z", { metaKey: true });
    expect(readout()).toMatch(/^D3 · 1\.1/);
  });

  it("leaves the selection alone when a later undo has nothing to undo", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });
    await pressDuplicate();
    const undone = { ...project, doneSteps: [], redoStep: 1 };
    bridge.respondHistory = () => ({ project: undone, notes: [] });
    await press("z", { metaKey: true });
    await click(canvas, onHigh);
    expect(readout()).toMatch(/^A4 · /);

    // Nothing left to undo: the core hands the same project back.
    await press("z", { metaKey: true });

    expect(readout()).toMatch(/^A4 · /);
  });

  it("forgets a duplicate when another project takes its place", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });
    await pressDuplicate();
    // Another project is opened: same note ids, and its steps count from 1 again.
    bridge.pickedInOpenPanel = { project: { ...project, doneSteps: [1] }, name: "Other" };
    await press("o", { metaKey: true });
    await screen.findByText("Other");
    // The roll is a new one for the new project.
    await act(async () => {});
    await click(screen.getByLabelText("Piano roll"), onHigh);

    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [], redoStep: 1 }, notes: [] });
    await press("z", { metaKey: true });

    expect(readout()).toMatch(/^A4 · /);
  });

  it("does not repeat while the keys are held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressDuplicate();
    await pressDuplicate({ repeat: true });

    expect(bridge.batches).toHaveLength(1);
  });
});

describe("a duplicate that cannot be made", () => {
  it("is not sent when a copy would start beyond the end of the project, and says so", async () => {
    // `low` and `high` together span 0 to 4_320, so the copy of `high` would start at 8_160: past the 2 bars.
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    await pressDuplicate();

    expect(bridge.batches).toEqual([]);
    expect(alert()).toMatch(/Could not duplicate.*end of the project/);
    expect(screen.getByText("2 notes selected")).toBeTruthy();
  });

  it("shows the core's reason when the core refuses it, and keeps the selection", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => {
      throw "no clip on track 1 at tick 960";
    };

    await pressDuplicate();

    expect(alert()).toBe("Could not duplicate: no clip on track 1 at tick 960");
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("drops an earlier message once a duplicate works", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    bridge.respondBatch = () => {
      throw "refused";
    };
    await pressDuplicate();
    bridge.respondBatch = () => ({ project: withCopy, notes: [ref(copyOfLow)] });

    await pressDuplicate();

    expect(alert()).toBeNull();
  });
});

describe("⌘D when there is nothing to duplicate", () => {
  it("does nothing with no selection, but still keeps the key from the browser", async () => {
    const { bridge } = await renderApp();

    const event = await pressDuplicate();

    expect(bridge.batches).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("is left alone in the chat box", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));

    await user.keyboard("{Meta>}d{/Meta}");

    expect(bridge.batches).toEqual([]);
  });
});

// Seam: copying, cutting and pasting notes with ⌘C, ⌘X and ⌘V, end to end
// through the UI.
//
// The bridge is faked at the IPC boundary; `respond` and `respondBatch` play
// the Rust core. What was copied is held by the app, not the system clipboard.

import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, high, low, onHigh, onLow, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(() => {
  cleanup();
  window.getSelection()?.removeAllRanges();
});

const BEAT = 960;
/** `low` as the core is asked to add it at `startTick`. */
const lowAt = (startTick: number) => ({
  type: "addNote",
  trackId: 1,
  pitch: low.pitch,
  startTick,
  durationTicks: low.durationTicks,
  velocity: low.velocity,
});
const pasted: NoteView = { ...low, noteId: 3, startTick: 2 * BEAT };
/** The project once the core has pasted `low` at beat 3, as its step 1. */
const withPasted: ProjectView = { ...project, notes: [low, high, pasted], doneSteps: [1] };

async function renderApp(bridge = createFakeBridge(project)) {
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return { bridge, canvas };
}

/** Press a key with ⌘ held and focus on the window. */
async function pressCommand(key: string, init: KeyboardEventInit = {}) {
  let event!: KeyboardEvent;
  await act(async () => {
    event = new KeyboardEvent("keydown", { key, code: key, metaKey: true, bubbles: true, cancelable: true, ...init });
    window.dispatchEvent(event);
  });
  return event;
}

const movePlayhead = (bridge: ReturnType<typeof createFakeBridge>, tick: number) => act(() => bridge.emitPlayhead(tick));
const readout = () => screen.queryByLabelText("Selected notes")?.textContent ?? null;
const alert = () => screen.queryByRole("alert")?.textContent ?? null;

describe("copy and paste", () => {
  it("pastes the copied note at the playhead, as one edit", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const copy = await pressCommand("c");
    await movePlayhead(bridge, 2 * BEAT);
    const paste = await pressCommand("v");

    expect(bridge.batches).toEqual([[lowAt(2 * BEAT)]]);
    // Copying changes nothing.
    expect(bridge.commands).toEqual([]);
    expect(copy.defaultPrevented && paste.defaultPrevented).toBe(true);
  });

  it("keeps several notes as far apart as they were", async () => {
    // A second note two beats after `low` starts.
    const later: NoteView = { clipId: 1, noteId: 2, pitch: 69, startTick: 2 * BEAT, durationTicks: 480, velocity: 80 };
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, notes: [low, later] }));
    await click(canvas, onLow);
    // 0.1 px per tick after the 44 px gutter: x 250 is inside `later`; y 50 is its row.
    await click(canvas, { clientX: 44 + 210, clientY: 50 }, { shiftKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();

    await pressCommand("c");
    await movePlayhead(bridge, BEAT);
    await pressCommand("v");

    expect(bridge.batches).toEqual([
      [lowAt(BEAT), { type: "addNote", trackId: 1, pitch: 69, startTick: 3 * BEAT, durationTicks: 480, velocity: 80 }],
    ]);
  });

  it("selects what was pasted", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    await movePlayhead(bridge, 2 * BEAT);
    bridge.respondBatch = () => ({ project: withPasted, notes: [ref(pasted)] });

    await pressCommand("v");

    expect(readout()).toMatch(/^D3 · 1\.3/);
  });

  it("pastes again wherever the playhead is moved to", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");

    await movePlayhead(bridge, BEAT);
    await pressCommand("v");
    await movePlayhead(bridge, 3 * BEAT);
    await pressCommand("v");

    expect(bridge.batches).toEqual([[lowAt(BEAT)], [lowAt(3 * BEAT)]]);
  });

  it("pastes on the grid step a moving playhead is in, even just before the end of the project", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");

    await movePlayhead(bridge, BEAT + 200);
    await pressCommand("v");
    // The project is 7_680 ticks long; the last 1/16 step starts at 7_440.
    await movePlayhead(bridge, 7_670);
    await pressCommand("v");

    expect(bridge.batches).toEqual([[lowAt(BEAT)], [lowAt(7_440)]]);
    expect(alert()).toBeNull();
  });

  it("selects what was selected before again when the paste is undone", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    await click(canvas, onHigh);
    await movePlayhead(bridge, 2 * BEAT);
    bridge.respondBatch = () => ({ project: withPasted, notes: [ref(pasted)] });
    await pressCommand("v");
    bridge.respondHistory = () => ({ project: { ...project, doneSteps: [], redoStep: 1 }, notes: [] });

    await pressCommand("z");

    expect(readout()).toMatch(/^A4 · /);
  });

  it("carries what was copied into another project", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    bridge.pickedInOpenPanel = { project: { ...project, notes: [] }, name: "Other" };
    await pressCommand("o");
    await screen.findByText("Other");

    await pressCommand("v");

    expect(bridge.batches).toEqual([[lowAt(0)]]);
  });

  it("carries what was copied into a new project", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "New" }));
    await user.click(screen.getByRole("button", { name: "Create" }));
    await act(async () => {});
    expect(bridge.newProjectCalls).toHaveLength(1);

    await pressCommand("v");

    expect(bridge.batches).toEqual([[lowAt(0)]]);
  });

  it("does not paste again while the keys are held", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");

    await pressCommand("v");
    await pressCommand("v", { repeat: true });

    expect(bridge.batches).toHaveLength(1);
  });
});

describe("cut", () => {
  it("deletes the selection as one edit and keeps it to paste", async () => {
    const { bridge, canvas } = await renderApp();
    bridge.respond = () => ({ project: { ...project, notes: [high] }, notes: [] });
    await click(canvas, onLow);

    const cut = await pressCommand("x");
    await movePlayhead(bridge, BEAT);
    await pressCommand("v");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low)] }]);
    expect(bridge.batches).toEqual([[lowAt(BEAT)]]);
    expect(cut.defaultPrevented).toBe(true);
  });
});

describe("a paste that cannot be made", () => {
  it("is not sent when a note would start beyond the end of the project, and says so", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    await pressCommand("c");
    // Two bars long: `high`, a bar after `low`, would land in bar 3.
    await movePlayhead(bridge, 3_840);

    await pressCommand("v");

    expect(bridge.batches).toEqual([]);
    expect(alert()).toMatch(/Could not paste.*end of the project/);
  });

  it("shows the core's reason when the core refuses it", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    bridge.respondBatch = () => {
      throw "no clip on track 1 at tick 0";
    };

    await pressCommand("v");

    expect(alert()).toBe("Could not paste: no clip on track 1 at tick 0");
  });
});

describe("keys that are not for the notes", () => {
  it("leaves ⌘V alone when nothing has been copied", async () => {
    const { bridge } = await renderApp();

    const paste = await pressCommand("v");

    expect(bridge.batches).toEqual([]);
    expect(paste.defaultPrevented).toBe(false);
  });

  it("keeps what was copied when ⌘C or ⌘X is pressed with nothing selected", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    await pressCommand("Escape", { metaKey: false });
    expect(readout()).toBeNull();

    const copy = await pressCommand("c");
    await pressCommand("x");
    await pressCommand("v");

    expect(copy.defaultPrevented).toBe(false);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([[lowAt(0)]]);
  });

  it("copies selected text, not the notes, when text is selected on the page", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onHigh);
    await pressCommand("c");
    await click(canvas, onLow);
    const words = screen.getByText("1 note selected");
    window.getSelection()?.selectAllChildren(words);

    const copy = await pressCommand("c");
    const cut = await pressCommand("x");

    expect(copy.defaultPrevented || cut.defaultPrevented).toBe(false);
    expect(bridge.commands).toEqual([]);
    // What was copied before is still what pastes.
    window.getSelection()?.removeAllRanges();
    await pressCommand("v");
    expect(bridge.batches[0][0]).toMatchObject({ pitch: high.pitch });
  });

  it("copies notes again once the roll is clicked, whatever text was selected before", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    window.getSelection()?.selectAllChildren(screen.getByText("1 note selected"));

    await click(canvas, onHigh);
    const copy = await pressCommand("c");
    await pressCommand("v");

    expect(copy.defaultPrevented).toBe(true);
    expect(bridge.batches[0][0]).toMatchObject({ pitch: high.pitch });
  });

  it.each(["Ask Claude", "Tempo", "Bars"])("leaves all three keys to the %s field", async (label) => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    const field = await screen.findByLabelText(label);

    const events = [];
    for (const key of ["c", "x", "v"]) {
      const event = new KeyboardEvent("keydown", { key, metaKey: true, bubbles: true, cancelable: true });
      await act(async () => {
        field.dispatchEvent(event);
      });
      events.push(event);
    }

    expect(events.some((event) => event.defaultPrevented)).toBe(false);
    expect(bridge.batches).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });

  it("types and pastes text in the chat box as usual", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressCommand("c");
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));

    await user.keyboard("{Meta>}v{/Meta}{Meta>}x{/Meta}");

    expect(bridge.batches).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });
});

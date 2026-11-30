// Seam: the step grid, through the UI: a drum track's pads against the
// Grid setting's steps, worked on with the same clicks and drags as a synth's notes.
//
// The bridge is faked at the IPC boundary. jsdom lays nothing out, so the
// grid is given a fixed size: after the 76 px gutter of pad names, 736 px
// for two bars, which is 23 px to a 1/16 step; and 480 px tall, 60 px to
// each of the eight pads, the open hat at the top and the kick at the foot.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { PAD_GUTTER } from "./pianoRoll/PianoRoll";
import { createFakeBridge, PADS, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { addNoteByHand, click, doubleClick, drag, GRID_STEP, openProposal, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { useCanvasStandIn } from "./testing/canvasStandIn";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const DRUMS = 2;
const KICK = PADS[0].pitch;
const SNARE = PADS[1].pitch;
const OPEN_HAT = PADS[7].pitch;
/** How wide a 1/16 step and how tall a pad's row are at the fixed size. */
const STEP_PX = 23;
const ROW_PX = 60;
/** The velocity every new hit is given. */
const HIT_VELOCITY = 100;
const EIGHTH = 2 * GRID_STEP;

/** The middle of the cell at 1/16 step `step` (from 0) of the pad `pitch`. */
const cell = (step: number, pitch: number) => ({
  clientX: PAD_GUTTER + (step + 0.5) * STEP_PX,
  clientY: (OPEN_HAT - pitch + 0.5) * ROW_PX,
});
/** A pad's name, in the gutter. */
const padName = (pitch: number) => ({ clientX: 20, clientY: (OPEN_HAT - pitch + 0.5) * ROW_PX });

let nextId = 0;
/** A hit on `pitch` at 1/16 step `step`. */
const hitAt = (step: number, pitch: number, startTick = step * GRID_STEP): NoteView => ({
  clipId: 2,
  noteId: (nextId += 1),
  trackId: DRUMS,
  pitch,
  startTick,
  durationTicks: GRID_STEP,
  velocity: HIT_VELOCITY,
});
const addHit = (step: number, pitch: number, durationTicks = GRID_STEP) => ({
  type: "addNote",
  trackId: DRUMS,
  pitch,
  startTick: step * GRID_STEP,
  durationTicks,
  velocity: HIT_VELOCITY,
});

/** Kicks on steps 0 and 4, and a snare on step 4. */
const kick0 = hitAt(0, KICK);
const kick4 = hitAt(4, KICK);
const snare4 = hitAt(4, SNARE);
const beat: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" })],
  notes: [...project.notes, kick0, kick4, snare4],
};

/** The app with `open`, showing its drum track. */
async function renderDrums(open: ProjectView = beat) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Drums" }));
  await act(async () => {});
  return { bridge, canvas, user };
}

const selected = () => screen.queryByText(/selected$/)?.textContent ?? null;

describe("what a drum track opens as", () => {
  it("is the step grid, and a synth track is the piano roll", async () => {
    const { canvas, user } = await renderDrums();

    expect(canvas.getAttribute("aria-label")).toBe("Step grid");

    await user.click(screen.getByRole("button", { name: "Synth" }));
    expect(canvas.getAttribute("aria-label")).toBe("Piano roll");
  });
});

describe("a click on the step grid", () => {
  it("puts a hit in an empty cell: on that pad, at that step, a step long, at the one velocity", async () => {
    const { bridge, canvas } = await renderDrums();

    await addNoteByHand(canvas, cell(2, SNARE));

    expect(bridge.commands).toEqual([addHit(2, SNARE)]);
  });

  it("leaves the hit it put down selected, as a note drawn on a synth track is", async () => {
    const { bridge, canvas } = await renderDrums();
    // As the core answers: with the project and the note the edit made.
    const made = hitAt(2, SNARE);
    bridge.respond = () => ({ project: { ...beat, notes: [...beat.notes, made] }, notes: [ref(made)] });

    await addNoteByHand(canvas, cell(2, SNARE));

    expect(selected()).toBe("1 note selected");
  });

  it("puts nothing down with a single click on an empty cell, and lets go of the selection", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(4, KICK));
    expect(selected()).toBe("1 note selected");

    await click(canvas, cell(2, SNARE), { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(selected()).toBeNull();
  });

  it("puts one hit in an empty cell double-clicked", async () => {
    const { bridge, canvas } = await renderDrums();

    await doubleClick(canvas, cell(6, KICK));

    expect(bridge.commands).toEqual([addHit(6, KICK)]);
  });

  it("leaves a proposal open when a single click lands on an empty cell", async () => {
    const onDrums = { ...openProposal, parts: [{ ...openProposal.parts[0], trackId: DRUMS }] };
    const bridge = createFakeBridge({ ...beat, proposal: onDrums });
    await act(async () => {
      render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    });
    const canvas = screen.getByLabelText("Step grid");

    await click(canvas, cell(2, SNARE), { detail: 1 });
    await pressKey("Enter");

    expect(bridge.commands).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(bridge.acceptCalls).toHaveLength(1);
  });

  it("selects the hit it lands on, as on a synth track, and changes nothing", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, cell(4, KICK));

    expect(selected()).toBe("1 note selected");
    expect(bridge.commands).toEqual([]);
  });

  it("adds to the selection with Shift, and lets go of a hit already in it", async () => {
    const { canvas } = await renderDrums();

    await click(canvas, cell(4, KICK));
    await click(canvas, cell(4, SNARE), { shiftKey: true });
    expect(selected()).toBe("2 notes selected");

    await click(canvas, cell(4, KICK), { shiftKey: true });
    expect(selected()).toBe("1 note selected");
  });
});

describe("a drag on the step grid", () => {
  it("moves the hit it begins on to another step and another pad, as a note is moved", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(4, KICK), cell(6, SNARE));

    expect(bridge.commands).toEqual([
      { type: "moveNotes", notes: [ref(kick4)], deltaTicks: 2 * GRID_STEP, deltaPitch: SNARE - KICK },
    ]);
  });

  it("does not take a hit off the pads, however far up it is dragged", async () => {
    const hat = hitAt(2, OPEN_HAT);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, hat] });

    // The open hat is the top row: there is no pad above it to go to.
    await drag(canvas, cell(2, OPEN_HAT), { ...cell(2, OPEN_HAT), clientY: -200 });

    expect(bridge.commands).toEqual([]);
  });

  it("on the end of a hit changes its length, as a note's is changed", async () => {
    const { bridge, canvas } = await renderDrums();

    // The last pixels of the kick on step 4, dragged a step to the right.
    const end = { ...cell(4, KICK), clientX: PAD_GUTTER + 5 * STEP_PX - 2 };
    await drag(canvas, end, { ...end, clientX: end.clientX + STEP_PX });

    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [ref(kick4)], deltaTicks: GRID_STEP }]);
  });

  it("over empty cells boxes the hits it crosses, and puts none down", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(3, SNARE), cell(5, KICK));

    expect(selected()).toBe("2 notes selected");
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});

describe("the pencil on the step grid", () => {
  it("puts one hit a step long in the empty cell clicked", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await click(canvas, cell(2, SNARE), { detail: 1 });

    expect(bridge.commands).toEqual([addHit(2, SNARE)]);
  });

  it("puts one hit three steps long on the pad pressed for a drag over three steps, and boxes none of the hits it crosses", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await drag(canvas, cell(2, SNARE), { ...cell(4, KICK), clientX: PAD_GUTTER + 4.8 * STEP_PX });

    expect(bridge.commands).toEqual([addHit(2, SNARE, 3 * GRID_STEP)]);
    expect(selected()).toBeNull();
  });

  it("still moves the hit a press begins on", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await drag(canvas, cell(4, KICK), cell(6, KICK));

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(kick4)], deltaTicks: 2 * GRID_STEP, deltaPitch: 0 }]);
  });
});

describe("the Grid setting", () => {
  const setGrid = (ticks: number) =>
    act(async () => {
      fireEvent.change(screen.getByLabelText("Grid"), { target: { value: String(ticks) } });
    });

  it("sets the columns: on 1/8 a click puts a hit an eighth long on an eighth", async () => {
    const { bridge, canvas } = await renderDrums();
    await setGrid(EIGHTH);

    // Step 3 of the sixteenths is in the second eighth.
    await addNoteByHand(canvas, cell(3, SNARE));

    expect(bridge.commands).toEqual([{ ...addHit(2, SNARE), durationTicks: EIGHTH }]);
  });

  it("leaves the hits there as they are: a sixteenth is still a sixteenth wide on a grid of eighths", async () => {
    const { bridge, canvas } = await renderDrums();
    await setGrid(EIGHTH);

    // The kick on step 4 still ends where step 5 begins, so a click there is on empty grid, not on
    // the kick. As on a synth track it adds at the start of the eighth it is in, which is where
    // the kick is: two hits on one moment. (Whether a drum track should refuse that is the user's to say.)
    await addNoteByHand(canvas, cell(5, KICK));

    expect(bridge.commands).toEqual([{ ...addHit(4, KICK), durationTicks: EIGHTH }]);
  });

  it("still shows a hit that falls between the new columns, where it can be selected", async () => {
    const between = hitAt(1, SNARE);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, between] });
    await setGrid(EIGHTH);

    await click(canvas, cell(1, SNARE));
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(between)] }]);
  });
});

describe("the selected hits", () => {
  it("are duplicated as notes are: a copy a step after", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(4, KICK));

    await pressKey("d", { metaKey: true });

    expect(bridge.batches).toEqual([[addHit(5, KICK)]]);
  });

  it("are copied and pasted at the playhead as notes are", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(4, SNARE));

    await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    // The playhead is at the start.
    expect(bridge.batches).toEqual([[addHit(0, SNARE)]]);
  });

  it("are all of them with Command-A, and Delete takes them away", async () => {
    const { bridge } = await renderDrums();

    await pressKey("a", { metaKey: true });
    expect(selected()).toBe("3 notes selected");
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(kick0), ref(kick4), ref(snare4)] }]);
  });

});

describe("a pad's name", () => {
  it("plays the pad when it is clicked, and changes nothing", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, padName(SNARE));
    await click(canvas, padName(OPEN_HAT));

    expect(bridge.auditions).toEqual([SNARE, OPEN_HAT]);
    expect(bridge.commands).toEqual([]);
    expect(selected()).toBeNull();
  });

  it("takes the keyboard from a text box, as a press on the grid does", async () => {
    const { canvas } = await renderDrums();
    const box = screen.getAllByRole("textbox")[0];
    box.focus();
    expect(document.activeElement).toBe(box);

    await click(canvas, padName(SNARE));

    expect(document.activeElement).not.toBe(box);
  });

  it("is not there on a synth track: a click beside the piano keys plays nothing", async () => {
    const { bridge, canvas, user } = await renderDrums();
    await user.click(screen.getByRole("button", { name: "Synth" }));

    await click(canvas, { clientX: 20, clientY: 100 });

    expect(bridge.auditions).toEqual([]);
  });
});

describe("the piano roll", () => {
  it("is as it was on a synth track: a drag over empty grid selects, and adds nothing", async () => {
    const { bridge, canvas, user } = await renderDrums();
    await user.click(screen.getByRole("button", { name: "Synth" }));

    await drag(canvas, { clientX: 300, clientY: 200 }, { clientX: 500, clientY: 260 });

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});

describe("what the step grid draws", () => {
  // A stand-in drawing context counts the rectangles filled since the roll was last wiped.
  let filled = 0;
  useCanvasStandIn((method) => {
    if (method === "fillRect") filled += 1;
    if (method === "clearRect") filled = 0;
  });

  it("is a cell for every step of every pad, whether or not it holds a hit", async () => {
    await renderDrums({ ...beat, notes: project.notes });

    // Two bars of sixteenths for eight pads.
    expect(filled).toBeGreaterThanOrEqual(8 * 32);
  });

  it("and no such cells on a piano roll", async () => {
    const { user } = await renderDrums({ ...beat, notes: project.notes });
    await user.click(screen.getByRole("button", { name: "Synth" }));
    await act(async () => {});

    expect(filled).toBeLessThan(8 * 32);
  });
});

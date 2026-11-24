// Seam: the step grid, through the UI: a drum track's pads against the
// Grid setting's steps, where a click puts a hit or takes one away.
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
import { click, drag, GRID_STEP, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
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
  render(<App bridge={bridge} createProvider={() => provider} />);
  const canvas = await screen.findByLabelText("Piano roll");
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

    await click(canvas, cell(2, SNARE));

    expect(bridge.commands).toEqual([addHit(2, SNARE)]);
    expect(bridge.batches).toEqual([]);
  });

  it("takes away the hit it lands on, and only that one", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, cell(4, KICK));

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(kick4)] }]);
    expect(selected()).toBeNull();
  });

  it("leaves the hit it put down unselected, though the core hands it back as the note it made", async () => {
    const { bridge, canvas } = await renderDrums();
    const made = hitAt(2, SNARE);
    bridge.respond = () => ({ project: { ...beat, notes: [...beat.notes, made] }, notes: [ref(made)] });

    await click(canvas, cell(2, SNARE));

    // Or the next Delete or arrow key would act on a hit that was only just put there.
    expect(selected()).toBeNull();
  });

  it("leaves what was selected before selected", async () => {
    const { bridge, canvas } = await renderDrums();
    const made = hitAt(2, SNARE);
    bridge.respond = () => ({ project: { ...beat, notes: [...beat.notes, made] }, notes: [ref(made)] });
    await click(canvas, cell(4, KICK), { shiftKey: true });

    await click(canvas, cell(2, SNARE));
    await pressKey("Delete");

    expect(bridge.commands.at(-1)).toEqual({ type: "deleteNotes", notes: [ref(kick4)] });
  });

  it("is undone by one Command-Z", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(2, SNARE));

    await pressKey("z", { metaKey: true });

    expect(bridge.undoCalls).toBe(1);
  });
});

describe("a drag across the step grid", () => {
  it("from an empty cell puts a hit in every empty step it passes over on that pad, as one edit", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(1, KICK), cell(5, KICK));

    // Step 4 has a kick already.
    expect(bridge.batches).toEqual([[addHit(1, KICK), addHit(2, KICK), addHit(3, KICK), addHit(5, KICK)]]);
    expect(bridge.commands).toEqual([]);
  });

  it("works from right to left too", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(3, SNARE), cell(1, SNARE));

    expect(bridge.batches).toEqual([[addHit(1, SNARE), addHit(2, SNARE), addHit(3, SNARE)]]);
  });

  it("keeps to the pad it began on, wherever the pointer wanders", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(1, SNARE), cell(2, OPEN_HAT));

    expect(bridge.batches).toEqual([[addHit(1, SNARE), addHit(2, SNARE)]]);
  });

  it("from a hit takes away every hit on that pad in the steps it passes over, as one edit", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(4, KICK), cell(0, KICK));

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(kick0), ref(kick4)] }]);
    expect(bridge.batches).toEqual([]);
  });

  it("leaves the hits it put down unselected, and is undone by one Command-Z", async () => {
    const { bridge, canvas } = await renderDrums();
    const made = [hitAt(1, SNARE), hitAt(2, SNARE)];
    bridge.respondBatch = () => ({ project: { ...beat, notes: [...beat.notes, ...made] }, notes: made.map(ref) });

    await drag(canvas, cell(1, SNARE), cell(2, SNARE));
    expect(selected()).toBeNull();
    await pressKey("z", { metaKey: true });

    expect(bridge.batches).toHaveLength(1);
    expect(bridge.undoCalls).toBe(1);
  });

  it("from the part of a hit that reaches past its own step takes that hit away too", async () => {
    // A hit a third of the way into step 1: it is drawn on into step 2.
    const late = hitAt(1, SNARE, GRID_STEP + 80);
    const further = hitAt(3, SNARE);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...project.notes, late, further] });

    await drag(canvas, { ...cell(2, SNARE), clientX: PAD_GUTTER + 2.1 * STEP_PX }, cell(3, SNARE));

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(late), ref(further)] }]);
  });

  it("asks for nothing when every step it passes over already has its hit", async () => {
    const full = { ...beat, notes: [...project.notes, hitAt(1, SNARE, GRID_STEP + 80), hitAt(2, SNARE)] };
    const { bridge, canvas } = await renderDrums(full);

    // From the empty start of step 1 (its hit is drawn from a third of the way in) over step 2.
    await drag(canvas, { ...cell(1, SNARE), clientX: PAD_GUTTER + 1.1 * STEP_PX }, cell(2, SNARE));

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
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
    await click(canvas, cell(3, SNARE));

    expect(bridge.commands).toEqual([{ ...addHit(2, SNARE), durationTicks: EIGHTH }]);
  });

  it("still shows a hit that falls between the new columns, and a click on it takes it away", async () => {
    const between = hitAt(1, SNARE);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, between] });
    await setGrid(EIGHTH);

    await click(canvas, cell(1, SNARE));

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(between)] }]);
  });

  it("takes away only the hit clicked where two share one of the wider steps", async () => {
    const first = hitAt(2, SNARE);
    const second = hitAt(3, SNARE);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, first, second] });
    await setGrid(EIGHTH);

    // Where only the first is drawn: it reaches from step 2 to step 4, the second from 3 to 5.
    await click(canvas, { ...cell(2, SNARE), clientX: PAD_GUTTER + 2.2 * STEP_PX });

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(first)] }]);
  });
});

describe("selecting hits", () => {
  it("is with Shift: a Shift-click selects a hit and leaves it there", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, cell(4, KICK), { shiftKey: true });

    expect(selected()).toBe("1 note selected");
    expect(bridge.commands).toEqual([]);
  });

  it("a Shift-drag boxes hits, across pads", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(3, SNARE), cell(5, KICK), { shiftKey: true });

    expect(selected()).toBe("2 notes selected");
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });

  it("a Shift-drag that begins on a hit boxes too, and takes nothing away", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, cell(4, KICK), cell(4, SNARE), { shiftKey: true });

    expect(selected()).toBe("2 notes selected");
    expect(bridge.commands).toEqual([]);
  });

  it("a second Shift-click on a selected hit lets it go", async () => {
    const { canvas } = await renderDrums();
    await click(canvas, cell(4, KICK), { shiftKey: true });
    await click(canvas, cell(4, SNARE), { shiftKey: true });

    await click(canvas, cell(4, KICK), { shiftKey: true });

    expect(selected()).toBe("1 note selected");
  });

  it("is said beside the grid, since a plain click does something else there", async () => {
    const { user } = await renderDrums();

    expect(screen.getByText(/Shift-click a hit to select it/)).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Synth" }));
    expect(screen.queryByText(/Shift-click a hit to select it/)).toBeNull();
  });

  it("a Shift-click on an empty cell puts no hit there", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, cell(2, SNARE), { shiftKey: true });

    expect(bridge.commands).toEqual([]);
  });

  it("lets a selected hit be duplicated, as a note is: a copy a step after it", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(4, KICK), { shiftKey: true });

    await pressKey("d", { metaKey: true });

    expect(bridge.batches).toEqual([[addHit(5, KICK)]]);
  });

  it("lets a selected hit be copied and pasted at the playhead, as a note is", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, cell(4, SNARE), { shiftKey: true });

    await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    // The playhead is at the start.
    expect(bridge.batches).toEqual([[addHit(0, SNARE)]]);
  });

  it("selects every hit with Command-A, and Delete takes them away", async () => {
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
  // The test setup gives canvases no drawing context. Here a stand-in counts the rectangles filled.
  let original: typeof HTMLCanvasElement.prototype.getContext;
  let filled = 0;
  beforeEach(() => {
    original = HTMLCanvasElement.prototype.getContext;
    const context = new Proxy(
      {},
      {
        get: (_target, name) => (name === "fillRect" ? () => (filled += 1) : name === "clearRect" ? () => (filled = 0) : () => {}),
        set: () => true,
      },
    );
    HTMLCanvasElement.prototype.getContext = (() => context) as unknown as typeof original;
  });
  afterEach(() => {
    HTMLCanvasElement.prototype.getContext = original;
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

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { PAD_GUTTER } from "./pianoRoll/PianoRoll";
import { createFakeBridge, PADS, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import {
  addNoteByHand,
  click,
  doubleClick,
  drag,
  FIXED_ROLL_HEIGHT,
  FIXED_ROLL_WIDTH,
  GRID_STEP,
  openProposal,
  pressKey,
  project,
  ref,
  useFixedRollSize,
} from "./testing/rollFixture";
import { useCanvasStandIn } from "./testing/canvasStandIn";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const DRUMS = 2;
const KICK = PADS[0].pitch;
const SNARE = PADS[1].pitch;
const OPEN_HAT = PADS[7].pitch;
const ONE_PAD_UP = 1;
const FIXED_GRID_WIDTH_FOR_TWO_BARS = FIXED_ROLL_WIDTH - PAD_GUTTER;
const SIXTEENTHS_IN_TWO_BARS = 32;
const STEP_PX = FIXED_GRID_WIDTH_FOR_TWO_BARS / SIXTEENTHS_IN_TWO_BARS;
const ROW_PX = FIXED_ROLL_HEIGHT / PADS.length;
const HIT_VELOCITY = 100;
const EIGHTH = 2 * GRID_STEP;

const rowsDownFromTheTop = (pitch: number) => PADS.length - 1 - PADS.findIndex((pad) => pad.pitch === pitch);
const middleOfCell = (sixteenthFrom0: number, pitch: number) => ({
  clientX: PAD_GUTTER + (sixteenthFrom0 + 0.5) * STEP_PX,
  clientY: (rowsDownFromTheTop(pitch) + 0.5) * ROW_PX,
});
const padNameInTheGutter = (pitch: number) => ({ clientX: 20, clientY: (rowsDownFromTheTop(pitch) + 0.5) * ROW_PX });

let nextId = 0;
const hitAt = (step: number, pitch: number, startTick = step * GRID_STEP): NoteView => ({
  clipId: 2,
  noteId: (nextId += 1),
  trackId: DRUMS,
  pitch,
  startTick,
  durationTicks: GRID_STEP,
  velocity: HIT_VELOCITY, lyric: "",
});
const addHit = (step: number, pitch: number, durationTicks = GRID_STEP) => ({
  type: "addNote",
  trackId: DRUMS,
  pitch,
  startTick: step * GRID_STEP,
  durationTicks,
  velocity: HIT_VELOCITY,
});

const kick0 = hitAt(0, KICK);
const kick4 = hitAt(4, KICK);
const snare4 = hitAt(4, SNARE);
const beat: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" })],
  notes: [...project.notes, kick0, kick4, snare4],
};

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

    await addNoteByHand(canvas, middleOfCell(2, SNARE));

    expect(bridge.commands).toEqual([addHit(2, SNARE)]);
  });

  it("leaves the hit it put down selected, as a note drawn on a synth track is", async () => {
    const { bridge, canvas } = await renderDrums();
    const made = hitAt(2, SNARE);
    const theCoreAnswersWithTheProjectAndTheHitMade = () => ({ project: { ...beat, notes: [...beat.notes, made] }, notes: [ref(made)] });
    bridge.respond = theCoreAnswersWithTheProjectAndTheHitMade;

    await addNoteByHand(canvas, middleOfCell(2, SNARE));

    expect(selected()).toBe("1 note selected");
  });

  it("puts nothing down with a single click on an empty cell, and lets go of the selection", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, middleOfCell(4, KICK));
    expect(selected()).toBe("1 note selected");

    await click(canvas, middleOfCell(2, SNARE), { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(selected()).toBeNull();
  });

  it("puts one hit in an empty cell double-clicked", async () => {
    const { bridge, canvas } = await renderDrums();

    await doubleClick(canvas, middleOfCell(6, KICK));

    expect(bridge.commands).toEqual([addHit(6, KICK)]);
  });

  it("leaves a proposal open when a single click lands on an empty cell", async () => {
    const onDrums = { ...openProposal, parts: [{ ...openProposal.parts[0], trackId: DRUMS }] };
    const bridge = createFakeBridge({ ...beat, proposal: onDrums });
    await act(async () => {
      render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    });
    const canvas = screen.getByLabelText("Step grid");

    await click(canvas, middleOfCell(2, SNARE), { detail: 1 });
    await pressKey("Enter");

    expect(bridge.commands).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(bridge.acceptCalls).toHaveLength(1);
  });

  it("selects the hit it lands on, as on a synth track, and changes nothing", async () => {
    const { bridge, canvas } = await renderDrums();

    await click(canvas, middleOfCell(4, KICK));

    expect(selected()).toBe("1 note selected");
    expect(bridge.commands).toEqual([]);
  });

  it("adds to the selection with Shift, and lets go of a hit already in it", async () => {
    const { canvas } = await renderDrums();

    await click(canvas, middleOfCell(4, KICK));
    await click(canvas, middleOfCell(4, SNARE), { shiftKey: true });
    expect(selected()).toBe("2 notes selected");

    await click(canvas, middleOfCell(4, KICK), { shiftKey: true });
    expect(selected()).toBe("1 note selected");
  });
});

describe("a drag on the step grid", () => {
  it("moves the hit it begins on to another step and another pad, as a note is moved", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, middleOfCell(4, KICK), middleOfCell(6, SNARE));

    expect(bridge.commands).toEqual([
      { type: "moveNotes", notes: [ref(kick4)], deltaTicks: 2 * GRID_STEP, deltaPitch: ONE_PAD_UP },
    ]);
  });

  it("does not take a hit off the pads, however far above the open hat's top row it is dragged", async () => {
    const hat = hitAt(2, OPEN_HAT);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, hat] });

    await drag(canvas, middleOfCell(2, OPEN_HAT), { ...middleOfCell(2, OPEN_HAT), clientY: -200 });

    expect(bridge.commands).toEqual([]);
  });

  it("on the end of a hit changes its length, as a note's is changed", async () => {
    const { bridge, canvas } = await renderDrums();

    const lastPixelsOfKick4 = { ...middleOfCell(4, KICK), clientX: PAD_GUTTER + 5 * STEP_PX - 2 };
    const aStepToTheRight = { ...lastPixelsOfKick4, clientX: lastPixelsOfKick4.clientX + STEP_PX };
    await drag(canvas, lastPixelsOfKick4, aStepToTheRight);

    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [ref(kick4)], deltaTicks: GRID_STEP }]);
  });

  it("over empty cells boxes the hits it crosses, and puts none down", async () => {
    const { bridge, canvas } = await renderDrums();

    await drag(canvas, middleOfCell(3, SNARE), middleOfCell(5, KICK));

    expect(selected()).toBe("2 notes selected");
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});

describe("the pencil on the step grid", () => {
  it("puts one hit a step long in the empty cell clicked", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await click(canvas, middleOfCell(2, SNARE), { detail: 1 });

    expect(bridge.commands).toEqual([addHit(2, SNARE)]);
  });

  it("puts one hit three steps long on the pad pressed for a drag over three steps, and boxes none of the hits it crosses", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await drag(canvas, middleOfCell(2, SNARE), { ...middleOfCell(4, KICK), clientX: PAD_GUTTER + 4.8 * STEP_PX });

    expect(bridge.commands).toEqual([addHit(2, SNARE, 3 * GRID_STEP)]);
    expect(selected()).toBeNull();
  });

  it("still moves the hit a press begins on", async () => {
    const { bridge, canvas } = await renderDrums();
    await pressKey("p");

    await drag(canvas, middleOfCell(4, KICK), middleOfCell(6, KICK));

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

    const sixteenth3InTheSecondEighth = middleOfCell(3, SNARE);
    await addNoteByHand(canvas, sixteenth3InTheSecondEighth);

    expect(bridge.commands).toEqual([addHit(2, SNARE, EIGHTH)]);
  });

  it("adds no second hit on a pad's moment: a sixteenth is still a sixteenth wide on a grid of eighths, and a double-click just past one, inside its eighth, sends nothing", async () => {
    const { bridge, canvas } = await renderDrums();
    await setGrid(EIGHTH);

    const emptyGridJustPastKick4 = middleOfCell(5, KICK);
    await addNoteByHand(canvas, emptyGridJustPastKick4);

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });

  it("draws no second hit on a pad's moment with the pencil: a press just past a hit, inside its eighth, sends nothing", async () => {
    const { bridge, canvas } = await renderDrums();
    await setGrid(EIGHTH);
    await pressKey("p");

    const emptyGridJustPastKick4 = middleOfCell(5, KICK);
    await click(canvas, emptyGridJustPastKick4, { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });

  it("still adds a hit there on a pad with no hit on that moment, though other pads have one", async () => {
    const { bridge, canvas } = await renderDrums();
    await setGrid(EIGHTH);

    const openHatBesideKick4AndSnare4 = middleOfCell(5, OPEN_HAT);
    await addNoteByHand(canvas, openHatBesideKick4AndSnare4);

    expect(bridge.commands).toEqual([addHit(4, OPEN_HAT, EIGHTH)]);
  });

  it("still shows a hit that falls between the new columns, where it can be selected", async () => {
    const between = hitAt(1, SNARE);
    const { bridge, canvas } = await renderDrums({ ...beat, notes: [...beat.notes, between] });
    await setGrid(EIGHTH);

    await click(canvas, middleOfCell(1, SNARE));
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(between)] }]);
  });
});

describe("the selected hits", () => {
  it("are duplicated as notes are: a copy a step after", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, middleOfCell(4, KICK));

    await pressKey("d", { metaKey: true });

    expect(bridge.batches).toEqual([[addHit(5, KICK)]]);
  });

  it("are copied and pasted at the playhead as notes are", async () => {
    const { bridge, canvas } = await renderDrums();
    await click(canvas, middleOfCell(4, SNARE));

    await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    const playheadAtTheStart = 0;
    expect(bridge.batches).toEqual([[addHit(playheadAtTheStart, SNARE)]]);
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

    await click(canvas, padNameInTheGutter(SNARE));
    await click(canvas, padNameInTheGutter(OPEN_HAT));

    expect(bridge.auditions).toEqual([SNARE, OPEN_HAT]);
    expect(bridge.commands).toEqual([]);
    expect(selected()).toBeNull();
  });

  it("takes the keyboard from a text box, as a press on the grid does", async () => {
    const { canvas } = await renderDrums();
    const box = screen.getAllByRole("textbox")[0];
    box.focus();
    expect(document.activeElement).toBe(box);

    await click(canvas, padNameInTheGutter(SNARE));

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
  let rectsFilledSinceTheRollWasWiped = 0;
  useCanvasStandIn((method) => {
    if (method === "fillRect") rectsFilledSinceTheRollWasWiped += 1;
    if (method === "clearRect") rectsFilledSinceTheRollWasWiped = 0;
  });

  it("is a cell for every step of every pad, whether or not it holds a hit", async () => {
    await renderDrums({ ...beat, notes: project.notes });

    expect(rectsFilledSinceTheRollWasWiped).toBeGreaterThanOrEqual(PADS.length * SIXTEENTHS_IN_TWO_BARS);
  });

  it("and no such cells on a piano roll", async () => {
    const { user } = await renderDrums({ ...beat, notes: project.notes });
    await user.click(screen.getByRole("button", { name: "Synth" }));
    await act(async () => {});

    expect(rectsFilledSinceTheRollWasWiped).toBeLessThan(PADS.length * SIXTEENTHS_IN_TWO_BARS);
  });
});

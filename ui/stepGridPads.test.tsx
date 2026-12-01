import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, PadView, ProjectView, ProposalView } from "./bridge";
import { PAD_GUTTER } from "./pianoRoll/PianoRoll";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { addNoteByHand, click, drag, GRID_STEP, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { useCanvasStandIn } from "./testing/canvasStandIn";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const GM_PADS: PadView[] = [
  { name: "kick", pitch: 36 },
  { name: "snare", pitch: 38 },
  { name: "clap", pitch: 39 },
  { name: "low tom", pitch: 45 },
  { name: "mid tom", pitch: 47 },
  { name: "high tom", pitch: 50 },
  { name: "closed hat", pitch: 42 },
  { name: "open hat", pitch: 46 },
];
const [KICK, SNARE, CLAP, , , HIGH_TOM, CLOSED_HAT, OPEN_HAT] = GM_PADS.map((_pad, place) => place);
const TOP_PLACE = GM_PADS.length - 1;

const SYNTH = 1;
const DRUMS = 2;
const DRUMS_2 = 3;
const STEP_PX = 23;
const ROW_PX = 60;
const FILL_INSET = { x: 0.5, y: 1 };
const OUTLINE_INSET = { x: 1, y: 1.5 };
const CELL_INSET_Y = 2;
const CELL_PX = ROW_PX - 5;

const rowTop = (place: number) => (TOP_PLACE - place) * ROW_PX;
const cell = (step: number, place: number) => ({
  clientX: PAD_GUTTER + (step + 0.5) * STEP_PX,
  clientY: rowTop(place) + ROW_PX / 2,
});
const padName = (place: number) => ({ clientX: 20, clientY: rowTop(place) + ROW_PX / 2 });

let nextId = 0;
const hitAt = (step: number, place: number, trackId = DRUMS): NoteView => ({
  clipId: trackId,
  noteId: (nextId += 1),
  trackId,
  pitch: GM_PADS[place].pitch,
  startTick: step * GRID_STEP,
  durationTicks: GRID_STEP,
  velocity: 100,
});

const kitWith = (hits: NoteView[], more: Partial<ProjectView> = {}): ProjectView => ({
  ...project,
  pads: GM_PADS,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" })],
  notes: [...project.notes, ...hits],
  ...more,
});

async function renderDrums(open: ProjectView) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  await act(async () => {
    render(<App bridge={bridge} createProvider={() => provider} />);
  });
  await userEvent.setup().click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Drums" }));
  await act(async () => {});
  return { bridge, canvas: screen.getByLabelText("Step grid") };
}

const selected = () => screen.queryByText(/selected$/)?.textContent ?? null;
const readout = () => screen.getByRole("status", { name: "Selected notes" }).textContent;

const holdAndMove = (canvas: HTMLElement, from: object, to: object) =>
  act(async () => {
    fireEvent.mouseDown(canvas, { button: 0, ...from });
    fireEvent.mouseMove(window, to);
  });
const letGo = (at: object) =>
  act(async () => {
    fireEvent.mouseUp(window, at);
  });

describe("what the step grid draws, by each pad's place in the kit's list", () => {
  let frame: { method: string; args: unknown[] }[] = [];
  useCanvasStandIn((method, args) => {
    if (method === "clearRect") frame = [];
    frame.push({ method, args });
  });
  const corners = (method: string, height: number) =>
    frame.filter((call) => call.method === method && call.args[3] === height).map((call) => call.args.slice(0, 2));

  it("is eight neighbouring rows in list order, kick at the foot and open hat at the top, each named", async () => {
    await renderDrums(kitWith([]));

    const names = frame.filter((call) => call.method === "fillText").map((call) => [call.args[0], call.args[2]]);
    expect(names).toEqual(GM_PADS.map((pad, place) => [pad.name, rowTop(place) + ROW_PX / 2]).reverse());
  });

  it("has a row of empty cells for each pad and nowhere else", async () => {
    await renderDrums(kitWith([]));

    const rows = new Set(corners("fillRect", CELL_PX).map(([, y]) => y));
    expect([...rows].sort((a, b) => Number(a) - Number(b))).toEqual(
      GM_PADS.map((_pad, place) => rowTop(place) + CELL_INSET_Y).reverse(),
    );
  });

  it("draws every hit on its pad's row", async () => {
    await renderDrums(kitWith(GM_PADS.map((_pad, place) => hitAt(place, place))));

    const fills = corners("fillRect", ROW_PX - 2);
    for (const place of GM_PADS.keys()) {
      expect(fills).toContainEqual([place * STEP_PX + FILL_INSET.x, rowTop(place) + FILL_INSET.y]);
    }
  });

  it("draws another kit's hits behind on their pads' rows, and a proposed hit on its pad's row", async () => {
    const proposal: ProposalView = {
      id: 1,
      variations: [{ label: "" }],
      pickedForAll: 0,
      tracks: [],
      parts: [{ trackId: DRUMS, range: { startTick: 0, endTick: 3_840 }, removed: [], added: [hitAt(12, HIGH_TOM)] }],
      hearing: "proposal",
      notApplied: null,
    };
    await renderDrums(
      kitWith([hitAt(10, CLOSED_HAT, DRUMS_2)], {
        tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" }), track(DRUMS_2, "Drums 2", { sound: "drums" })],
        proposal,
      }),
    );

    const outlines = corners("strokeRect", ROW_PX - 3);
    expect(outlines).toContainEqual([10 * STEP_PX + OUTLINE_INSET.x, rowTop(CLOSED_HAT) + OUTLINE_INSET.y]);
    expect(outlines).toContainEqual([12 * STEP_PX + OUTLINE_INSET.x, rowTop(HIGH_TOM) + OUTLINE_INSET.y]);
    expect(corners("fillRect", ROW_PX - 2)).toContainEqual([12 * STEP_PX + FILL_INSET.x, rowTop(HIGH_TOM) + FILL_INSET.y]);
  });

  it("shows a hit being dragged up one row on the next pad's row", async () => {
    const kick = hitAt(4, KICK);
    const { canvas } = await renderDrums(kitWith([kick]));

    await holdAndMove(canvas, cell(4, KICK), cell(4, SNARE));

    expect(corners("fillRect", ROW_PX - 2)).toContainEqual([4 * STEP_PX + FILL_INSET.x, rowTop(SNARE) + FILL_INSET.y]);
    await letGo(cell(4, SNARE));
  });
});

describe("a press on the step grid, by each pad's place in the kit's list", () => {
  it("on the clap's row adds a hit at the clap's pitch", async () => {
    const { bridge, canvas } = await renderDrums(kitWith([]));

    await addNoteByHand(canvas, cell(2, CLAP));

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote", trackId: DRUMS, pitch: GM_PADS[CLAP].pitch })]);
  });

  it("on a pad's name plays that pad's own pitch", async () => {
    const { bridge, canvas } = await renderDrums(kitWith([]));

    for (const place of GM_PADS.keys()) await click(canvas, padName(place));

    expect(bridge.auditions).toEqual(GM_PADS.map((pad) => pad.pitch));
  });

  it("boxing the high tom's and closed hat's rows selects only the hits on those two pads", async () => {
    const hits = GM_PADS.map((_pad, place) => hitAt(4, place));
    const { bridge, canvas } = await renderDrums(kitWith(hits));

    await drag(canvas, cell(3, HIGH_TOM), cell(5, CLOSED_HAT));
    expect(selected()).toBe("2 notes selected");
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(hits[HIGH_TOM]), ref(hits[CLOSED_HAT])] }]);
  });
});

describe("a drag up or down the step grid, by each pad's place in the kit's list", () => {
  it("up one row moves the hit by one, and the readout names the next pad while it is dragged", async () => {
    const kick = hitAt(4, KICK);
    const { bridge, canvas } = await renderDrums(kitWith([kick]));

    await holdAndMove(canvas, cell(4, KICK), cell(4, SNARE));
    expect(readout()).toBe("snare · 1.2.000 · 1/16");
    await letGo(cell(4, SNARE));

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(kick)], deltaTicks: 0, deltaPitch: 1 }]);
  });

  it("past the top row stops at the open hat", async () => {
    const closedHat = hitAt(6, CLOSED_HAT);
    const { bridge, canvas } = await renderDrums(kitWith([closedHat]));
    const farAbove = { ...cell(6, CLOSED_HAT), clientY: -200 };

    await holdAndMove(canvas, cell(6, CLOSED_HAT), farAbove);
    expect(readout()).toBe("open hat · 1.2.480 · 1/16");
    await letGo(farAbove);

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(closedHat)], deltaTicks: 0, deltaPitch: 1 }]);
  });

  it("from the open hat, up past the top, sends nothing", async () => {
    const openHat = hitAt(2, OPEN_HAT);
    const { bridge, canvas } = await renderDrums(kitWith([openHat]));

    await drag(canvas, cell(2, OPEN_HAT), { ...cell(2, OPEN_HAT), clientY: -200 });

    expect(bridge.commands).toEqual([]);
  });

  it("past the bottom row stops at the kick", async () => {
    const snare = hitAt(4, SNARE);
    const { bridge, canvas } = await renderDrums(kitWith([snare]));

    await drag(canvas, cell(4, SNARE), { ...cell(4, SNARE), clientY: 2_000 });

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(snare)], deltaTicks: 0, deltaPitch: -1 }]);
  });
});

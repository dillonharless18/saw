import { act, fireEvent, screen } from "@testing-library/react";

import type { EditCommand, NoteRef, NoteView, ProjectView, ProposalView } from "../bridge";
import { emptyProject, type createFakeBridge } from "./fakeBridge";

export const GUTTER = 44;
const GRID_WIDTH = 768;
const ROWS = 24;
const ROW_HEIGHT = 20;
const MIDDLE_OF_THE_GRID = 384;
const PINCH_IN = { deltaY: -200, ctrlKey: true, clientY: 200 };
export const FIXED_ROLL_WIDTH = GUTTER + GRID_WIDTH;
export const FIXED_ROLL_HEIGHT = ROWS * ROW_HEIGHT;
export const GRID_STEP = emptyProject.ticksPerBeat / 4;
export const low: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 50, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" };
export const high: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 69, startTick: 3_840, durationTicks: 480, velocity: 100, lyric: "" };
export const project: ProjectView = { ...emptyProject, notes: [low, high] };

export const onLow = { clientX: 90, clientY: 430 };
export const onHigh = { clientX: 450, clientY: 50 };
export const highEnd = { clientX: 474, clientY: 50 };

export const openProposal: ProposalView = {
  id: 1,
  variations: [{ label: "" }],
  pickedForAll: 0,
  tracks: [],
  parts: [{ trackId: 1, range: { startTick: 0, endTick: 3_840 }, removed: [], added: [], clips: [] }],
  hearing: "proposal",
  notApplied: null,
};

export const ref = (n: NoteView): NoteRef => ({ clipId: n.clipId, noteId: n.noteId });

const observerOfARoll = (height: number) =>
  class {
    constructor(private callback: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
    observe() {
      this.callback([{ contentRect: { width: FIXED_ROLL_WIDTH, height } }]);
    }
    disconnect() {}
  };

export function useRollOfHeight(height: number) {
  globalThis.ResizeObserver = observerOfARoll(height) as unknown as typeof ResizeObserver;
}

export function useFixedRollSize() {
  useRollOfHeight(FIXED_ROLL_HEIGHT);
}

export async function drag(canvas: HTMLElement, from: object, to: object, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(canvas, { button: 0, ...from, ...init });
    fireEvent.mouseMove(window, { ...to, ...init });
    fireEvent.mouseUp(window, { ...to, ...init });
  });
}

export const click = (canvas: HTMLElement, at: object, init: object = {}) => drag(canvas, at, at, init);

export async function doubleClick(canvas: HTMLElement, at: object, init: object = {}) {
  await click(canvas, at, { ...init, detail: 1 });
  await click(canvas, at, { ...init, detail: 2 });
}

export const addNoteByHand = doubleClick;

export async function pinchOver(canvas: HTMLElement): Promise<boolean> {
  let leftToThePage = true;
  await act(async () => {
    leftToThePage = fireEvent.wheel(canvas, { clientX: GUTTER + MIDDLE_OF_THE_GRID, ...PINCH_IN });
  });
  return leftToThePage;
}

export async function sentDuring(bridge: ReturnType<typeof createFakeBridge>, gesture: () => Promise<void>): Promise<EditCommand[]> {
  const [commandsBefore, batchesBefore] = [bridge.commands.length, bridge.batches.length];
  await gesture();
  return [...bridge.commands.slice(commandsBefore), ...bridge.batches.slice(batchesBefore).flat()];
}

export const sentOfType = (bridge: ReturnType<typeof createFakeBridge>, type: EditCommand["type"]): EditCommand[] =>
  bridge.commands.filter((command) => command.type === type);

export async function tickANoteIsAddedAt(bridge: ReturnType<typeof createFakeBridge>, canvas: HTMLElement, gridX: number) {
  const sent = await sentDuring(bridge, () => addNoteByHand(canvas, { clientX: GUTTER + gridX, clientY: 230 }));
  const added = sent.find((command) => command.type === "addNote");
  if (added?.type !== "addNote") throw new Error("the click did not add a note");
  return added.startTick;
}

export async function setTheGrid(ticks: number) {
  await act(async () => {
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: String(ticks) } });
  });
}

export async function pressKey(key: string, init: KeyboardEventInit = {}, target: Window | Element = window) {
  let event!: KeyboardEvent;
  await act(async () => {
    event = new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true, ...init });
    target.dispatchEvent(event);
  });
  return event;
}

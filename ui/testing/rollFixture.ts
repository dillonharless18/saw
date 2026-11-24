// A piano roll that UI tests can click: jsdom has no layout, so the canvas is
// given a fixed size and sits at the page origin, making clientX/clientY
// canvas pixels. The 44 px key gutter comes first, so grid x = clientX − 44.
//
// `project` fits the view to pitches 48–71 over 2 bars: 768 px wide
// (0.1 px per tick) and 24 rows of 20 px.

import { act, fireEvent } from "@testing-library/react";

import type { NoteRef, NoteView, ProjectView, ProposalView } from "../bridge";
import { emptyProject } from "./fakeBridge";

export const GUTTER = 44;
/** One step of the grid the app starts on (1/16), in ticks. */
export const GRID_STEP = 240;
export const low: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 50, startTick: 0, durationTicks: 960, velocity: 100 };
export const high: NoteView = { clipId: 1, noteId: 2, trackId: 1, pitch: 69, startTick: 3_840, durationTicks: 480, velocity: 100 };
export const project: ProjectView = { ...emptyProject, notes: [low, high] };

// Centres and right edges on screen: `low` spans x 44–140, y 420–440;
// `high` spans x 428–476, y 40–60.
export const onLow = { clientX: 90, clientY: 430 };
export const onHigh = { clientX: 450, clientY: 50 };
export const highEnd = { clientX: 474, clientY: 50 };

/** A proposal that is open over bar 1 and changes nothing: enough for the app to know one is open. */
export const openProposal: ProposalView = {
  id: 1,
  variations: [{ label: "", added: 0, removed: 0 }],
  selected: 0,
  parts: [{ trackId: 1, range: { startTick: 0, endTick: 3_840 }, removed: [], added: [] }],
  hearing: "proposal",
};

export const ref = (n: NoteView): NoteRef => ({ clipId: n.clipId, noteId: n.noteId });

/** jsdom has no ResizeObserver; report a fixed canvas size instead. */
class FixedSizeObserver {
  constructor(private callback: (entries: { contentRect: { width: number; height: number } }[]) => void) {}
  observe() {
    this.callback([{ contentRect: { width: GUTTER + 768, height: 480 } }]);
  }
  disconnect() {}
}

/** Call before rendering (in `beforeEach`) so the roll lays out at the fixed size. */
export function useFixedRollSize() {
  globalThis.ResizeObserver = FixedSizeObserver as unknown as typeof ResizeObserver;
}

/** Press at `from`, move to `to`, release there — all with the left button. */
export async function drag(canvas: HTMLElement, from: object, to: object, init: object = {}) {
  await act(async () => {
    fireEvent.mouseDown(canvas, { button: 0, ...from, ...init });
    fireEvent.mouseMove(window, { ...to, ...init });
    fireEvent.mouseUp(window, { ...to, ...init });
  });
}

export const click = (canvas: HTMLElement, at: object, init: object = {}) => drag(canvas, at, at, init);

/**
 * Press a key with focus on `target` (the window unless said otherwise) and
 * hand back the event, so a test can see whether the page was kept from
 * handling it too.
 */
export async function pressKey(key: string, init: KeyboardEventInit = {}, target: Window | Element = window) {
  let event!: KeyboardEvent;
  await act(async () => {
    event = new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true, ...init });
    target.dispatchEvent(event);
  });
  return event;
}

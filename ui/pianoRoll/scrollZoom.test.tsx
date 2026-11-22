// Seam: scrolling and zooming the piano roll, through the UI.
//
// rollFixture lays out a 2-bar project (7_680 ticks) across 768 px after a
// 44 px gutter: 0.1 px per tick when fitted. Where a click lands tells us
// what the roll is showing, so the view is checked through the notes added.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, drag, GUTTER, onHigh, project, ref, high, useFixedRollSize } from "../testing/rollFixture";
import { WHEEL_ZOOM_RATE } from "./PianoRoll";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp() {
  const bridge = createFakeBridge(project);
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, canvas, ruler: screen.getByLabelText("Ruler") };
}

/** The wheel movement that scales the view's span by `factor`. */
const zoomWheel = (factor: number) => Math.log(factor) / WHEEL_ZOOM_RATE;

/**
 * Pinch (Ctrl+wheel) with the pointer `gridX` px into the grid, as a run of
 * small wheel events the way a trackpad sends them (one event may only zoom
 * so far). Returns whether the page was left alone.
 */
async function zoom(canvas: HTMLElement, factor: number, gridX: number, init: object = { ctrlKey: true }) {
  const steps = Math.ceil(Math.abs(zoomWheel(factor)) / 50);
  let handled = true;
  await act(async () => {
    for (let i = 0; i < steps; i++) {
      const left = fireEvent.wheel(canvas, {
        deltaY: zoomWheel(factor) / steps,
        clientX: GUTTER + gridX,
        clientY: 200,
        ...init,
      });
      handled = handled && !left;
    }
  });
  return handled;
}

async function wheel(canvas: HTMLElement, init: object) {
  await act(async () => {
    fireEvent.wheel(canvas, { clientX: GUTTER + 100, clientY: 200, ...init });
  });
}

/** Click empty grid at `gridX` and report the tick the new note was added at. */
async function tickAt(bridge: ReturnType<typeof createFakeBridge>, canvas: HTMLElement, gridX: number) {
  await click(canvas, { clientX: GUTTER + gridX, clientY: 230 });
  const added = bridge.commands.at(-1);
  if (added?.type !== "addNote") throw new Error("the click did not add a note");
  return added.startTick;
}

describe("zooming", () => {
  it("zooms in around the pointer on a pinch, so clicks land on the right ticks", async () => {
    const { bridge, canvas } = await renderApp();

    // Halve the span with the pointer mid-way (tick 3_840): ticks 1_920 to 5_760 remain, 0.2 px per tick.
    const handled = await zoom(canvas, 0.5, 384);

    expect(handled).toBe(true); // the page itself must not zoom
    expect(await tickAt(bridge, canvas, 0)).toBe(1_920);
    expect(await tickAt(bridge, canvas, 384)).toBe(3_840);
    expect(await tickAt(bridge, canvas, 767)).toBe(5_520); // tick 5_755, on a 1/16 grid
  });

  it("zooms on ⌘-scroll too", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 0, { metaKey: true });
    // Anchored at the left edge: ticks 0 to 3_840.
    expect(await tickAt(bridge, canvas, 767)).toBe(3_600);
  });

  it("does not zoom out past the whole project", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384);
    await zoom(canvas, 2, 384);
    await zoom(canvas, 2, 384);
    await zoom(canvas, 2, 384);
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
    expect(await tickAt(bridge, canvas, 767)).toBe(7_440);
  });

  it("moves the playhead to the right tick when the ruler is clicked while zoomed", async () => {
    const { bridge, canvas, ruler } = await renderApp();
    await zoom(canvas, 0.5, 384);

    fireEvent.click(ruler, { clientX: GUTTER + 100 }); // tick 1_920 + 500

    expect(bridge.seekCalls).toEqual([2_400]);
  });
});

describe("scrolling", () => {
  it("slides along the timeline on a sideways swipe", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384); // ticks 1_920 to 5_760, 0.2 px per tick

    await wheel(canvas, { deltaX: 192 }); // 960 ticks to the right

    expect(await tickAt(bridge, canvas, 0)).toBe(2_880);
  });

  it("slides on the scroll wheel as well, and stops at the project's ends", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384);

    await wheel(canvas, { deltaY: -96 }); // 480 ticks to the left
    expect(await tickAt(bridge, canvas, 0)).toBe(1_440);

    await wheel(canvas, { deltaY: -100_000 });
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
    await wheel(canvas, { deltaX: 100_000 });
    expect(await tickAt(bridge, canvas, 0)).toBe(3_840);
  });

  it("has nowhere to go when the whole project is showing", async () => {
    const { bridge, canvas } = await renderApp();
    await wheel(canvas, { deltaX: 500 });
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
  });
});

describe("fitting", () => {
  it("shows the whole project again from the Fit button and the F key", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384);

    fireEvent.click(screen.getByRole("button", { name: "Fit" }));
    await act(async () => {});
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
    expect(await tickAt(bridge, canvas, 767)).toBe(7_440);

    await zoom(canvas, 0.5, 384);
    fireEvent.keyDown(window, { key: "f" });
    await act(async () => {});
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
    expect(await tickAt(bridge, canvas, 767)).toBe(7_440);
  });
});

describe("following playback", () => {
  async function play() {
    await act(async () => {
      fireEvent.keyDown(window, { code: "Space", key: " " });
    });
  }

  it("pages to the playhead when it runs off the view while playing", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.25, 0); // ticks 0 to 1_920
    await play();
    await act(async () => bridge.emitPlayhead(1_000));
    expect(await tickAt(bridge, canvas, 0)).toBe(0);

    await act(async () => bridge.emitPlayhead(2_000));

    // The playhead is at the left edge now: the view is ticks 2_000 to 3_920, 2.5 ticks a px.
    expect(await tickAt(bridge, canvas, 0)).toBe(1_920); // tick 2_000 on a 1/16 grid
    expect(await tickAt(bridge, canvas, 100)).toBe(2_160); // tick 2_250, snapped down
  });

  it("pages back when the loop wraps round", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.25, 767); // ticks 5_760 to 7_680
    await act(async () => bridge.emitPlayhead(7_000));
    await play();
    await act(async () => bridge.emitPlayhead(7_600));

    await act(async () => bridge.emitPlayhead(10));

    expect(await tickAt(bridge, canvas, 100)).toBe(240); // view starts at tick 10
  });

  it("leaves the view alone if you have scrolled away from the playhead", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.25, 0); // ticks 0 to 1_920
    await play();
    await act(async () => bridge.emitPlayhead(500));

    await wheel(canvas, { deltaX: 100_000 }); // off to the end: ticks 5_760 to 7_680
    await act(async () => bridge.emitPlayhead(600));
    await act(async () => bridge.emitPlayhead(700));

    expect(await tickAt(bridge, canvas, 0)).toBe(5_760);
  });

  it("does not move the view when stopped", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.25, 0);
    await act(async () => bridge.emitPlayhead(1_000));
    await act(async () => bridge.emitPlayhead(5_000));
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
  });

  it("brings the playhead into view when playback starts", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.25, 767); // ticks 5_760 to 7_680; the playhead is at 0
    await play();
    expect(await tickAt(bridge, canvas, 0)).toBe(0);
  });
});

describe("drawing", () => {
  // The test setup gives canvases no drawing context, so nothing is drawn in
  // other tests. Here a stand-in context counts how often the roll repaints.
  let original: typeof HTMLCanvasElement.prototype.getContext;
  let repaints = 0;
  beforeEach(() => {
    original = HTMLCanvasElement.prototype.getContext;
    repaints = 0;
    const context = new Proxy(
      {},
      {
        get: (_target, name) => (name === "clearRect" ? () => (repaints += 1) : () => {}),
        set: () => true,
      },
    );
    HTMLCanvasElement.prototype.getContext = (() => context) as unknown as typeof original;
  });
  afterEach(() => {
    HTMLCanvasElement.prototype.getContext = original;
  });

  it("repaints the roll when the view changes, without waiting for anything else to", async () => {
    const { canvas } = await renderApp();

    const beforeZoom = repaints;
    await zoom(canvas, 0.5, 384);
    expect(repaints).toBeGreaterThan(beforeZoom);

    const beforeScroll = repaints;
    await wheel(canvas, { deltaX: 192 });
    expect(repaints).toBeGreaterThan(beforeScroll);

    const beforeFit = repaints;
    fireEvent.click(screen.getByRole("button", { name: "Fit" }));
    await act(async () => {});
    expect(repaints).toBeGreaterThan(beforeFit);
  });
});

describe("zooming a mouse wheel", () => {
  it("limits how far one notch can zoom", async () => {
    const { bridge, canvas } = await renderApp();
    // A notch of 1_000 would otherwise take the view straight to one beat.
    await act(async () => {
      fireEvent.wheel(canvas, { deltaY: -1_000, ctrlKey: true, clientX: GUTTER, clientY: 200 });
    });
    // Span 7_680 × e^-0.7 ≈ 3_814 ticks: a click at the far right is still past bar 1's third beat.
    expect(await tickAt(bridge, canvas, 767)).toBeGreaterThan(2_880);
  });
});

describe("editing while zoomed", () => {
  it("ignores the wheel while a note is being dragged, so the note stays under the pointer", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384); // ticks 1_920 to 5_760
    const onHighZoomed = { clientX: GUTTER + 420, clientY: onHigh.clientY };

    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onHighZoomed });
      fireEvent.wheel(canvas, { deltaX: 192, clientX: onHighZoomed.clientX, clientY: 200 });
      fireEvent.mouseMove(window, { clientX: onHighZoomed.clientX + 48, clientY: onHigh.clientY });
      fireEvent.mouseUp(window, { clientX: onHighZoomed.clientX + 48, clientY: onHigh.clientY });
    });

    // 48 px at 0.2 px per tick is 240 ticks; the scroll in the middle changed nothing.
    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: 240, deltaPitch: 0 }]);
    expect(await tickAt(bridge, canvas, 0)).toBe(1_920);
  });

  it("lets a note be dragged to beyond what is showing, as far as the project goes", async () => {
    const { bridge, canvas } = await renderApp();
    await zoom(canvas, 0.5, 384); // ticks 1_920 to 5_760; `high` (at 3_840) now sits at grid x 384–480

    // Drag it 400 px (2_000 ticks) to the right: past the right edge of the view (5_760), inside the project.
    const onHighZoomed = { clientX: GUTTER + 420, clientY: onHigh.clientY };
    await drag(canvas, onHighZoomed, { clientX: onHighZoomed.clientX + 400, clientY: onHigh.clientY });

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: 1_920, deltaPitch: 0 }]);
  });
});

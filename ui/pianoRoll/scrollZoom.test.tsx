import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, drag, GUTTER, onHigh, project, ref, high, tickANoteIsAddedAt, useFixedRollSize } from "../testing/rollFixture";
import { WHEEL_ZOOM_RATE } from "./PianoRoll";
import { useCanvasStandIn } from "../testing/canvasStandIn";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const LEFT_EDGE = 0;
const MIDDLE = 384;
const RIGHT_EDGE = 767;
const MOST_WHEEL_IN_ONE_TRACKPAD_EVENT = 50;
const PINCH = { ctrlKey: true };

async function renderApp() {
  const bridge = createFakeBridge(project);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, ruler: screen.getByLabelText("Ruler") };
}

const wheelScalingTheSpanBy = (factor: number) => Math.log(factor) / WHEEL_ZOOM_RATE;

async function zoomLikeATrackpad(canvas: HTMLElement, factor: number, gridX: number, init: object = PINCH) {
  const events = Math.ceil(Math.abs(wheelScalingTheSpanBy(factor)) / MOST_WHEEL_IN_ONE_TRACKPAD_EVENT);
  let pageLeftAlone = true;
  await act(async () => {
    for (let i = 0; i < events; i++) {
      const left = fireEvent.wheel(canvas, {
        deltaY: wheelScalingTheSpanBy(factor) / events,
        clientX: GUTTER + gridX,
        clientY: 200,
        ...init,
      });
      pageLeftAlone = pageLeftAlone && !left;
    }
  });
  return pageLeftAlone;
}

const showTicks1920To5760 = (canvas: HTMLElement) => zoomLikeATrackpad(canvas, 0.5, MIDDLE);
const showTicks0To1920 = (canvas: HTMLElement) => zoomLikeATrackpad(canvas, 0.25, LEFT_EDGE);
const showTicks5760To7680 = (canvas: HTMLElement) => zoomLikeATrackpad(canvas, 0.25, RIGHT_EDGE);

async function wheel(canvas: HTMLElement, init: object) {
  await act(async () => {
    fireEvent.wheel(canvas, { clientX: GUTTER + 100, clientY: 200, ...init });
  });
}

describe("zooming", () => {
  it("zooms in around the pointer on a pinch, so clicks land on the right ticks", async () => {
    const { bridge, canvas } = await renderApp();

    const pageLeftAlone = await zoomLikeATrackpad(canvas, 0.5, MIDDLE);

    expect(pageLeftAlone).toBe(true);
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(1_920);
    expect(await tickANoteIsAddedAt(bridge, canvas, MIDDLE)).toBe(3_840);
    const theRightEdgesTick5755SnappedDownToItsSixteenth = 5_520;
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBe(theRightEdgesTick5755SnappedDownToItsSixteenth);
  });

  it("zooms on ⌘-scroll too, here around the left edge to ticks 0 to 3_840", async () => {
    const { bridge, canvas } = await renderApp();
    await zoomLikeATrackpad(canvas, 0.5, LEFT_EDGE, { metaKey: true });
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBe(3_600);
  });

  it("does not zoom out past the whole project", async () => {
    const { bridge, canvas } = await renderApp();
    await zoomLikeATrackpad(canvas, 0.5, MIDDLE);
    await zoomLikeATrackpad(canvas, 2, MIDDLE);
    await zoomLikeATrackpad(canvas, 2, MIDDLE);
    await zoomLikeATrackpad(canvas, 2, MIDDLE);
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBe(7_440);
  });

  it("moves the playhead to the right tick when the ruler is clicked while zoomed", async () => {
    const { bridge, canvas, ruler } = await renderApp();
    await showTicks1920To5760(canvas);

    const fiveHundredTicksIntoTheView = { clientX: GUTTER + 100 };
    await click(ruler, fiveHundredTicksIntoTheView);

    expect(bridge.seekCalls).toEqual([2_400]);
  });
});

describe("scrolling", () => {
  it("slides along the timeline on a sideways swipe", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks1920To5760(canvas);

    const nineHundredSixtyTicksRight = { deltaX: 192 };
    await wheel(canvas, nineHundredSixtyTicksRight);

    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(1_920 + 960);
  });

  it("slides on the scroll wheel as well, and stops at the project's ends", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks1920To5760(canvas);

    const fourHundredEightyTicksLeft = { deltaY: -96 };
    await wheel(canvas, fourHundredEightyTicksLeft);
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(1_920 - 480);

    await wheel(canvas, { deltaY: -100_000 });
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
    await wheel(canvas, { deltaX: 100_000 });
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(3_840);
  });

  it("has nowhere to go when the whole project is showing", async () => {
    const { bridge, canvas } = await renderApp();
    await wheel(canvas, { deltaX: 500 });
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
  });
});

describe("fitting", () => {
  it("shows the whole project again from the Fit button and the F key", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks1920To5760(canvas);

    fireEvent.click(screen.getByRole("button", { name: "Fit" }));
    await act(async () => {});
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBe(7_440);

    await showTicks1920To5760(canvas);
    fireEvent.keyDown(window, { key: "f" });
    await act(async () => {});
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBe(7_440);
  });
});

async function play() {
  await act(async () => {
    fireEvent.keyDown(window, { code: "Space", key: " " });
  });
}

describe("following playback", () => {
  it("pages to the playhead when it runs off the view while playing", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks0To1920(canvas);
    await play();
    await act(async () => bridge.emitPlayhead(1_000));
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);

    const pastTheView = 2_000;
    await act(async () => bridge.emitPlayhead(pastTheView));

    const pastTheViewSnappedDownToItsSixteenth = 1_920;
    const tick2250SnappedDownToItsSixteenth = 2_160;
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(pastTheViewSnappedDownToItsSixteenth);
    expect(await tickANoteIsAddedAt(bridge, canvas, 100)).toBe(tick2250SnappedDownToItsSixteenth);
  });

  it("pages back when the cycle wraps round", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks5760To7680(canvas);
    await act(async () => bridge.emitPlayhead(7_000));
    await play();
    await act(async () => bridge.emitPlayhead(7_600));

    const wrappedTo = 10;
    await act(async () => bridge.emitPlayhead(wrappedTo));

    const tick260SnappedDownToItsSixteenth = 240;
    expect(await tickANoteIsAddedAt(bridge, canvas, 100)).toBe(tick260SnappedDownToItsSixteenth);
  });

  it("leaves the view alone if you have scrolled away from the playhead", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks0To1920(canvas);
    await play();
    await act(async () => bridge.emitPlayhead(500));

    const offToTheEnd = { deltaX: 100_000 };
    await wheel(canvas, offToTheEnd);
    await act(async () => bridge.emitPlayhead(600));
    await act(async () => bridge.emitPlayhead(700));

    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(5_760);
  });

  it("does not move the view when stopped", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks0To1920(canvas);
    await act(async () => bridge.emitPlayhead(1_000));
    await act(async () => bridge.emitPlayhead(5_000));
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
  });

  it("brings the playhead, still at the start, into view when playback starts", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks5760To7680(canvas);
    await play();
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
  });
});

describe("Enter going back to the start", () => {
  async function pressEnter(init: Partial<KeyboardEventInit> = {}) {
    await act(async () => {
      fireEvent.keyDown(window, { code: "Enter", key: "Enter", ...init });
    });
  }
  const transport = () => screen.getByRole("button", { name: /^(Play|Stop)$/ }).textContent;

  it("puts the playhead at bar 1 when stopped, and the roll shows it there", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks5760To7680(canvas);
    await act(async () => bridge.emitPlayhead(6_000));

    await pressEnter();

    expect(bridge.seekCalls).toEqual([0]);
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
    expect(transport()).toBe("Play");
    expect(bridge.toggleCalls).toBe(0);
  });

  it("carries on playing from bar 1 when playing, and the roll follows it there", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks5760To7680(canvas);
    await act(async () => bridge.emitPlayhead(6_000));
    await play();
    await act(async () => bridge.emitPlayhead(6_500));

    await pressEnter();

    expect(bridge.seekCalls).toEqual([0]);
    expect(bridge.toggleCalls).toBe(1);
    expect(transport()).toBe("Stop");
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(0);
  });

  it("goes back once for a held Enter", async () => {
    const { bridge } = await renderApp();
    await pressEnter();
    await pressEnter({ repeat: true });
    expect(bridge.seekCalls).toEqual([0]);
  });
});

describe("drawing", () => {
  let repaints = 0;
  beforeEach(() => {
    repaints = 0;
  });
  useCanvasStandIn(function countEachRepaintByItsClear(method) {
    if (method === "clearRect") repaints += 1;
  });

  it("repaints the roll when the view changes, without waiting for anything else to", async () => {
    const { canvas } = await renderApp();

    const beforeZoom = repaints;
    await zoomLikeATrackpad(canvas, 0.5, MIDDLE);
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
  it("limits how far one notch can zoom, so a notch deep enough to reach one beat leaves bar 1's third beat in view", async () => {
    const { bridge, canvas } = await renderApp();
    const notchDeepEnoughToReachOneBeat = -1_000;
    await act(async () => {
      fireEvent.wheel(canvas, { deltaY: notchDeepEnoughToReachOneBeat, ctrlKey: true, clientX: GUTTER, clientY: 200 });
    });
    const barOnesThirdBeat = 2_880;
    expect(await tickANoteIsAddedAt(bridge, canvas, RIGHT_EDGE)).toBeGreaterThan(barOnesThirdBeat);
  });
});

describe("editing while zoomed", () => {
  it("ignores the wheel while a note is being dragged, so the note stays under the pointer", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks1920To5760(canvas);
    const onHighZoomed = { clientX: GUTTER + 420, clientY: onHigh.clientY };
    const twoHundredFortyTicks = 48;

    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onHighZoomed });
      fireEvent.wheel(canvas, { deltaX: 192, clientX: onHighZoomed.clientX, clientY: 200 });
      fireEvent.mouseMove(window, { clientX: onHighZoomed.clientX + twoHundredFortyTicks, clientY: onHigh.clientY });
      fireEvent.mouseUp(window, { clientX: onHighZoomed.clientX + twoHundredFortyTicks, clientY: onHigh.clientY });
    });

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: 240, deltaPitch: 0 }]);
    expect(await tickANoteIsAddedAt(bridge, canvas, LEFT_EDGE)).toBe(1_920);
  });

  it("lets a note be dragged to beyond what is showing, as far as the project goes", async () => {
    const { bridge, canvas } = await renderApp();
    await showTicks1920To5760(canvas);

    const onHighAtGridX384To480 = { clientX: GUTTER + 420, clientY: onHigh.clientY };
    const twoThousandTicksRightPastTheView = { clientX: onHighAtGridX384To480.clientX + 400, clientY: onHigh.clientY };
    await drag(canvas, onHighAtGridX384To480, twoThousandTicksRightPastTheView);

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(high)], deltaTicks: 1_920, deltaPitch: 0 }]);
  });
});

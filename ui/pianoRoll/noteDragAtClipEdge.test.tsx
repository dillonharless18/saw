import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { useCanvasStandIn } from "../testing/canvasStandIn";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { FIXED_ROLL_HEIGHT, FIXED_ROLL_WIDTH, GRID_STEP, GUTTER, high, low, onLow, ref, useFixedRollSize } from "../testing/rollFixture";
import { nameTokensOnRoot, takeStyleOffRoot } from "../testing/rootStyle";

const EDGE_TOKEN = "--clip-edge-held";

beforeEach(() => {
  useFixedRollSize();
  nameTokensOnRoot([EDGE_TOKEN]);
});
afterEach(() => {
  cleanup();
  takeStyleOffRoot();
});

const BAR = emptyProject.ticksPerBar;
const BARS = 4;
const TICKS_PER_PX = (BARS * BAR) / (FIXED_ROLL_WIDTH - GUTTER);
const VERSE = clipOverBars(1, "Verse", 1, 2, BAR);
const CHORUS = clipOverBars(2, "Chorus", 3, 2, BAR);
const BETWEEN_THEM_X = 2 * BAR / TICKS_PER_PX;
const ROW_Y = onLow.clientY;

const inTheVerse: NoteView = { ...low, clipId: VERSE.id, noteId: 1, startTick: BAR, durationTicks: GRID_STEP };
const inTheChorus: NoteView = { ...low, clipId: CHORUS.id, noteId: 2, startTick: 2 * BAR + GRID_STEP, durationTicks: GRID_STEP };

const verseThenChorus: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: [VERSE, CHORUS] })],
  notes: [inTheVerse, inTheChorus, high],
};

const atTick = (tick: number) => ({ clientX: GUTTER + tick / TICKS_PER_PX + 1, clientY: ROW_Y });
const VERSE_HOLDS = "Notes stay in the clip “Verse”, which ends at bar 2. Resize the clip to move them further.";
const CHORUS_HOLDS = "Notes stay in the clip “Chorus”, which starts at bar 3. Resize the clip to move them further.";

let frame: string[] = [];
const onRoll = (canvas: HTMLCanvasElement) => canvas.getAttribute("aria-label") === "Piano roll";
// oxlint-disable-next-line react-hooks/rules-of-hooks -- a test setup helper named like a hook, not a React hook
useCanvasStandIn(
  (method, args, canvas) => {
    if (!onRoll(canvas)) return;
    if (method === "setTransform") frame = [];
    frame.push(`${method}(${args.join(", ")})`);
  },
  (property, value, canvas) => {
    if (onRoll(canvas)) frame.push(`${property} = ${String(value)}`);
  },
);

const EDGE_MARK = "fillStyle = clip-edge-held";
const edgeMarkedAt = (x: number) => {
  const at = frame.indexOf(EDGE_MARK);
  return at >= 0 && frame[at + 1] === `fillRect(${Math.round(x) - 1}, 0, 2, ${FIXED_ROLL_HEIGHT})`;
};

async function renderApp() {
  const bridge = createFakeBridge(verseThenChorus);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

async function press(canvas: HTMLElement, at: object) {
  await act(async () => void fireEvent.mouseDown(canvas, { button: 0, ...at }));
}

async function moveTo(at: object) {
  await act(async () => void fireEvent.mouseMove(window, at));
}

async function letGo(at: object) {
  await act(async () => void fireEvent.mouseUp(window, at));
}

const notice = () => screen.queryByRole("alert")?.textContent ?? null;

describe("a note drag held at its clip's edge", () => {
  it("marks the clip's end and says the notes stay in the clip, naming it and its last bar", async () => {
    const { canvas } = await renderApp();
    await press(canvas, atTick(inTheVerse.startTick));

    await moveTo(atTick(3 * BAR));

    expect(notice()).toBe(VERSE_HOLDS);
    expect(edgeMarkedAt(BETWEEN_THEM_X)).toBe(true);
  });

  it("marks the clip's start and names the bar it starts at, for a drag earlier than it", async () => {
    const { canvas } = await renderApp();
    await press(canvas, atTick(inTheChorus.startTick));

    await moveTo(atTick(BAR));

    expect(notice()).toBe(CHORUS_HOLDS);
    expect(edgeMarkedAt(BETWEEN_THEM_X)).toBe(true);
  });

  it("clears the notice and the mark when the drag comes back inside the clip", async () => {
    const { canvas } = await renderApp();
    await press(canvas, atTick(inTheVerse.startTick));
    await moveTo(atTick(3 * BAR));

    await moveTo(atTick(BAR + 4 * GRID_STEP));

    expect(notice()).toBeNull();
    expect(frame).not.toContain(EDGE_MARK);
  });

  it("clears the notice when the drag ends, and lands the notes on the clip's last step as before", async () => {
    const { bridge, canvas } = await renderApp();
    await press(canvas, atTick(inTheVerse.startTick));
    await moveTo(atTick(3 * BAR));

    await letGo(atTick(3 * BAR));

    expect(notice()).toBeNull();
    expect(frame).not.toContain(EDGE_MARK);
    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(inTheVerse)], deltaTicks: BAR - GRID_STEP, deltaPitch: 0 }]);
  });

  it("shows no notice and no mark for a drag that never reaches an edge", async () => {
    const { canvas } = await renderApp();
    await press(canvas, atTick(inTheVerse.startTick));

    await moveTo(atTick(BAR + 8 * GRID_STEP));

    expect(notice()).toBeNull();
    expect(frame).not.toContain(EDGE_MARK);
    await letGo(atTick(BAR + 8 * GRID_STEP));
    expect(notice()).toBeNull();
  });
});

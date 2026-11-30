import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipView, ProjectView } from "../bridge";
import { createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { addNoteByHand, GUTTER, useFixedRollSize } from "../testing/rollFixture";
import { renderLoaded } from "../testing/renderLoaded";
import { PAD_GUTTER, WHEEL_ZOOM_RATE } from "./PianoRoll";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 4;
const PX_PER_BAR = 192;

const clip = (id: number, name: string, firstBar: number, bars: number): ClipView => ({
  id,
  name,
  startTick: (firstBar - 1) * BAR,
  lengthTicks: bars * BAR,
  endTick: (firstBar - 1 + bars) * BAR,
  kind: "midi",
});

const twoClipsAndAGap: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [
    track(1, "Synth", { clips: [clip(11, "Intro", 1, 1), clip(12, "Verse", 3, 2)] }),
    track(2, "Bass", { sound: "bass", clips: [clip(21, "Bass", 1, BARS)] }),
    track(3, "Drums", { sound: "drums", clips: [clip(31, "Drums", 2, 1)] }),
  ],
};

async function renderApp() {
  const bridge = createFakeBridge(twoClipsAndAGap);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, strip: screen.getByRole("list", { name: "Clips" }) };
}

const blocks = (strip: HTMLElement) =>
  within(strip)
    .queryAllByRole("listitem")
    .map((block) => ({ name: block.getAttribute("aria-label"), left: block.style.left, width: block.style.width }));

async function pinch(on: HTMLElement, factor: number, gridX: number) {
  await act(async () => {
    fireEvent.wheel(on, { deltaY: Math.log(factor) / WHEEL_ZOOM_RATE, ctrlKey: true, clientX: GUTTER + gridX, clientY: 10 });
  });
}

async function swipe(on: HTMLElement, deltaX: number) {
  await act(async () => {
    fireEvent.wheel(on, { deltaX, clientX: GUTTER + 100, clientY: 10 });
  });
}

async function show(trackName: string) {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: trackName }));
  });
}

async function tickClickedAt(bridge: ReturnType<typeof createFakeBridge>, canvas: HTMLElement, gridX: number) {
  await addNoteByHand(canvas, { clientX: GUTTER + gridX, clientY: 230 });
  const added = bridge.commands.at(-1);
  if (added?.type !== "addNote") throw new Error("the click did not add a note");
  return added.startTick;
}

describe("the clip strip", () => {
  it("shows one block per clip of the track in the editor, at its bars", async () => {
    const { strip } = await renderApp();

    expect(blocks(strip)).toEqual([
      { name: "Intro, bar 1", left: "0px", width: `${PX_PER_BAR}px` },
      { name: "Verse, bars 3 to 4", left: `${2 * PX_PER_BAR}px`, width: `${2 * PX_PER_BAR}px` },
    ]);
  });

  it("shows each clip's name on its block", async () => {
    const { strip } = await renderApp();

    expect(within(strip).getAllByRole("listitem").map((block) => block.textContent)).toEqual(["Intro", "Verse"]);

    await show("Bass");

    expect(within(strip).getByRole("listitem").textContent).toBe("Bass");
  });

  it("shows the other track's blocks when that track is chosen", async () => {
    const { strip } = await renderApp();

    await show("Bass");

    expect(blocks(strip)).toEqual([{ name: "Bass, bars 1 to 4", left: "0px", width: `${BARS * PX_PER_BAR}px` }]);
  });

  it("zooms with the notes on a pinch over the notes", async () => {
    const { bridge, canvas, strip } = await renderApp();

    await pinch(canvas, 0.5, 2 * PX_PER_BAR);

    expect(blocks(strip)).toEqual([{ name: "Verse, bars 3 to 4", left: `${2 * PX_PER_BAR}px`, width: `${2 * PX_PER_BAR}px` }]);
    expect(await tickClickedAt(bridge, canvas, 0)).toBe(BAR);
  });

  it("zooms the notes with it on a pinch over the strip", async () => {
    const { bridge, canvas, strip } = await renderApp();

    await pinch(strip, 0.5, 2 * PX_PER_BAR);

    expect(await tickClickedAt(bridge, canvas, 0)).toBe(BAR);
    expect(blocks(strip)).toEqual([{ name: "Verse, bars 3 to 4", left: `${2 * PX_PER_BAR}px`, width: `${2 * PX_PER_BAR}px` }]);
  });

  it("scrolls with the notes on a sideways swipe over the strip", async () => {
    const { bridge, canvas, strip } = await renderApp();
    await pinch(canvas, 0.5, 2 * PX_PER_BAR);

    await swipe(strip, PX_PER_BAR);

    expect(blocks(strip)).toEqual([{ name: "Verse, bars 3 to 4", left: `${PX_PER_BAR}px`, width: `${3 * PX_PER_BAR}px` }]);
    expect(await tickClickedAt(bridge, canvas, 0)).toBe(BAR + BAR / 2);
  });

  it("starts its blocks where the grid starts, after the keys or the pads", async () => {
    const { strip } = await renderApp();
    expect(strip.style.left).toBe(`${GUTTER}px`);

    await show("Drums");

    const padsPxPerBar = (GUTTER + BARS * PX_PER_BAR - PAD_GUTTER) / BARS;
    expect(strip.style.left).toBe(`${PAD_GUTTER}px`);
    expect(blocks(strip)).toEqual([{ name: "Drums, bar 2", left: `${padsPxPerBar}px`, width: `${padsPxPerBar}px` }]);
  });
});

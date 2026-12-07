import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, drag, GUTTER, highEnd, onHigh, onLow, project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp() {
  const bridge = createFakeBridge(project);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, ruler: screen.getByLabelText("Ruler") };
}

const readout = () => screen.queryByRole("status", { name: "Selected notes" })?.textContent ?? null;

const BAR_PX = 384;
const BEAT_PX = 96;
const ROW_PX = 20;
const at = (x: number) => ({ clientX: GUTTER + x });
const setCycle = (startTick: number, endTick: number) => ({ type: "setCycle", startTick, endTick });
const atTick2500 = at(250);

describe("the ruler", () => {
  it("moves the playhead to the grid step nearest a click, and edits and selects nothing", async () => {
    const { bridge, ruler } = await renderApp();

    await click(ruler, atTick2500);

    expect(bridge.seekCalls).toEqual([2_400]);
    expect(bridge.commands).toEqual([]);
    expect(readout()).toBeNull();
  });

  it("uses the grid setting, going to the quarter nearest the click", async () => {
    const { bridge, ruler } = await renderApp();
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "960" } });

    await click(ruler, atTick2500);

    expect(bridge.seekCalls).toEqual([2_880]);
  });

  it("ignores a click over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    await click(ruler, { clientX: GUTTER - 10 });
    expect(bridge.seekCalls).toEqual([]);
  });
});

describe("setting the cycle on the ruler", () => {
  it("sets the cycle to the bars a drag passes over, and leaves the playhead where it was", async () => {
    const { bridge, ruler } = await renderApp();

    const insideBar2 = at(BAR_PX + 40);
    const furtherInsideBar2 = at(BAR_PX + 200);
    await drag(ruler, insideBar2, furtherInsideBar2);

    expect(bridge.commands).toEqual([setCycle(3_840, 7_680)]);
    expect(bridge.seekCalls).toEqual([]);
  });

  it("works the same dragged right to left, across a bar line", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, cycleRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    await drag(ruler, at(BAR_PX + 50), at(BAR_PX - 50));

    expect(bridge.commands.at(-1)).toEqual(setCycle(0, 7_680));
  });

  it("snaps to beats instead of bars with Option held", async () => {
    const { bridge, ruler } = await renderApp();

    const insideBeat2 = at(BEAT_PX + 10);
    const insideBeat3 = at(2 * BEAT_PX + 60);
    await drag(ruler, insideBeat2, insideBeat3, { altKey: true });

    expect(bridge.commands).toEqual([setCycle(960, 2_880)]);
  });

  it("keeps the cycle inside the project when the drag runs past its end", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(BAR_PX + 40), at(2 * BAR_PX + 500));
    expect(bridge.commands).toEqual([setCycle(3_840, 7_680)]);
  });

  it("sends nothing when the drag ends on the cycle there already is, the fixture's two bars", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(40), at(BAR_PX + 200));
    expect(bridge.commands).toEqual([]);
  });

  it("sends one step setting the cycle a drag passes over while the cycle is off, which the core makes turn the cycle on", async () => {
    const bridge = createFakeBridge({ ...project, cycleOn: false });
    await renderLoaded(<App bridge={bridge} />);

    await drag(screen.getByLabelText("Ruler"), at(BAR_PX + 40), at(BAR_PX + 200));

    expect(bridge.commands).toEqual([setCycle(3_840, 7_680)]);
    expect(bridge.batches).toEqual([]);
  });

  it("sends the cycle there already is while the cycle is off, by a drag, an Option-drag or a double-click, so each turns it on", async () => {
    const bridge = createFakeBridge({ ...project, cycleOn: false });
    await renderLoaded(<App bridge={bridge} />);
    const ruler = screen.getByLabelText("Ruler");

    await drag(ruler, at(40), at(BAR_PX + 200));
    await drag(ruler, at(10), at(2 * BAR_PX - 10), { altKey: true });
    await act(async () => {
      fireEvent.doubleClick(ruler, at(100));
    });

    expect(bridge.commands).toEqual([setCycle(0, 7_680), setCycle(0, 7_680), setCycle(0, 7_680)]);
  });

  it("treats a press and release that barely moves as a click", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(250), at(252));
    expect(bridge.commands).toEqual([]);
    expect(bridge.seekCalls).toEqual([2_400]);
  });

  it("sets the cycle back to the whole project on a double-click", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, cycleRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    await act(async () => {
      fireEvent.doubleClick(ruler, at(100));
    });

    expect(bridge.commands.at(-1)).toEqual(setCycle(0, 7_680));
  });

  it("leaves the cycle alone on a double-click over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, cycleRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    await act(async () => {
      fireEvent.doubleClick(ruler, { clientX: GUTTER - 10 });
    });

    expect(bridge.commands).toHaveLength(1);
  });

  it("moves the playhead once, not twice, for the two clicks of a double-click", async () => {
    const { bridge, ruler } = await renderApp();
    await click(ruler, at(250), { detail: 1 });
    await click(ruler, at(250), { detail: 2 });
    expect(bridge.seekCalls).toEqual([2_400]);
  });

  it("is not ended by another mouse button being released", async () => {
    const { bridge, ruler } = await renderApp();
    await act(async () => {
      fireEvent.mouseDown(ruler, { button: 0, ...at(BAR_PX + 40) });
      fireEvent.mouseMove(window, at(BAR_PX + 100));
      fireEvent.mouseUp(window, { button: 2, ...at(BAR_PX + 100) });
    });
    expect(bridge.commands).toEqual([]);

    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, ...at(BAR_PX + 100) });
    });
    expect(bridge.commands).toEqual([setCycle(3_840, 7_680)]);
  });

  it("is abandoned with Escape", async () => {
    const { bridge, ruler } = await renderApp();
    await act(async () => {
      fireEvent.mouseDown(ruler, { button: 0, ...at(BAR_PX + 40) });
      fireEvent.mouseMove(window, at(BAR_PX + 100));
      fireEvent.keyDown(window, { key: "Escape" });
      fireEvent.mouseUp(window, { button: 0, ...at(BAR_PX + 100) });
    });
    expect(bridge.commands).toEqual([]);
    expect(bridge.seekCalls).toEqual([]);
  });

  it("puts the playhead at the cycle's start for a click past the cycle's end, the one place playback could wrap to", async () => {
    const bridge = createFakeBridge({ ...project, cycleRange: { startTick: 0, endTick: 3_840 } });
    await renderLoaded(<App bridge={bridge} />);

    await click(screen.getByLabelText("Ruler"), at(BAR_PX + 100));

    expect(bridge.seekCalls).toEqual([0]);
  });

  it("puts the playhead where it is clicked past the cycle's end while the cycle is off, since play then runs on to the project's end", async () => {
    const bridge = createFakeBridge({ ...project, cycleRange: { startTick: 0, endTick: 3_840 }, cycleOn: false });
    await renderLoaded(<App bridge={bridge} />);

    await click(screen.getByLabelText("Ruler"), at(BAR_PX + 100));

    expect(bridge.seekCalls).toEqual([4_800]);
  });

  it("does not start a cycle from over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, { clientX: GUTTER - 10 }, at(BAR_PX + 200));
    expect(bridge.commands).toEqual([]);
  });
});

describe("the selected-note readout", () => {
  it("is absent with nothing selected", async () => {
    await renderApp();
    expect(readout()).toBeNull();
  });

  it("gives one note's pitch, position and length", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);
    expect(readout()).toBe("D3 · 1.1.000 · 1/4");
  });

  it("gives the bars several notes span", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });
    expect(readout()).toBe("bars 1 to 2");
  });

  it("shows the new length while a resize is being dragged, before it is applied, and the core's answer once it is over", async () => {
    const { bridge, canvas } = await renderApp();

    const aSixteenthShorter = { clientX: highEnd.clientX - 24, clientY: highEnd.clientY };
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...highEnd });
      fireEvent.mouseMove(window, aSixteenthShorter);
    });

    expect(readout()).toBe("A4 · 2.1.000 · 1/16");
    expect(bridge.commands).toEqual([]);

    await act(async () => {
      fireEvent.mouseUp(window, aSixteenthShorter);
    });
    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [{ clipId: 1, noteId: 2 }], deltaTicks: -240 }]);
    expect(readout()).toBe("A4 · 2.1.000 · 1/8");
  });

  it("shows where a note would land while it is being moved", async () => {
    const { canvas } = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onLow });
      fireEvent.mouseMove(window, { clientX: onLow.clientX + BEAT_PX, clientY: onLow.clientY - ROW_PX });
    });

    expect(readout()).toBe("D#3 · 1.2.000 · 1/4");
  });
});

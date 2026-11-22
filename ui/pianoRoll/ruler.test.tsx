// Seam: the ruler and the selected-note readout, through the UI.
// The bridge is faked at the IPC boundary; the roll is laid out by rollFixture
// (2 bars across 768 px after a 44 px gutter: 0.1 px per tick).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, drag, GUTTER, highEnd, onHigh, onLow, project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp() {
  const bridge = createFakeBridge(project);
  render(<App bridge={bridge} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, canvas, ruler: screen.getByLabelText("Ruler") };
}

const readout = () => screen.queryByRole("status", { name: "Selected notes" })?.textContent ?? null;

describe("the ruler", () => {
  it("moves the playhead to the grid step nearest a click", async () => {
    const { bridge, ruler } = await renderApp();

    await click(ruler, { clientX: GUTTER + 250 }); // tick 2_500 on a 1/16 grid

    expect(bridge.seekCalls).toEqual([2_400]);
    // Moving the playhead edits nothing and selects nothing.
    expect(bridge.commands).toEqual([]);
    expect(readout()).toBeNull();
  });

  it("uses the grid setting", async () => {
    const { bridge, ruler } = await renderApp();
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "960" } });

    await click(ruler, { clientX: GUTTER + 250 });

    expect(bridge.seekCalls).toEqual([2_880]); // the nearest quarter: 2_500 is closer to 2_880 than to 1_920
  });

  it("ignores a click over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    await click(ruler, { clientX: GUTTER - 10 });
    expect(bridge.seekCalls).toEqual([]);
  });
});

// One bar is 384 px and one beat 96 px in the fixture.
const BAR_PX = 384;
const BEAT_PX = 96;
const at = (x: number) => ({ clientX: GUTTER + x });
const setLoop = (startTick: number, endTick: number) => ({ type: "setLoop", startTick, endTick });

describe("setting the loop on the ruler", () => {
  it("loops the bars a drag passes over", async () => {
    const { bridge, ruler } = await renderApp();

    // From inside bar 2 to further inside bar 2: all of bar 2.
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    expect(bridge.commands).toEqual([setLoop(3_840, 7_680)]);
    // A drag is not a click: the playhead stays where it was.
    expect(bridge.seekCalls).toEqual([]);
  });

  it("works the same dragged right to left, across a bar line", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, loopRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    await drag(ruler, at(BAR_PX + 50), at(BAR_PX - 50));

    expect(bridge.commands.at(-1)).toEqual(setLoop(0, 7_680));
  });

  it("snaps to beats instead of bars with Option held", async () => {
    const { bridge, ruler } = await renderApp();

    // From inside beat 2 of bar 1 to inside beat 3: those two beats.
    await drag(ruler, at(BEAT_PX + 10), at(2 * BEAT_PX + 60), { altKey: true });

    expect(bridge.commands).toEqual([setLoop(960, 2_880)]);
  });

  it("keeps the loop inside the project when the drag runs past its end", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(BAR_PX + 40), at(2 * BAR_PX + 500));
    expect(bridge.commands).toEqual([setLoop(3_840, 7_680)]);
  });

  it("sends nothing when the drag ends on the loop there already is", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(40), at(BAR_PX + 200)); // both bars: the fixture's loop
    expect(bridge.commands).toEqual([]);
  });

  it("treats a press and release that barely moves as a click", async () => {
    const { bridge, ruler } = await renderApp();
    await drag(ruler, at(250), at(252));
    expect(bridge.commands).toEqual([]);
    expect(bridge.seekCalls).toEqual([2_400]);
  });

  it("goes back to looping the whole project on a double-click", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, loopRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
    await drag(ruler, at(BAR_PX + 40), at(BAR_PX + 200));

    await act(async () => {
      fireEvent.doubleClick(ruler, at(100));
    });

    expect(bridge.commands.at(-1)).toEqual(setLoop(0, 7_680));
  });

  it("leaves the loop alone on a double-click over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    bridge.respond = () => ({ project: { ...project, loopRange: { startTick: 3_840, endTick: 7_680 } }, notes: [] });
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
    expect(bridge.commands).toEqual([setLoop(3_840, 7_680)]);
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

  it("puts the playhead at the loop's start for a click past the loop's end", async () => {
    // Playback could only wrap from there, so that is where the engine goes too.
    const bridge = createFakeBridge({ ...project, loopRange: { startTick: 0, endTick: 3_840 } });
    render(<App bridge={bridge} />);
    await screen.findByLabelText("Piano roll");
    await act(async () => {});

    await click(screen.getByLabelText("Ruler"), at(BAR_PX + 100));

    expect(bridge.seekCalls).toEqual([0]);
  });

  it("does not start a loop from over the key gutter", async () => {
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

  it("shows the new length while a resize is being dragged, before it is applied", async () => {
    const { bridge, canvas } = await renderApp();

    // `high` is an eighth at 2.1.000; drag its end 24 px (240 ticks) to the left.
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...highEnd });
      fireEvent.mouseMove(window, { clientX: highEnd.clientX - 24, clientY: highEnd.clientY });
    });

    expect(readout()).toBe("A4 · 2.1.000 · 1/16");
    expect(bridge.commands).toEqual([]);

    await act(async () => {
      fireEvent.mouseUp(window, { clientX: highEnd.clientX - 24, clientY: highEnd.clientY });
    });
    expect(bridge.commands).toEqual([{ type: "resizeNotes", notes: [{ clipId: 1, noteId: 2 }], deltaTicks: -240 }]);
    // The core's answer (unchanged here) is what shows once the drag is over.
    expect(readout()).toBe("A4 · 2.1.000 · 1/8");
  });

  it("shows where a note would land while it is being moved", async () => {
    const { canvas } = await renderApp();

    // `low` up one row (20 px) and one beat (96 px) to the right.
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...onLow });
      fireEvent.mouseMove(window, { clientX: onLow.clientX + 96, clientY: onLow.clientY - 20 });
    });

    expect(readout()).toBe("D#3 · 1.2.000 · 1/4");
  });
});

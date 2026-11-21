// Seam: the ruler and the selected-note readout, through the UI.
// The bridge is faked at the IPC boundary; the roll is laid out by rollFixture
// (2 bars across 768 px after a 44 px gutter: 0.1 px per tick).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { click, GUTTER, highEnd, onHigh, onLow, project, useFixedRollSize } from "../testing/rollFixture";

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

    fireEvent.click(ruler, { clientX: GUTTER + 250 }); // tick 2_500 on a 1/16 grid

    expect(bridge.seekCalls).toEqual([2_400]);
    // Moving the playhead edits nothing and selects nothing.
    expect(bridge.commands).toEqual([]);
    expect(readout()).toBeNull();
  });

  it("uses the grid setting", async () => {
    const { bridge, ruler } = await renderApp();
    fireEvent.change(screen.getByLabelText("Grid"), { target: { value: "960" } });

    fireEvent.click(ruler, { clientX: GUTTER + 250 });

    expect(bridge.seekCalls).toEqual([2_880]); // the nearest quarter: 2_500 is closer to 2_880 than to 1_920
  });

  it("ignores a click over the key gutter", async () => {
    const { bridge, ruler } = await renderApp();
    fireEvent.click(ruler, { clientX: GUTTER - 10 });
    expect(bridge.seekCalls).toEqual([]);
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

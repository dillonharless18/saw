import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { anExample, aReading } from "../testing/toneFixture";
import { click, GRID_STEP, high, low, onHigh, onLow, pressKey, project, ref, setTheGrid, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(bridge = createFakeBridge(project)) {
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

const swung = (notes: NoteView[], percent: number, stepTicks = GRID_STEP) => ({ type: "swingNotes", notes: notes.map(ref), stepTicks, percent });

const percentBox = () => screen.getByLabelText("Swing percent") as HTMLInputElement;

async function typeInto(into: HTMLInputElement, text: string, key = "Enter") {
  await act(async () => {
    fireEvent.change(into, { target: { value: text } });
    fireEvent.keyDown(into, { key });
  });
}

describe("swinging the selection by hand", () => {
  it("opens with Shift-Q beside Q and swings the selected notes on the Grid's step", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    const event = await pressKey("Q", { shiftKey: true });

    expect(event.defaultPrevented).toBe(true);
    expect(bridge.commands).toEqual([]);
    expect(percentBox().value).toBe("60");
    await typeInto(percentBox(), "67");
    expect(bridge.commands).toEqual([swung([low, high], 67)]);
    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
  });

  it("remembers the percent for the next swing", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });
    await typeInto(percentBox(), "54");

    await pressKey("Q", { shiftKey: true });

    expect(percentBox().value).toBe("54");
  });

  it("closes with Escape and swings nothing", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    await typeInto(percentBox(), "70", "Escape");

    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
    expect(bridge.commands).toEqual([]);
  });

  it("swings nothing at a percent outside 50 to 75, and says what it takes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    await typeInto(percentBox(), "80");

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText(/A whole percent from 50 \(straight\) to 75/)).toBeTruthy();
  });

  it("says to set the Grid to 1/8 or 1/16 when it is on another step, and swings nothing", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await setTheGrid(960);
    await pressKey("Q", { shiftKey: true });

    await typeInto(percentBox(), "60");

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText(/set the Grid to 1\/8 or 1\/16 first/)).toBeTruthy();
  });

  it("closes when the selection goes, and stays closed when notes are selected again", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    await click(canvas, { clientX: 300, clientY: 250 });
    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
    await click(canvas, onLow);

    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
  });

  it("does nothing with no selection", async () => {
    const { bridge } = await renderApp();

    const event = await pressKey("Q", { shiftKey: true });

    expect(event.defaultPrevented).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
    expect(bridge.commands).toEqual([]);
  });
});

describe("swinging by hand in a project that keeps the tone's swing", () => {
  const swungTone = { examples: [anExample(92)], swing: { step: "1/8" as const, percent: 62 }, swingOn: true, reading: aReading({ examples: 1 }) };
  const tonesSwitch = () => screen.getByRole("checkbox", { name: "Start from the tone's swing" }) as HTMLInputElement;

  it("starts from the tone's swing, and from straight once the switch is off, which the project keeps", async () => {
    const { bridge, canvas } = await renderApp(createFakeBridge({ ...project, tone: swungTone }));
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    expect(percentBox().value).toBe("62");
    expect(tonesSwitch().checked).toBe(true);
    expect(screen.getByText(/The tone swings 8ths at 62%/)).toBeTruthy();

    await act(async () => fireEvent.click(tonesSwitch()));

    expect(bridge.setToneSwingOnCalls).toEqual([false]);
    expect(tonesSwitch().checked).toBe(false);
    expect(percentBox().value).toBe("50");
    await typeInto(percentBox(), "50", "Escape");
    await pressKey("Q", { shiftKey: true });
    expect(percentBox().value).toBe("50");
  });

  it("shows no switch with no swing kept", async () => {
    const { canvas } = await renderApp(createFakeBridge({ ...project, tone: { ...swungTone, swing: null } }));
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    expect(percentBox().value).toBe("60");
    expect(screen.queryByRole("checkbox", { name: "Start from the tone's swing" })).toBeNull();
  });
});

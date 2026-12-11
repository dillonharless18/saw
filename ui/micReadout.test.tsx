import { act, cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { levelShown } from "./MicReadout";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const A4 = 69;
const SUNG_LEVEL = 0.35;
const QUIET_LEVEL = 0.0004;
const onVoice: ProjectView = { ...project, notes: [], recordInput: "voice", tracks: [track(1, "Synth")] };

async function renderApp() {
  const bridge = createFakeBridge(onVoice);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const noteHeard = () => screen.queryByRole("status", { name: "Note heard" });
const micLevel = () => screen.queryByLabelText("Mic level") as HTMLMeterElement | null;

describe("the mic readout", () => {
  it("shows the note and level the recorder hears during a Voice take, and hides at stop", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");

    await act(async () => bridge.emitMicHeard({ level: SUNG_LEVEL, pitch: A4 }));
    expect(noteHeard()?.textContent).toBe("A4");
    expect(micLevel()?.value).toBeCloseTo(levelShown(SUNG_LEVEL));

    await user.click(screen.getByRole("button", { name: "Stop" }));
    expect(noteHeard()).toBeNull();
    expect(micLevel()).toBeNull();
  });

  it("shows what the mic hears during the count-in, from beat to beat", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");
    await act(async () => bridge.countsIn(1));

    await act(async () => bridge.emitMicHeard({ level: SUNG_LEVEL, pitch: A4 }));
    expect(noteHeard()?.textContent).toBe("A4");

    await act(async () => bridge.countsIn(4));
    expect(noteHeard()?.textContent).toBe("A4");
  });

  it("is blank for silence but still shows the level", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");

    await act(async () => bridge.emitMicHeard({ level: QUIET_LEVEL, pitch: null }));

    expect(noteHeard()?.textContent).toBe("");
    expect(micLevel()).not.toBeNull();
  });

  it("shows nothing until the recorder hears something", async () => {
    const { user } = await renderApp();
    await user.keyboard("r");

    expect(noteHeard()).toBeNull();
  });

  it("does not carry a note heard after stop into the next take", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await act(async () => bridge.emitMicHeard({ level: SUNG_LEVEL, pitch: A4 }));

    await user.keyboard("r");

    expect(noteHeard()).toBeNull();
  });
});

describe("the level shown", () => {
  it("runs from the quiet level at -60 dBFS to full scale", () => {
    expect(levelShown(0)).toBe(0);
    expect(levelShown(0.001)).toBeCloseTo(0);
    expect(levelShown(0.01)).toBeCloseTo(1 / 3);
    expect(levelShown(1)).toBe(1);
    expect(levelShown(2)).toBe(1);
  });
});

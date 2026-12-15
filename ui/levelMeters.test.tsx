import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const KEYS = 1;
const BASS = 2;
const twoTracks = { ...emptyProject, tracks: [track(KEYS, "Keys"), track(BASS, "Bass", { sound: "bass" as const })] };
const reading = (name: string) => screen.getByRole("meter", { name: `${name}: level` }).getAttribute("aria-valuetext");

async function renderApp() {
  const bridge = createFakeBridge(twoTracks);
  await renderLoaded(<App bridge={bridge} />);
  return bridge;
}

describe("the levels the engine reports", () => {
  it("move each track's meter, and a track the engine leaves out reads silent", async () => {
    const bridge = await renderApp();
    expect([reading("Keys"), reading("Bass")]).toEqual(["silent", "silent"]);

    await act(async () => bridge.emitLevels([{ track: BASS, level: 0.5, clipped: false }]));
    expect([reading("Keys"), reading("Bass")]).toEqual(["silent", "-6 dB"]);

    await act(async () => bridge.emitLevels([{ track: KEYS, level: 1, clipped: true }]));
    expect([reading("Keys"), reading("Bass")]).toEqual(["clipping", "silent"]);
  });

  it("move the master's two meters in Write, each side on its own, and a side left out reads silent", async () => {
    const bridge = await renderApp();
    expect([reading("Master left"), reading("Master right")]).toEqual(["silent", "silent"]);

    await act(async () => bridge.emitMasterLevel([{ side: "right", level: 0.5, clipped: false }]));
    expect([reading("Master left"), reading("Master right")]).toEqual(["silent", "-6 dB"]);
    expect(screen.getByRole("meter", { name: "Master right: level" }).closest("[aria-label='Master']")).not.toBeNull();

    await act(async () => bridge.emitMasterLevel([{ side: "left", level: 1, clipped: true }]));
    expect([reading("Master left"), reading("Master right")]).toEqual(["clipping", "silent"]);
    expect(screen.getByRole("meter", { name: "Master left: level" }).classList.contains("is-clipped")).toBe(true);
  });
});

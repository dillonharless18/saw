import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const twoTracks: ProjectView = { ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })] };

async function renderApp() {
  const bridge = createFakeBridge(twoTracks);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const trackIdsTold = (told: (number | null)[]) => told.filter((trackId) => trackId !== null);

describe("the track showing, told to the bridge so a keyboard plays it", () => {
  it("is told once the project loads", async () => {
    const { bridge } = await renderApp();

    expect(trackIdsTold(bridge.tracksShowing)).toEqual([SYNTH]);
  });

  it("is told again when another track is shown, and only then", async () => {
    const { bridge, user } = await renderApp();

    await user.click(row("Bass"));
    await user.click(row("Bass"));

    expect(trackIdsTold(bridge.tracksShowing)).toEqual([SYNTH, BASS]);
  });
});

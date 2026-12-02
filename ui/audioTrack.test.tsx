import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { letGoAt, moveThePointerTo, pressInTheStrip } from "./testing/clipStrip";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { GUTTER, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const VOCALS = 2;
const PX_PER_BAR = 768 / emptyProject.lengthBars;

const synthAndVocals: ProjectView = {
  ...emptyProject,
  tracks: [track(SYNTH, "Synth"), track(VOCALS, "Vocals", { sound: "audio", clips: [] })],
};

async function renderApp(open: ProjectView = emptyProject) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const addMenu = () => within(trackList()).getByRole("combobox", { name: "Add track" });
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
const theStrip = () => screen.getByRole("list", { name: "Clips" });
const blocks = () => within(theStrip()).queryAllByRole("listitem");

describe("an audio track", () => {
  it("added from the menu shows an empty audio lane under the ruler and clip strip, not the piano roll", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(addMenu(), "Audio");

    expect(bridge.addTrackSounds).toEqual(["audio"]);
    expect(showing()).toBe("Audio");
    expect(screen.getByRole("region", { name: "Audio lane" })).toBeTruthy();
    expect(screen.queryByLabelText("Piano roll")).toBeNull();
    expect(screen.queryByLabelText("Step grid")).toBeNull();
    expect(screen.getByLabelText("Ruler")).toBeTruthy();
    expect(blocks()).toEqual([]);
  });

  it("has no sound picker in the track list, and says it is audio", async () => {
    await renderApp(synthAndVocals);

    expect(within(trackList()).queryByRole("combobox", { name: "Vocals: sound" })).toBeNull();
    expect(within(trackList()).getByRole("combobox", { name: "Synth: sound" })).toBeTruthy();
    expect(within(trackList()).getByTitle("Vocals is an audio track: it holds audio, not notes.").textContent).toBe("Audio");
  });

  it("draws no clip on its strip", async () => {
    const { bridge, user } = await renderApp(synthAndVocals);
    await user.click(within(trackList()).getByRole("button", { name: "Vocals" }));
    const [from, to] = [GUTTER + PX_PER_BAR / 2, GUTTER + 2.5 * PX_PER_BAR];

    await pressInTheStrip(theStrip(), from);
    await moveThePointerTo(to);
    await letGoAt(to);

    expect(bridge.commands).toEqual([]);
    expect(blocks()).toEqual([]);
  });

  it("gives the piano roll back on going to an instrument track", async () => {
    const { user } = await renderApp(synthAndVocals);
    await user.click(within(trackList()).getByRole("button", { name: "Vocals" }));

    await user.click(within(trackList()).getByRole("button", { name: "Synth" }));

    expect(screen.getByLabelText("Piano roll")).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Audio lane" })).toBeNull();
  });
});

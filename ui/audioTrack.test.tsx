import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { dragInTheStrip } from "./testing/clipStrip";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, GUTTER, onLow, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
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
    await waitFor(() => expect(showing()).toBe("Audio"));
    expect(screen.getByRole("region", { name: "Audio lane" })).toBeTruthy();
    expect(screen.queryByLabelText("Piano roll")).toBeNull();
    expect(screen.queryByLabelText("Step grid")).toBeNull();
    expect(screen.getByLabelText("Ruler")).toBeTruthy();
    expect(blocks()).toEqual([]);
  });

  it("has no sound picker nor sound settings in the track list, and says it is audio", async () => {
    await renderApp(synthAndVocals);

    expect(within(trackList()).queryByRole("combobox", { name: "Vocals: sound" })).toBeNull();
    expect(within(trackList()).queryByRole("combobox", { name: "Vocals: change sound" })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /^Vocals: edit sound/ })).toBeNull();
    expect(within(trackList()).getByRole("button", { name: "Synth: edit sound Synth" })).toBeTruthy();
    expect(within(trackList()).getByTitle("Vocals is an audio track: it holds audio, not notes.").textContent).toBe("Audio");
  });

  it("draws no clip on its strip", async () => {
    const { bridge, user } = await renderApp(synthAndVocals);
    await user.click(within(trackList()).getByRole("button", { name: "Vocals" }));
    const [from, to] = [GUTTER + PX_PER_BAR / 2, GUTTER + 2.5 * PX_PER_BAR];

    await dragInTheStrip(theStrip(), from, to);

    expect(bridge.commands).toEqual([]);
    expect(blocks()).toEqual([]);
  });

  it("refuses a paste onto it with the core's words, as the core refuses every note there", async () => {
    const REFUSED = '"Vocals" is an audio track: it holds no notes, so it stays empty until audio is imported';
    const bridge = createFakeBridge({ ...project, tracks: [...project.tracks, track(VOCALS, "Vocals", { sound: "audio", clips: [] })] });
    bridge.respondBatch = () => {
      throw REFUSED;
    };
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup();
    await click(canvas, onLow);
    await pressKey("c", { metaKey: true });
    await user.click(within(trackList()).getByRole("button", { name: "Vocals" }));

    await pressKey("v", { metaKey: true });

    expect(bridge.batches.flat().every((command) => "trackId" in command && command.trackId === VOCALS)).toBe(true);
    expect(bridge.batches).toHaveLength(1);
    expect(screen.getByRole("alert").textContent).toBe(`Could not paste: ${REFUSED}`);
  });

  it("gives the piano roll back on going to an instrument track", async () => {
    const { user } = await renderApp(synthAndVocals);
    await user.click(within(trackList()).getByRole("button", { name: "Vocals" }));

    await user.click(within(trackList()).getByRole("button", { name: "Synth" }));

    expect(screen.getByLabelText("Piano roll")).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Audio lane" })).toBeNull();
  });
});

import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { AUDIO, type ProjectView, type TrackView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { trackMenuItem } from "./testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const original = project.tracks[0];
const BOUNCED_WORDS = `Bounced “${original.name}” to the audio track “${original.name} (audio)” and muted “${original.name}”. ⌘Z takes it back.`;
const bounce: TrackView = { ...original, id: 40, name: `${original.name} (audio)`, sound: AUDIO, clips: [] };
const afterTheBounce: ProjectView = { ...project, tracks: [{ ...original, muted: true }, bounce, ...project.tracks.slice(1)] };

async function renderApp({ savedAs = "Song" as string | null } = {}) {
  const bridge = createFakeBridge(project);
  bridge.savedAs = savedAs;
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  const bounceIt = () => user.click(trackMenuItem(original.name, "Bounce to Audio"));
  return { bridge, bounceIt, user };
}

const notice = async () => (await screen.findByRole("alert")).textContent;
const trackNames = () => within(screen.getByRole("navigation", { name: "Tracks" })).getAllByRole("button", { name: /^[^:]+$/ }).map((button) => button.textContent);
const findSaveFirst = () => screen.findByRole("alertdialog", { name: "Save the project first?" });

describe("Bounce to Audio from a track's menu", () => {
  it("asks the core to bounce the track and says it is bouncing", async () => {
    const { bridge, bounceIt } = await renderApp();

    await bounceIt();

    expect(bridge.tracksBounced).toEqual([original.id]);
    expect(await notice()).toBe(`Bouncing “${original.name}”…`);
  });

  it("shows the song with the bounce and its words when it is finished", async () => {
    const { bridge, bounceIt } = await renderApp();
    await bounceIt();

    await act(async () => bridge.finishBounce({ words: BOUNCED_WORDS, project: afterTheBounce }));

    expect(await notice()).toBe(BOUNCED_WORDS);
    expect(trackNames()).toContain(bounce.name);
  });

  it("keeps the finished words when the bounce ends before its reply", async () => {
    const { bridge, bounceIt } = await renderApp();
    const replying = bridge.bounceTrack;
    bridge.bounceTrack = async (trackId) => {
      const said = await replying(trackId);
      bridge.finishBounce({ words: BOUNCED_WORDS, project: afterTheBounce });
      return said;
    };

    await bounceIt();

    expect(await notice()).toBe(BOUNCED_WORDS);
  });

  it("says why when it is refused or nothing was added, and the song is as it was", async () => {
    const { bridge, bounceIt } = await renderApp();
    bridge.refuseBounce = `“${original.name}” has no notes or audio clips, so there is nothing to bounce.`;

    await bounceIt();
    expect(await notice()).toBe(bridge.refuseBounce);

    await act(async () => bridge.finishBounce({ words: "The song was closed while it was bouncing, so nothing was added.", project: null }));
    expect(await notice()).toBe("The song was closed while it was bouncing, so nothing was added.");
    expect(trackNames()).not.toContain(bounce.name);
  });
});

describe("Bounce to Audio in a song never saved", () => {
  it("asks to save first, and Cancel bounces nothing", async () => {
    const { bridge, bounceIt, user } = await renderApp({ savedAs: null });

    await bounceIt();
    const asked = await findSaveFirst();
    expect(asked.textContent).toContain("Imported and bounced audio is kept in the project's folder");
    await user.click(within(asked).getByRole("button", { name: "Cancel" }));

    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.tracksBounced).toEqual([]);
  });

  it("saves on Save…, then bounces", async () => {
    const { bridge, bounceIt, user } = await renderApp({ savedAs: null });

    await bounceIt();
    await user.click(within(await findSaveFirst()).getByRole("button", { name: "Save…" }));

    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.tracksBounced).toEqual([original.id]);
  });
});

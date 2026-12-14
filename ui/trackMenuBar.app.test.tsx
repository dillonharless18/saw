import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import type { TrackMenuChoice } from "./trackMenuBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const twoTracks: ProjectView = { ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass", shownOnOthers: false })] };

async function renderApp(open: ProjectView = twoTracks) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
const names = () => [...trackList().querySelectorAll("button.track")].map((button) => button.textContent);
const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const choose = (bridge: ReturnType<typeof createFakeBridge>, choice: TrackMenuChoice) => act(async () => bridge.chooseFromTheTrackMenu(choice));

describe("the Track menu in the menu bar", () => {
  it("is told the showing track's state, and follows another track once it is shown", async () => {
    const { bridge, user } = await renderApp();
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ duplicate: true, delete: true, shownOnOthers: { ticked: true, enabled: true } });

    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    await waitFor(() => expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: false } }));
  });

  it("adds a track of the sound chosen under New Track and shows it, taken away again by one undo", async () => {
    const { bridge } = await renderApp(project);

    await choose(bridge, { type: "newTrack", sound: "synth" });

    await waitFor(() => expect(showing()).toBe("Synth 2"));
    expect(bridge.addTrackSounds).toEqual(["synth"]);
    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });
    await pressKey("z", { metaKey: true });
    expect(showing()).toBe("Synth");
  });

  it("duplicates the showing track", async () => {
    const { bridge, user } = await renderApp();
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    await choose(bridge, { type: "duplicate" });

    expect(bridge.duplicateCalls).toEqual([BASS]);
    await waitFor(() => expect(showing()).toBe("Bass copy"));
  });

  it("deletes the showing track and says ⌘Z brings it back", async () => {
    const { bridge, user } = await renderApp();
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));
    bridge.respond = () => ({ project: { ...twoTracks, tracks: [track(SYNTH, "Synth")] }, notes: [] });

    await choose(bridge, { type: "delete" });

    expect(bridge.commands).toEqual([{ type: "removeTrack", trackId: BASS }]);
    await waitFor(() => expect(names()).toEqual(["Synth"]));
    expect(notice()).toBe("Deleted “Bass”. ⌘Z brings it back.");
  });

  it("flips the showing track's note switches, and the ticks follow", async () => {
    const { bridge, user } = await renderApp();
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    await choose(bridge, { type: "shownOnOthers" });
    await choose(bridge, { type: "showsOthers" });

    expect(bridge.trackSettingCalls).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: true } },
      { trackId: BASS, setting: { type: "showsOthers", on: false } },
    ]);
    await waitFor(() => expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: true }, showsOthers: { ticked: false } }));
  });

  it("sends the switch's tick back as the track has it when the change is refused, since the menu ticked it on the click", async () => {
    const { bridge, user } = await renderApp();
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));
    bridge.refuseTrackSetting = "the track is busy";
    const looksBefore = bridge.trackMenuLooks.length;

    await choose(bridge, { type: "shownOnOthers" });

    await waitFor(() => expect(bridge.trackMenuLooks.length).toBe(looksBefore + 1));
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: false } });
  });

  it("does nothing for the items greyed out with one track", async () => {
    const { bridge } = await renderApp(project);
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ duplicate: true, delete: false, shownOnOthers: { enabled: false }, showsOthers: { enabled: false } });

    await choose(bridge, { type: "delete" });
    await choose(bridge, { type: "shownOnOthers" });

    expect(bridge.commands).toEqual([]);
    expect(bridge.trackSettingCalls).toEqual([]);
    await waitFor(() => expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: true, enabled: false } }));
  });
});

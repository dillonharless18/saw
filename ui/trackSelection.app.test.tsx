import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded, renderLoadedInMix } from "./testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const [KICK, SNARE, HATS, BASS] = [1, 2, 3, 4];
const fourTracks: ProjectView = {
  ...project,
  buses: [],
  tracks: [track(KICK, "Kick"), track(SNARE, "Snare"), track(HATS, "Hats"), track(BASS, "Bass", { sound: "bass" })],
};

async function renderApp(open: ProjectView = fourTracks) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

async function renderMix(open: ProjectView = { ...fourTracks, arrangement: "mix" }) {
  const bridge = createFakeBridge(open);
  await renderLoadedInMix(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => within(screen.getByRole("navigation", { name: "Tracks" }));
const head = (name: string) => trackList().getByRole("button", { name });
const selectedHeads = () => [...document.querySelectorAll(".track-list button.track.is-selected")].map((button) => button.textContent);
const showing = () => trackList().getByRole("button", { current: true }).textContent;
const selectedStrips = () => [...document.querySelectorAll(".mix-strip.is-selected")].map((strip) => strip.getAttribute("aria-label"));
const stripName = (name: string) => within(screen.getByRole("group", { name: `${name} strip` })).getByRole("button", { name });

async function clickWith(user: ReturnType<typeof userEvent.setup>, key: "Shift" | "Meta", target: HTMLElement) {
  await user.keyboard(`{${key}>}`);
  await user.click(target);
  await user.keyboard(`{/${key}}`);
}

describe("selecting several tracks in the track list", () => {
  it("selects every track from the one showing to a ⇧-clicked one, and keeps showing the same track", async () => {
    const { user } = await renderApp();
    await user.click(head("Snare"));

    await clickWith(user, "Shift", head("Bass"));

    expect(selectedHeads()).toEqual(["Snare", "Hats", "Bass"]);
    expect(showing()).toBe("Snare");
  });

  it("adds a track with ⌘-click and takes it out again", async () => {
    const { user } = await renderApp();

    await clickWith(user, "Meta", head("Hats"));
    expect(selectedHeads()).toEqual(["Kick", "Hats"]);

    await clickWith(user, "Meta", head("Hats"));
    expect(selectedHeads()).toEqual(["Kick"]);
  });

  it("goes back to one track on a plain click", async () => {
    const { user } = await renderApp();
    await clickWith(user, "Shift", head("Hats"));

    await user.click(head("Snare"));

    expect(selectedHeads()).toEqual(["Snare"]);
    expect(showing()).toBe("Snare");
  });
});

describe("the selection and another project", () => {
  it("is forgotten when another project opens, even one with the same tracks", async () => {
    const { bridge, user } = await renderApp();
    await clickWith(user, "Shift", head("Hats"));
    expect(selectedHeads()).toEqual(["Kick", "Snare", "Hats"]);

    bridge.pickedInOpenPanel = { project: fourTracks, name: "Other" };
    await pressKey("o", { metaKey: true });

    await waitFor(() => expect(selectedHeads()).toEqual(["Kick"]));
  });
});

describe("selecting several tracks in Mix", () => {
  it("marks the selected strips, adding by ⌘-click and a range by ⇧-click on a strip's name", async () => {
    const { user } = await renderMix();
    expect(selectedStrips()).toEqual(["Kick strip"]);

    await clickWith(user, "Meta", stripName("Hats"));
    expect(selectedStrips()).toEqual(["Kick strip", "Hats strip"]);

    await clickWith(user, "Shift", stripName("Bass"));
    expect(selectedStrips()).toEqual(["Hats strip", "Bass strip"]);
  });
});

describe("Track ▸ Bus Selected Tracks", () => {
  it("is offered once a track is selected and greyed out before a project is open", async () => {
    const { bridge } = await renderApp();

    expect(bridge.trackMenuLooks[0]).toMatchObject({ busSelected: false });
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ busSelected: true });
  });

  it("makes one bus for every selected track in one step, which one undo takes back", async () => {
    const { bridge, user } = await renderApp();
    await clickWith(user, "Shift", head("Hats"));

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "busSelected" }));

    expect(bridge.newBusCalls).toEqual([[KICK, SNARE, HATS]]);
    bridge.respondHistory = () => ({ project: { ...fourTracks, redoStep: 1 }, notes: [] });
    await pressKey("z", { metaKey: true });
    expect(bridge.undoCalls).toBe(1);
  });

  it("with one track selected, makes a bus for that track alone", async () => {
    const { bridge, user } = await renderApp();
    await user.click(head("Bass"));

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "busSelected" }));

    expect(bridge.newBusCalls).toEqual([[BASS]]);
  });

  it("makes the bus from the strips selected in Mix", async () => {
    const { bridge, user } = await renderMix();
    await clickWith(user, "Meta", stripName("Bass"));

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "busSelected" }));

    await waitFor(() => expect(bridge.newBusCalls).toEqual([[KICK, BASS]]));
  });
});

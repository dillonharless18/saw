import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import type { EditCommand, ProjectView, Sound, TrackView } from "./bridge";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { pressKey } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const DRUMS = 3;
const VOCALS = 4;

const band: ProjectView = {
  ...emptyProject,
  tracks: [
    track(SYNTH, "Synth"),
    track(BASS, "Bass", { sound: "bass" }),
    track(DRUMS, "Drums", { sound: "drums" }),
    track(VOCALS, "Vocals", { sound: "audio", clips: [] }),
  ],
};

const withTheBass = (project: ProjectView, changed: Partial<TrackView>): ProjectView => ({
  ...project,
  tracks: project.tracks.map((each) => (each.id === BASS ? { ...each, ...changed } : each)),
  doneSteps: [1],
});

function bridgeKeepingTheBassAsSent(open: ProjectView = band) {
  const bridge = createFakeBridge(open);
  let now = open;
  bridge.respond = (command: EditCommand) => {
    if (command.type === "setGlideTime") now = withTheBass(now, { glideMs: command.ms });
    if (command.type === "setTrackSound") now = withTheBass(now, { sound: command.sound as Sound });
    return { project: now, notes: [] };
  };
  bridge.respondHistory = () => {
    now = structuredClone(open);
    return { project: now, notes: [] };
  };
  return bridge;
}

async function renderApp(bridge = bridgeKeepingTheBassAsSent()) {
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const soundWindowOf = (name: string) => screen.getByRole("dialog", { name: `${name}: sound settings` });
const glide = (name: string) => screen.queryByRole("textbox", { name: `${name}: glide` }) as HTMLInputElement | null;
const bassGlide = () => glide("Bass") as HTMLInputElement;
const bassGlideShows = (ms: number) => waitFor(() => expect(bassGlide().value).toBe(String(ms)));

async function openSoundOf(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(within(trackList()).getByRole("button", { name: new RegExp(`^${name}: edit sound`) }));
}

async function renderWithBassSound(bridge = bridgeKeepingTheBassAsSent()) {
  const opened = await renderApp(bridge);
  await openSoundOf(opened.user, "Bass");
  return opened;
}

describe("a bass track's glide field", () => {
  it("is in the bass sound's own window, not on the track's head", async () => {
    const { user } = await renderApp();
    expect(glide("Bass")).toBeNull();

    await openSoundOf(user, "Bass");

    const field = bassGlide().closest("label") as HTMLLabelElement;
    expect(field.textContent?.replace(/\s+/g, " ")).toBe("Glide ms");
    expect(soundWindowOf("Bass").contains(field)).toBe(true);
    expect(within(soundWindowOf("Bass")).getByRole("group", { name: "Notes" }).contains(field)).toBe(true);
    expect(trackList().contains(field)).toBe(false);
  });

  it("shows the glide time in ms, sends a new one, and Undo puts back the old", async () => {
    const { bridge, user } = await renderWithBassSound();
    expect(bassGlide().value).toBe("50");

    await user.clear(bassGlide());
    await user.type(bassGlide(), "120{Enter}");

    expect(bridge.commands).toEqual([{ type: "setGlideTime", trackId: BASS, ms: 120 }]);
    await bassGlideShows(120);
    await pressKey("z", { metaKey: true });
    expect(bridge.undoCalls).toBe(1);
    await bassGlideShows(50);
  });

  it("steps by 10 ms with the arrow keys, sending each step", async () => {
    const { bridge, user } = await renderWithBassSound();

    await user.click(bassGlide());
    await user.keyboard("{ArrowUp}");
    await bassGlideShows(60);
    await user.keyboard("{ArrowUp}");
    await bassGlideShows(70);
    await user.keyboard("{ArrowDown}");
    await bassGlideShows(60);

    expect(bridge.commands).toEqual([
      { type: "setGlideTime", trackId: BASS, ms: 60 },
      { type: "setGlideTime", trackId: BASS, ms: 70 },
      { type: "setGlideTime", trackId: BASS, ms: 60 },
    ]);
  });

  it("counts every arrow press, stepping from the last time sent while the core has not answered", async () => {
    const { bridge, user } = await renderWithBassSound();

    await user.click(bassGlide());
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowDown}");

    expect(bridge.commands).toEqual([
      { type: "setGlideTime", trackId: BASS, ms: 60 },
      { type: "setGlideTime", trackId: BASS, ms: 70 },
      { type: "setGlideTime", trackId: BASS, ms: 60 },
    ]);
    await bassGlideShows(60);
  });

  it("steps no further than 0 or 1000 ms", async () => {
    const { bridge, user } = await renderWithBassSound(bridgeKeepingTheBassAsSent(withTheBass(band, { glideMs: 1000 })));

    await user.click(bassGlide());
    await user.keyboard("{ArrowUp}");

    expect(bridge.commands).toEqual([]);
  });

  it("refuses a time outside 0 to 1000 ms, saying the range, and sends nothing", async () => {
    const { bridge, user } = await renderWithBassSound();

    await user.clear(bassGlide());
    await user.type(bassGlide(), "1500{Enter}");

    expect(bridge.commands).toEqual([]);
    expect(within(soundWindowOf("Bass")).getByRole("alert").textContent).toContain("0 to 1000 ms");
    expect(bassGlide().value).toBe("50");
  });

  it("is in no window of a sound that plays chords, and a drum kit or an audio track has no such window", async () => {
    const { user } = await renderApp();

    await openSoundOf(user, "Synth");

    expect(soundWindowOf("Synth")).toBeTruthy();
    expect(glide("Synth")).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /^Drums: edit sound/ })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /^Vocals: edit sound/ })).toBeNull();
  });

  it("is in a sub bass sound's window, which plays one note at a time too", async () => {
    const { user } = await renderApp(bridgeKeepingTheBassAsSent({ ...band, tracks: [...band.tracks, track(5, "Boom", { sound: "sub-bass" })] }));

    await openSoundOf(user, "Boom");

    expect(glide("Boom")?.value).toBe("50");
  });

  it("goes when the bass is switched to the synth, and comes back with the time it kept", async () => {
    const { user } = await renderWithBassSound(bridgeKeepingTheBassAsSent(withTheBass(band, { glideMs: 120 })));
    const sound = () => within(trackList()).getByRole("combobox", { name: "Bass: change sound" });

    await user.selectOptions(sound(), "synth");
    await waitFor(() => expect(glide("Bass")).toBeNull());
    await user.selectOptions(sound(), "bass");

    await bassGlideShows(120);
  });
});

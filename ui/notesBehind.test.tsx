// Seam: the switches that turn the other tracks' notes on and off behind the
// track being edited, through the UI.
//
// The bridge is faked at the IPC boundary. A canvas cannot be read in tests,
// so the roll says how many notes it was given to draw behind in an
// attribute, and the rule itself is tested in tracks.test.tsx.

import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { high, low, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100 };
/** Two notes on the synth track, one on the bass. */
const twoTracks: ProjectView = {
  ...project,
  tracks: [
    { id: SYNTH, name: "Synth" },
    { id: BASS, name: "Bass" },
  ],
  notes: [low, high, bassNote],
};

async function renderApp(open: ProjectView = twoTracks) {
  const bridge = createFakeBridge(open);
  render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
/** How many notes of other tracks the roll was given to draw behind. */
const drawnBehind = () => Number(screen.getByLabelText("Piano roll").getAttribute("data-notes-behind"));
const allSwitch = () => within(trackList()).getByRole("button", { name: "Show other tracks" });
/** "On others": this track's notes are drawn behind the other tracks. */
const seenSwitch = (track: string) => within(trackList()).getByRole("button", { name: `${track}: on others` });
/** "Others here": the other tracks' notes are drawn behind this one. */
const seesSwitch = (track: string) => within(trackList()).getByRole("button", { name: `${track}: others here` });
const isOn = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
const showTrackNamed = (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(trackList()).getByRole("button", { name }));

describe("the other tracks' notes", () => {
  it("are all drawn behind to begin with, and every switch is on", async () => {
    await renderApp();

    // The synth is showing: the bass's one note is behind it.
    expect(drawnBehind()).toBe(1);
    expect(isOn(allSwitch())).toBe(true);
    for (const track of ["Synth", "Bass"]) {
      expect(isOn(seenSwitch(track))).toBe(true);
      expect(isOn(seesSwitch(track))).toBe(true);
    }
  });

  it("all go with the switch for all tracks, and come back with it", async () => {
    const { user } = await renderApp();

    await user.click(allSwitch());
    expect(isOn(allSwitch())).toBe(false);
    expect(drawnBehind()).toBe(0);
    await showTrackNamed(user, "Bass");
    expect(drawnBehind()).toBe(0);

    await user.click(allSwitch());
    expect(drawnBehind()).toBe(2);
  });
});

describe("a track that is not to be seen from the others", () => {
  it("has its notes drawn nowhere but on itself", async () => {
    const { user } = await renderApp();

    await user.click(seenSwitch("Bass"));

    expect(isOn(seenSwitch("Bass"))).toBe(false);
    // With the synth showing, the bass's note is no longer behind it.
    expect(drawnBehind()).toBe(0);
    // The bass itself still sees the synth's two.
    await showTrackNamed(user, "Bass");
    expect(drawnBehind()).toBe(2);
  });
});

describe("a track that is not to see the others", () => {
  it("has no other track's notes drawn behind it, and is still seen from them", async () => {
    const { user } = await renderApp();

    await user.click(seesSwitch("Bass"));

    expect(isOn(seesSwitch("Bass"))).toBe(false);
    expect(drawnBehind()).toBe(1);
    await showTrackNamed(user, "Bass");
    expect(drawnBehind()).toBe(0);
  });
});

describe("a track in the list", () => {
  it("is an item of a list, with its name first and its two switches under it as a group of their own", async () => {
    await renderApp();

    const items = within(trackList()).getAllByRole("listitem");
    expect(items).toHaveLength(2);
    const bass = items[1];
    // The name has the block's first line to itself, so a long one can be read.
    const nameLine = bass.firstElementChild;
    expect(nameLine?.textContent).toBe("Bass");
    expect(nameLine?.className).toContain("track");
    const switches = within(bass).getByRole("group", { name: "Bass: other tracks\u2019 notes" });
    expect(within(switches).getAllByRole("button").map((each) => each.textContent)).toEqual(["On others", "Others here"]);
    // The switches, and the track's small tools, are on the line under the name.
    expect(nameLine?.contains(switches)).toBe(false);
    expect(switches.parentElement?.previousElementSibling).toBe(nameLine);
    expect(within(switches.parentElement as HTMLElement).getByRole("button", { name: "Rename Bass" })).toBeTruthy();
  });

  it("has its name and its tools, and no switches, in a project with one track", async () => {
    await renderApp(project);

    const [only] = within(trackList()).getAllByRole("listitem");
    expect(only.firstElementChild?.textContent).toBe("Synth");
    expect(within(only).queryByRole("group")).toBeNull();
    expect(within(only).getByRole("button", { name: "Rename Synth" })).toBeTruthy();
  });
});

describe("the switches", () => {
  it("say what they do in their own words, which are also their names", async () => {
    await renderApp();

    expect(allSwitch().textContent).toBe("Show other tracks");
    expect(seenSwitch("Bass").textContent).toBe("On others");
    expect(seesSwitch("Bass").textContent).toBe("Others here");
  });

  it("are not offered in a project with one track, where there are no other tracks", async () => {
    await renderApp(project);

    expect(within(trackList()).queryByRole("button", { name: "Show other tracks" })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /on others$/ })).toBeNull();
  });

  it("show that a track's own switches are overruled while the one for all tracks is off", async () => {
    const { user } = await renderApp();

    await user.click(allSwitch());

    for (const each of [seenSwitch("Bass"), seesSwitch("Bass")]) {
      expect(each.className).toContain("is-overruled");
      expect(each.title).toMatch(/Show other tracks/);
    }
    await user.click(allSwitch());
    expect(seenSwitch("Bass").className).not.toContain("is-overruled");
  });

  it("can be worked from the keyboard: Space flips one without starting playback, and the keyboard stays on it", async () => {
    const { bridge } = await renderApp();
    const bassSees = seesSwitch("Bass");
    bassSees.focus();

    await pressKey(" ", { code: "Space" }, bassSees);

    expect(isOn(seesSwitch("Bass"))).toBe(false);
    expect(bridge.toggleCalls).toBe(0);
    expect(document.activeElement).toBe(seesSwitch("Bass"));
  });

  it("keep each track's setting while the switch for all tracks is off", async () => {
    const { user } = await renderApp();
    await user.click(seenSwitch("Bass"));

    await user.click(allSwitch());
    await user.click(allSwitch());

    expect(isOn(seenSwitch("Bass"))).toBe(false);
    expect(drawnBehind()).toBe(0);
  });

  it("do not change which track is showing, or edit anything", async () => {
    const { bridge, user } = await renderApp();

    await user.click(seenSwitch("Bass"));
    await user.click(seesSwitch("Bass"));
    await user.click(allSwitch());

    expect(within(trackList()).getByRole("button", { current: true }).textContent).toBe("Synth");
    expect(bridge.commands).toEqual([]);
    expect(bridge.addTrackCalls).toBe(0);
  });

  it("give the keyboard back, so the app's keys work straight after", async () => {
    const { bridge, user } = await renderApp();

    await user.click(seesSwitch("Synth"));
    await pressKey("a", { metaKey: true }, document.activeElement ?? undefined);
    await pressKey("Delete", {}, document.activeElement ?? undefined);

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low), ref(high)] }]);
  });

  it("start again, all on, when another project is opened", async () => {
    const { bridge, user } = await renderApp();
    await user.click(allSwitch());
    await user.click(seenSwitch("Bass"));
    bridge.pickedInOpenPanel = { project: twoTracks, name: "Other" };

    await pressKey("o", { metaKey: true });
    await act(async () => {});

    expect(isOn(allSwitch())).toBe(true);
    expect(isOn(seenSwitch("Bass"))).toBe(true);
    expect(drawnBehind()).toBe(1);
  });
});

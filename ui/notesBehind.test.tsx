import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { high, low, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100 };
const SYNTH_NOTES = [low, high];
const BASS_NOTES = [bassNote];
const twoSynthNotesAndOneBassNote: ProjectView = {
  ...project,
  tracks: [
    track(SYNTH, "Synth"),
    track(BASS, "Bass"),
  ],
  notes: [...SYNTH_NOTES, ...BASS_NOTES],
};

async function renderApp(open: ProjectView = twoSynthNotesAndOneBassNote) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const isOutermostItem = (item: HTMLElement) => item.parentElement?.closest("li") === null;
const trackRows = () => within(trackList()).getAllByRole("listitem").filter(isOutermostItem);
const headOf = (line: Element | null | undefined) => Array.from(line?.children ?? [], (child) => child.getAttribute("aria-label") ?? child.textContent);
const otherTracksNotesGivenToDrawBehind = () => Number(screen.getByLabelText("Piano roll").getAttribute("data-notes-behind"));
const allSwitch = () => within(trackList()).getByRole("button", { name: "Show other tracks" });
const onOthersSwitch = (track: string) => within(trackList()).getByRole("button", { name: `${track}: on others` });
const othersHereSwitch = (track: string) => within(trackList()).getByRole("button", { name: `${track}: others here` });
const isOn = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
const showTrackNamed = (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(trackList()).getByRole("button", { name }));

describe("the other tracks' notes", () => {
  it("are all drawn behind to begin with, and every switch is on", async () => {
    await renderApp();

    expect(otherTracksNotesGivenToDrawBehind()).toBe(BASS_NOTES.length);
    expect(isOn(allSwitch())).toBe(true);
    for (const track of ["Synth", "Bass"]) {
      expect(isOn(onOthersSwitch(track))).toBe(true);
      expect(isOn(othersHereSwitch(track))).toBe(true);
    }
  });

  it("all go with the switch for all tracks, and come back with it", async () => {
    const { user } = await renderApp();

    await user.click(allSwitch());
    await waitFor(() => expect(isOn(allSwitch())).toBe(false));
    expect(otherTracksNotesGivenToDrawBehind()).toBe(0);
    await showTrackNamed(user, "Bass");
    expect(otherTracksNotesGivenToDrawBehind()).toBe(0);

    await user.click(allSwitch());
    await waitFor(() => expect(otherTracksNotesGivenToDrawBehind()).toBe(SYNTH_NOTES.length));
  });
});

describe("a track that is not to be seen from the others", () => {
  it("has its notes drawn nowhere but on itself", async () => {
    const { user } = await renderApp();

    await user.click(onOthersSwitch("Bass"));

    await waitFor(() => expect(isOn(onOthersSwitch("Bass"))).toBe(false));
    expect(otherTracksNotesGivenToDrawBehind()).toBe(0);
    await showTrackNamed(user, "Bass");
    expect(otherTracksNotesGivenToDrawBehind()).toBe(SYNTH_NOTES.length);
  });
});

describe("a track that is not to see the others", () => {
  it("has no other track's notes drawn behind it, and is still seen from them", async () => {
    const { user } = await renderApp();

    await user.click(othersHereSwitch("Bass"));

    await waitFor(() => expect(isOn(othersHereSwitch("Bass"))).toBe(false));
    expect(otherTracksNotesGivenToDrawBehind()).toBe(BASS_NOTES.length);
    await showTrackNamed(user, "Bass");
    expect(otherTracksNotesGivenToDrawBehind()).toBe(0);
  });
});

describe("a track in the list", () => {
  it("is an item of a list, with its fold arrow, name, M and S first, its sound, Change and Effects under it, its clips strip when shown, and its two switches as a group of their own", async () => {
    await renderApp({ ...twoSynthNotesAndOneBassNote, clipsShown: true });

    const items = trackRows();
    expect(items).toHaveLength(2);
    const bass = items[1];
    const nameLine = bass.firstElementChild;
    expect(headOf(nameLine)).toEqual(["Bass: all controls", "Bass", "Bass: mute", "Bass: solo"]);
    expect(nameLine?.children[1]?.className).toContain("track");
    expect(within(nameLine as HTMLElement).queryByRole("combobox")).toBeNull();
    const switches = within(bass).getByRole("group", { name: "Bass: other tracks\u2019 notes" });
    expect(within(switches).getAllByRole("button").map((each) => each.getAttribute("aria-label"))).toEqual(["Bass: on others", "Bass: others here"]);
    expect(nameLine?.contains(switches)).toBe(false);
    const clipsOverview = within(bass).getByRole("list", { name: "Bass: clips" });
    const mix = within(bass).getByRole("group", { name: "Bass: mix" });
    const soundLine = within(bass).getByRole("combobox", { name: "Bass: add an effect" }).parentElement;
    expect(within(soundLine as HTMLElement).getByRole("combobox", { name: "Bass: change sound" })).toBeTruthy();
    expect(soundLine?.previousElementSibling).toBe(nameLine);
    expect(clipsOverview.previousElementSibling).toBe(soundLine);
    expect(mix.previousElementSibling).toBe(clipsOverview);
    expect(switches.parentElement?.previousElementSibling).toBe(mix);
    expect(within(switches.parentElement as HTMLElement).getByRole("button", { name: "Delete Bass" })).toBeTruthy();
  });

  it("has its fold arrow, its name, M, S and its tools, and no switches, in a project with one track", async () => {
    await renderApp(project);

    const [only] = trackRows();
    expect(headOf(only.firstElementChild)).toEqual(["Synth: all controls", "Synth", "Synth: mute", "Synth: solo"]);
    expect(within(only).queryByRole("group", { name: /other tracks/ })).toBeNull();
    expect(within(only).getByRole("button", { name: "Duplicate Synth" })).toBeTruthy();
  });
});

describe("the switches", () => {
  it("say what they do in their own words: the switch for all tracks in its text, each track's two as small icons named for screen readers", async () => {
    await renderApp();

    expect(allSwitch().textContent).toBe("Show other tracks");
    for (const each of [onOthersSwitch("Bass"), othersHereSwitch("Bass")]) {
      expect(each.textContent).toBe("");
      expect(each.querySelector("svg")).not.toBeNull();
      expect(each.className).toContain("track-icon-switch");
    }
    expect(onOthersSwitch("Bass").title).toMatch(/^Bass\u2019s notes are/);
    expect(othersHereSwitch("Bass").title).toMatch(/notes are drawn behind Bass|notes is drawn behind Bass/);
  });

  it("are not offered in a project with one track, where there are no other tracks", async () => {
    await renderApp(project);

    expect(within(trackList()).queryByRole("button", { name: "Show other tracks" })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /on others$/ })).toBeNull();
  });

  it("show that a track's own switches are overruled while the one for all tracks is off", async () => {
    const { user } = await renderApp();

    await user.click(allSwitch());

    for (const each of [onOthersSwitch("Bass"), othersHereSwitch("Bass")]) {
      await waitFor(() => expect(each.className).toContain("is-overruled"));
      expect(each.title).toMatch(/Show other tracks/);
    }
    await user.click(allSwitch());
    await waitFor(() => expect(onOthersSwitch("Bass").className).not.toContain("is-overruled"));
  });

  it("can be worked from the keyboard: Space flips one without starting playback, and the keyboard stays on it", async () => {
    const { bridge } = await renderApp();
    const bassOthersHere = othersHereSwitch("Bass");
    bassOthersHere.focus();

    await pressKey(" ", { code: "Space" }, bassOthersHere);

    expect(isOn(othersHereSwitch("Bass"))).toBe(false);
    expect(bridge.toggleCalls).toBe(0);
    expect(document.activeElement).toBe(othersHereSwitch("Bass"));
  });

  it("keep each track's setting while the switch for all tracks is off", async () => {
    const { user } = await renderApp();
    await user.click(onOthersSwitch("Bass"));
    await waitFor(() => expect(isOn(onOthersSwitch("Bass"))).toBe(false));

    await user.click(allSwitch());
    await waitFor(() => expect(isOn(allSwitch())).toBe(false));
    await user.click(allSwitch());

    await waitFor(() => expect(isOn(allSwitch())).toBe(true));
    expect(isOn(onOthersSwitch("Bass"))).toBe(false);
    expect(otherTracksNotesGivenToDrawBehind()).toBe(0);
  });

  it("do not change which track is showing, or edit anything", async () => {
    const { bridge, user } = await renderApp();

    await user.click(onOthersSwitch("Bass"));
    await user.click(othersHereSwitch("Bass"));
    await user.click(allSwitch());

    expect(within(trackList()).getByRole("button", { current: true }).textContent).toBe("Synth");
    expect(bridge.commands).toEqual([]);
    expect(bridge.addTrackCalls).toBe(0);
  });

  it("give the keyboard back, so the app's keys work straight after", async () => {
    const { bridge, user } = await renderApp();

    await user.click(othersHereSwitch("Synth"));
    await pressKey("a", { metaKey: true }, document.activeElement ?? undefined);
    await pressKey("Delete", {}, document.activeElement ?? undefined);

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low), ref(high)] }]);
  });
});

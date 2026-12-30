import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { high, low, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { queryTrackHeadSwitch, queryTrackMenuItem, trackHeadSwitch, trackMenuItem, trackMenuOf } from "./testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100, lyric: "" };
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
const onOthersSwitch = (track: string) => trackHeadSwitch(track, "On others");
const othersHereSwitch = (track: string) => trackHeadSwitch(track, "Others here");
const isOn = (button: HTMLElement) => (button.getAttribute("aria-pressed") ?? button.getAttribute("aria-checked")) === "true";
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
  it("is an item of a list, with its fold arrow, then its name, M, S and Keep AI Out, its sound, Change and Effects under it, then its mix", async () => {
    await renderApp({ ...twoSynthNotesAndOneBassNote, clipsShown: true });

    const items = trackRows();
    expect(items).toHaveLength(2);
    const bass = items[1];
    const fold = bass.firstElementChild;
    expect(fold?.getAttribute("aria-label")).toBe("Bass: all controls");
    const nameLine = fold?.nextElementSibling;
    expect(headOf(nameLine)).toEqual(["Bass", "Bass: mute", "Bass: solo", "Bass: keep AI out"]);
    expect(nameLine?.children[0]?.className).toContain("track");
    expect(within(nameLine as HTMLElement).queryByRole("combobox")).toBeNull();
    const mix = within(bass).getByRole("group", { name: "Bass: mix" });
    const soundLine = within(bass).getByRole("combobox", { name: "Bass: add an effect" }).parentElement;
    expect(within(soundLine as HTMLElement).getByRole("combobox", { name: "Bass: change sound" })).toBeTruthy();
    expect(soundLine?.previousElementSibling).toBe(nameLine);
    expect(mix.previousElementSibling).toBe(soundLine);
    const knobs = mix.nextElementSibling;
    expect(knobs?.className).toBe("track-tools");
    const behind = within(bass).getByRole("group", { name: "Bass: other tracks\u2019 notes" });
    expect(behind.previousElementSibling).toBe(knobs);
    expect(behind.nextElementSibling).toBeNull();
  });

  it("has its fold arrow, its name, M, S and Keep AI Out, and no notes-behind switches on its head or in its menu, in a project with one track", async () => {
    await renderApp(project);

    const [only] = trackRows();
    expect(headOf(only.firstElementChild?.nextElementSibling)).toEqual(["Synth", "Synth: mute", "Synth: solo", "Synth: keep AI out"]);
    expect(within(only).queryByRole("group", { name: /other tracks/ })).toBeNull();
    expect(queryTrackMenuItem("Synth", "On others")).toBeNull();
    expect(trackMenuItem("Synth", "Duplicate")).toBeTruthy();
  });
});

describe("the switches", () => {
  it("say what they do in their own words: the switch for all tracks on the list, each track's two under Notes on its head, and in full in its menu", async () => {
    await renderApp();

    expect(allSwitch().textContent).toBe("Show other tracks");
    const behind = within(trackRows()[1]).getByRole("group", { name: "Bass: other tracks\u2019 notes" });
    expect(behind.firstElementChild?.textContent).toBe("Notes");
    expect(onOthersSwitch("Bass").textContent).toBe("On others");
    expect(othersHereSwitch("Bass").textContent).toBe("Others here");
    expect(onOthersSwitch("Bass").title).toBe("Bass\u2019s notes are drawn behind the other tracks. Click to keep them to this track.");
    expect(othersHereSwitch("Bass").title).toBe("The other tracks\u2019 notes are drawn behind Bass. Click to edit it on its own.");
    expect(trackMenuItem("Bass", "On others").textContent).toBe("\u2713Show this track\u2019s notes on other tracks");
    expect(trackMenuItem("Bass", "Others here").textContent).toBe("\u2713Show other tracks\u2019 notes here");
  });

  it("are not offered in a project with one track, where there are no other tracks", async () => {
    await renderApp(project);

    expect(within(trackList()).queryByRole("button", { name: "Show other tracks" })).toBeNull();
    expect(queryTrackHeadSwitch("Synth", "On others")).toBeNull();
    expect(queryTrackMenuItem("Synth", "On others")).toBeNull();
  });

  it("show that a track's own switches are overruled while the one for all tracks is off", async () => {
    const { user } = await renderApp();

    await user.click(allSwitch());

    await waitFor(() => expect(isOn(allSwitch())).toBe(false));
    for (const each of [onOthersSwitch("Bass"), othersHereSwitch("Bass")]) {
      expect(each.className).toContain("is-overruled");
      expect(isOn(each)).toBe(true);
      expect(each.title).toContain("(No effect while \u201cShow other tracks\u201d is off.)");
    }
    for (const each of [trackMenuItem("Bass", "On others"), trackMenuItem("Bass", "Others here")]) {
      expect(each.className).toContain("is-overruled");
      expect(each.textContent).toContain("No effect while \u201cShow other tracks\u201d is off.");
    }
    await user.click(allSwitch());
    await waitFor(() => expect(isOn(allSwitch())).toBe(true));
    expect(onOthersSwitch("Bass").className).not.toContain("is-overruled");
  });

  it("can be worked from the keyboard: Shift-F10 opens the menu, Space starts no playback, Enter flips one, and the keyboard goes back to the name", async () => {
    const { bridge, user } = await renderApp();
    const bassName = within(trackList()).getByRole("button", { name: "Bass" });
    bassName.focus();

    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Show other tracks\u2019 notes here");
    await pressKey(" ", { code: "Space" }, document.activeElement ?? undefined);
    expect(bridge.toggleCalls).toBe(0);
    await user.keyboard("{Enter}");

    expect(trackMenuOf("Bass")).toBeNull();
    expect(document.activeElement).toBe(bassName);
    await waitFor(() => expect(isOn(othersHereSwitch("Bass"))).toBe(false));
  });

  it("on the head flip with Space, starting no playback", async () => {
    const { bridge } = await renderApp();
    const onOthers = onOthersSwitch("Bass");
    onOthers.focus();

    await pressKey(" ", { code: "Space" }, onOthers);

    expect(bridge.toggleCalls).toBe(0);
    await waitFor(() => expect(isOn(onOthersSwitch("Bass"))).toBe(false));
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

describe("a delete the core refuses", () => {
  it("says why in the notice line", async () => {
    const { bridge } = await renderApp();
    await pressKey("a", { metaKey: true });
    bridge.respond = () => {
      throw "no note 4 in clip 2";
    };

    await pressKey("Delete");

    expect((await screen.findByRole("alert")).textContent).toBe("Could not delete the notes: no note 4 in clip 2");
  });
});

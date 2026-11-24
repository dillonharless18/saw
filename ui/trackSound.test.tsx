// Seam: a track's sound, through the UI: the menu on each track's row that
// shows and changes it, the menu that adds a track with any sound, and
// where the roll opens on a bass.
//
// The bridge is faked at the IPC boundary. jsdom lays nothing out, so the
// roll is given a fixed size: 480 px tall, which a pitched track's 24 rows
// share at 20 px each.

import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { createFakeBridge, PADS, SOUNDS, track } from "./testing/fakeBridge";
import { click, GUTTER, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { showTrack } from "./tracks";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const DRUMS = 3;
const [SYNTH_SOUND, BASS_SOUND] = SOUNDS;
/** A pitch inside the bass's rows, and one a little below the notes of the fixture's synth. */
const LOW_E = 40;
const LOW_F_SHARP = 30;
/** The top and bottom of the 24 rows, a little way along. */
const onTopRow = { clientX: GUTTER + 200, clientY: 10 };
const onBottomRow = { clientX: GUTTER + 200, clientY: 470 };
/** How far beyond its notes a track's rows reach, as the roll fits them. */
const MARGIN = 2;

/** A synth with the fixture's two notes, an empty bass and an empty kit. */
const three: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" }), track(DRUMS, "Drums", { sound: "drums" })],
};

async function renderApp(open: ProjectView = three) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  render(<App bridge={bridge} createProvider={() => provider} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, canvas, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const menu = (name: string) => within(trackList()).getByRole("combobox", { name }) as HTMLSelectElement;
const offered = (name: string) => [...menu(name).options].filter((option) => !option.hidden).map((option) => option.text);
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
/** The pitch a click at `point` added a note on. */
async function pitchAt(canvas: HTMLElement, bridge: ReturnType<typeof createFakeBridge>, point: object) {
  await click(canvas, point);
  const command = bridge.commands.at(-1);
  return command?.type === "addNote" ? command.pitch : null;
}

describe("a track's sound menu", () => {
  it("shows each track's sound and offers every sound the core lists", async () => {
    await renderApp();

    expect(menu("Synth: sound").value).toBe("synth");
    expect(menu("Bass: sound").value).toBe("bass");
    expect(menu("Drums: sound").value).toBe("drums");
    expect(offered("Synth: sound")).toEqual(SOUNDS.map((sound) => sound.name));
  });

  it("asks the core to change the sound, and shows what comes back", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({
      project: { ...three, tracks: [track(SYNTH, "Synth", { sound: "bass" }), ...three.tracks.slice(1)], doneSteps: [1] },
      notes: [],
    });

    await user.selectOptions(menu("Synth: sound"), "bass");

    expect(bridge.commands).toEqual([{ type: "setTrackSound", trackId: SYNTH, sound: "bass" }]);
    expect(menu("Synth: sound").value).toBe("bass");
    expect(showing()).toBe("Synth");
  });

  it("gives the keyboard back after a choice, so the app's keys work straight after", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(menu("Synth: sound"), "bass");
    expect(document.activeElement).not.toBe(menu("Synth: sound"));
    await pressKey("z", { metaKey: true });

    expect(bridge.undoCalls).toBe(1);
  });

  it("says why and keeps the sound if the core refuses", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw "its notes would mean something else";
    };

    await user.selectOptions(menu("Synth: sound"), "drums");

    expect(screen.getByRole("alert").textContent).toBe("Could not change the sound: its notes would mean something else");
    expect(menu("Synth: sound").value).toBe("synth");
  });
});

describe("the menu that adds a track", () => {
  it("offers every sound, asks the core for the one chosen, shows the new track and is ready again", async () => {
    const { bridge, user } = await renderApp(project);
    expect(offered("Add track")).toEqual(SOUNDS.map((sound) => sound.name));

    await user.selectOptions(menu("Add track"), "bass");

    expect(bridge.addTrackSounds).toEqual(["bass"]);
    expect(showing()).toBe("Bass");
    expect(menu("Add track").selectedOptions[0].text).toBe("Add track…");
    expect(document.activeElement).not.toBe(menu("Add track"));
  });

  it("adds a track with a sound whose name is two words", async () => {
    const { bridge, user } = await renderApp(project);

    await user.selectOptions(menu("Add track"), "Electric piano");

    expect(bridge.addTrackSounds).toEqual(["epiano"]);
    expect(showing()).toBe("Electric piano");
    expect(menu("Electric piano: sound").value).toBe("epiano");
  });

  it("adds a drum track or a synth track the same way", async () => {
    const { bridge, user } = await renderApp(project);

    await user.selectOptions(menu("Add track"), "drums");
    await user.selectOptions(menu("Add track"), "synth");

    expect(bridge.addTrackSounds).toEqual(["drums", "synth"]);
  });
});

describe("the rows of a bass track", () => {
  it("opens an empty bass track on the bass's two low octaves", async () => {
    const { bridge, canvas, user } = await renderApp();

    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    expect(await pitchAt(canvas, bridge, onTopRow)).toBe(BASS_SOUND.highPitch);
    expect(await pitchAt(canvas, bridge, onBottomRow)).toBe(BASS_SOUND.lowPitch);
  });

  it("fits a bass track's own notes when it has some, not the rows of the track shown before", async () => {
    const lowNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: LOW_F_SHARP, startTick: 0, durationTicks: 960, velocity: 100 };
    const { bridge, canvas, user } = await renderApp({ ...three, notes: [...three.notes, lowNote] });

    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    expect(await pitchAt(canvas, bridge, onBottomRow)).toBeLessThanOrEqual(lowNote.pitch - MARGIN);
    expect(await pitchAt(canvas, bridge, onTopRow)).toBeLessThan(project.notes[0].pitch);
  });

  it("goes back to the synth's rows when the synth is shown again", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));

    await user.click(within(trackList()).getByRole("button", { name: "Synth" }));

    expect(await pitchAt(canvas, bridge, onTopRow)).toBe(SYNTH_SOUND.highPitch);
  });

  it("moves an empty track's rows to its new sound's when the sound is changed", async () => {
    const empty = { ...project, notes: [] };
    const { bridge, canvas, user } = await renderApp(empty);
    bridge.respond = (command) =>
      command.type === "setTrackSound"
        ? { project: { ...empty, tracks: [track(SYNTH, "Synth", { sound: "bass" })], doneSteps: [1] }, notes: [] }
        : { project: empty, notes: [] };

    await user.selectOptions(menu("Synth: sound"), "bass");

    expect(await pitchAt(canvas, bridge, onTopRow)).toBe(BASS_SOUND.highPitch);
  });
});

describe("other tracks' notes behind a track", () => {
  const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: LOW_E, startTick: 0, durationTicks: 960, velocity: 100 };
  const hit: NoteView = { clipId: 3, noteId: 1, trackId: DRUMS, pitch: PADS[0].pitch, startTick: 0, durationTicks: 240, velocity: 100 };
  const all = { ...three, notes: [...three.notes, bassNote, hit] };

  it("draws a bass's notes behind a synth and a synth's behind a bass: both are pitches", () => {
    expect(showTrack(all, SYNTH).behind).toEqual([bassNote]);
    expect(showTrack(all, BASS).behind).toEqual(three.notes);
  });

  it("draws neither behind a kit, nor a kit's hits behind them", () => {
    expect(showTrack(all, DRUMS).behind).toEqual([]);
  });

  it("gives a kit its pads and every track where its sound sits", () => {
    expect(showTrack(all, DRUMS).pads).toEqual(PADS);
    expect(showTrack(all, BASS).pads).toBeNull();
    expect(showTrack(all, BASS).home).toEqual({ lowPitch: BASS_SOUND.lowPitch, highPitch: BASS_SOUND.highPitch });
  });
});

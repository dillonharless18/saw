// Seam: a drum track, through the UI: adding one, its pad rows in the roll,
// the arrow keys there, and what does not apply to it (an octave, the key's markers).
//
// The bridge is faked at the IPC boundary. jsdom lays nothing out, so the
// roll is given a fixed size: 480 px tall, which a drum track's eight pad
// rows share at 60 px each, the open hat at the top and the kick at the foot.

import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { rollRows } from "./pianoRoll/geometry";
import { noteText } from "./pianoRoll/noteText";
import { PAD_GUTTER } from "./pianoRoll/PianoRoll";
import { createFakeBridge, PADS, track } from "./testing/fakeBridge";
import { click, GRID_STEP, low, onLow, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { showTrack } from "./tracks";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const DRUMS = 2;
const KICK = PADS[0].pitch;
const OPEN_HAT = PADS[7].pitch;
/** How tall each of the eight pad rows is at the fixed roll size. */
const PAD_ROW = 60;
/** A kick on the first beat of the drum track. */
const kick: NoteView = { clipId: 2, noteId: 1, trackId: DRUMS, pitch: KICK, startTick: 0, durationTicks: GRID_STEP, velocity: 100 };
/** Where `kick` is on screen when the drum track is showing: at the start of the bottom row. */
const onKick = { clientX: PAD_GUTTER + 5, clientY: 7.5 * PAD_ROW };
/** Select the hit at `at`: on a drum track a plain click would take it away, so it is with Shift. */
const select = (canvas: HTMLElement, at: object) => click(canvas, at, { shiftKey: true });
/** An empty place a little way along the row of the pad `fromTop` rows down. */
const onRow = (fromTop: number) => ({ clientX: PAD_GUTTER + 200, clientY: (fromTop + 0.5) * PAD_ROW });

const withDrums: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" })],
  notes: [...project.notes, kick],
};

async function renderApp(open: ProjectView = withDrums) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  render(<App bridge={bridge} createProvider={() => provider} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, canvas, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const button = (name: string) => within(trackList()).getByRole("button", { name });
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;

describe("adding a track", () => {
  it("has a button for a synth track and one for drums, and each asks the core for its sound", async () => {
    const { bridge, user } = await renderApp(project);

    await user.click(button("Add drums"));
    expect(bridge.addTrackSounds).toEqual(["drums"]);
    expect(showing()).toBe("Drums");

    await user.click(button("Add track"));
    expect(bridge.addTrackSounds).toEqual(["drums", "synth"]);
  });
});

describe("a drum track in the roll", () => {
  it("has a row for each pad and no others: a click on a row adds a hit on that row's pad", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));

    await click(canvas, onRow(0));
    await click(canvas, onRow(7));
    await click(canvas, onRow(2));

    expect(bridge.commands.map((command) => command.type === "addNote" && [command.trackId, command.pitch])).toEqual([
      [DRUMS, OPEN_HAT],
      [DRUMS, KICK],
      [DRUMS, PADS[5].pitch],
    ]);
  });

  it("keeps its eight rows however many hits it has, even none", async () => {
    const { bridge, canvas, user } = await renderApp({ ...withDrums, notes: project.notes });
    await user.click(button("Drums"));

    await click(canvas, onRow(7));

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote", pitch: KICK })]);
  });

  it("goes back to piano rows when a synth track is shown again", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await user.click(button("Synth"));

    // The top row of the fixture's piano rows: pitch 71.
    await click(canvas, { clientX: 44 + 200, clientY: 10 });

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote", trackId: SYNTH, pitch: 71 })]);
  });

  it("moves a hit to the next pad with Up and Down, as a synth's note moves a semitone", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await select(canvas, onKick);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await pressKey("ArrowUp");
    await pressKey("ArrowDown");

    expect(bridge.commands).toEqual([
      { type: "moveNotes", notes: [ref(kick)], deltaTicks: 0, deltaPitch: 1 },
      { type: "moveNotes", notes: [ref(kick)], deltaTicks: 0, deltaPitch: -1 },
    ]);
  });

  it("keeps the hit selected, and says nothing, when the core refuses a move off the top pad", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await select(canvas, onKick);
    bridge.respond = () => {
      throw "the note would be on a drum track, which takes only hits on its pads";
    };

    await pressKey("ArrowUp");

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("still makes a hit louder with Option and Up", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await select(canvas, onKick);

    await pressKey("ArrowUp", { altKey: true });

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "setVelocities" })]);
  });

  it("does nothing with Shift and Up or Down: an octave away is never a pad", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await select(canvas, onKick);

    const up = await pressKey("ArrowUp", { shiftKey: true });
    await pressKey("ArrowDown", { shiftKey: true });

    expect(bridge.commands).toEqual([]);
    // The key is still the roll's: the page does not scroll with it.
    expect(up.defaultPrevented).toBe(true);
  });

  it("still moves a hit in time with Left and Right", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(button("Drums"));
    await select(canvas, onKick);

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(kick)], deltaTicks: GRID_STEP, deltaPitch: 0 }]);
  });

  it("moves a synth's note a semitone with Up, as ever", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("ArrowUp");

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(low)], deltaTicks: 0, deltaPitch: 1 }]);
  });

  it("names the pad of a selected hit, where a synth's note is named by its pitch", async () => {
    const { canvas, user } = await renderApp();
    await user.click(button("Drums"));

    await select(canvas, onKick);

    expect(screen.getByRole("status", { name: "Selected notes" }).textContent).toBe("kick · 1.1.000 · 1/16");
  });
});

describe("the rows of the roll", () => {
  const range = { lowPitch: 48, highPitch: 71 };
  const cMinor = { root: 0, pitchClasses: [0, 2, 3, 5, 7, 8, 10] };

  it("are the kit's pads on a drum track, each with its name, the kick at the foot", () => {
    const rows = rollRows(range, cMinor, PADS);

    expect(rows.map((row) => row.label)).toEqual([
      "open hat",
      "closed hat",
      "high tom",
      "mid tom",
      "low tom",
      "clap",
      "snare",
      "kick",
    ]);
    expect(rows.map((row) => row.pitch)).toEqual([...PADS].reverse().map((pad) => pad.pitch));
  });

  it("carry no piano keys and none of the key's markers on a drum track", () => {
    const rows = rollRows(range, cMinor, PADS);

    expect(rows.every((row) => row.band === "pad" && row.mark === "none")).toBe(true);
  });

  it("are the piano's keys on a synth track: named at each C, banded black and white, marked by the key", () => {
    const rows = rollRows(range, cMinor, null);

    expect(rows).toHaveLength(24);
    expect(rows.filter((row) => row.label !== null).map((row) => row.label)).toEqual(["C4", "C3"]);
    const row = (pitch: number) => rows.find((each) => each.pitch === pitch);
    expect(row(60)).toMatchObject({ band: "white", mark: "root" });
    expect(row(61)).toMatchObject({ band: "black", mark: "none" });
    expect(row(62)).toMatchObject({ band: "white", mark: "scale" });
  });
});

describe("a note's description", () => {
  it("names a hit by its pad", () => {
    expect(noteText(kick, project, PADS)).toBe("kick · 1.1.000 · 1/16");
    expect(noteText(low, project, null)).toBe("D3 · 1.1.000 · 1/4");
  });
});

describe("other tracks' notes behind a drum track", () => {
  const DRUMS_2 = 3;
  const snare: NoteView = { ...kick, clipId: 3, trackId: DRUMS_2, pitch: PADS[1].pitch };
  const twoKits: ProjectView = {
    ...withDrums,
    tracks: [...withDrums.tracks, track(DRUMS_2, "Drums 2", { sound: "drums" })],
    notes: [...withDrums.notes, snare],
  };

  it("are those of other drum tracks only: a synth's notes mean nothing on pad rows", () => {
    expect(showTrack(twoKits, DRUMS).behind).toEqual([snare]);
  });

  it("and a kit's hits are not drawn behind a synth track", () => {
    expect(showTrack(twoKits, SYNTH).behind).toEqual([]);
    expect(showTrack(withDrums, DRUMS).behind).toEqual([]);
  });

  it("says which rows the showing track has: the pads for a kit, the piano's for a synth", () => {
    expect(showTrack(withDrums, DRUMS).pads).toEqual(PADS);
    expect(showTrack(withDrums, SYNTH).pads).toBeNull();
  });
});

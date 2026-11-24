// Seam: several tracks, through the UI: the track list, adding a track,
// which one is showing, and edits keeping to it.
//
// The bridge is faked at the IPC boundary; `respond`, `respondAddTrack` and
// `respondHistory` play the Rust core. The fixture's two notes are on track
// 1 ("Synth"); these tests add a track 2 ("Bass") with a note of its own.

import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView, TrackView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { click, GUTTER, high, low, onLow, openProposal, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";
import { changedTracks, showTrack } from "./tracks";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
/** A bass note in the middle of bar 1, on a row of its own. */
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100 };
/** Where `bassNote` is on screen when its track is showing or behind: x 44 + 192 to 288, row of pitch 60. */
const onBassNote = { clientX: GUTTER + 240, clientY: 230 };
const twoTracks: ProjectView = {
  ...project,
  tracks: [
    track(SYNTH, "Synth"),
    track(BASS, "Bass"),
  ],
  notes: [low, high, bassNote],
};

async function renderApp(open: ProjectView = twoTracks) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  render(<App bridge={bridge} createProvider={() => provider} />);
  const canvas = await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, canvas, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const row = (name: string) => within(trackList()).getByRole("button", { name });
/** The names in the list, in order: each track's own button, not the switches beside it. */
const trackNames = () => [...trackList().querySelectorAll("button.track")].map((button) => button.textContent);
/** Choose a synth from the menu that adds a track. */
const addSynth = (user: ReturnType<typeof userEvent.setup>) =>
  user.selectOptions(within(trackList()).getByRole("combobox", { name: "Add track" }), "synth");
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
const selected = () => screen.queryByText(/selected$/)?.textContent ?? null;

describe("the track list", () => {
  it("lists the tracks in order and marks the one showing: the first, to begin with", async () => {
    await renderApp();

    expect(trackNames()).toEqual(["Synth", "Bass"]);
    expect(within(trackList()).getByRole("combobox", { name: "Add track" })).toBeTruthy();
    expect(showing()).toBe("Synth");
  });

  it("shows another track when it is clicked, and drops the selection", async () => {
    const { canvas, user } = await renderApp();
    await click(canvas, onLow);
    expect(selected()).toBe("1 note selected");

    await user.click(row("Bass"));

    expect(showing()).toBe("Bass");
    expect(selected()).toBeNull();
  });

  it("gives the keyboard back, so the app's keys work straight after", async () => {
    const { bridge, user } = await renderApp();

    await user.click(row("Bass"));
    await user.keyboard("{Meta>}a{/Meta}{Delete}");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(bassNote)] }]);
  });
});

describe("adding a track", () => {
  it("asks the core for one and shows it", async () => {
    const { bridge, user } = await renderApp(project);

    await addSynth(user);

    expect(bridge.addTrackCalls).toBe(1);
    expect(showing()).toBe("Synth 2");
    expect(trackNames()).toEqual(["Synth", "Synth 2"]);
  });

  it("goes back to the first track when the add is undone", async () => {
    const { bridge, user } = await renderApp(project);
    await addSynth(user);
    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });

    await pressKey("z", { metaKey: true });

    expect(showing()).toBe("Synth");
  });

  it("says why if the core refuses", async () => {
    const { bridge, user } = await renderApp(project);
    bridge.respondAddTrack = () => {
      throw "the project is full";
    };

    await addSynth(user);

    expect(screen.getByRole("alert").textContent).toBe("Could not add a track: the project is full");
    expect(showing()).toBe("Synth");
  });
});

describe("editing with several tracks", () => {
  it("draws new notes on the track that is showing", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(row("Bass"));

    // An empty cell: x 250 is tick 2_500, snapped to 2_400; y 30 is the top row.
    await click(canvas, { clientX: GUTTER + 500, clientY: 30 });

    expect(bridge.commands).toHaveLength(1);
    expect(bridge.commands[0]).toMatchObject({ type: "addNote", trackId: BASS });
  });

  it("selects all of the showing track's notes, and none of another's", async () => {
    const { bridge, user } = await renderApp();

    await pressKey("a", { metaKey: true });
    expect(selected()).toBe("2 notes selected");

    await user.click(row("Bass"));
    await pressKey("a", { metaKey: true });
    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(bassNote)] }]);
  });

  it("does not select or move a note of a track that is only showing behind", async () => {
    const { bridge, canvas } = await renderApp();

    // Where the bass note is drawn faintly, with the synth track showing: a new synth note goes there.
    await click(canvas, onBassNote);

    expect(bridge.commands).toHaveLength(1);
    expect(bridge.commands[0]).toMatchObject({ type: "addNote", trackId: SYNTH });
  });

  it("selects the same note once its track is showing", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(row("Bass"));

    await click(canvas, onBassNote);

    expect(bridge.commands).toEqual([]);
    expect(selected()).toBe("1 note selected");
  });

  it("shows the track an undo changed, so nothing changes out of sight", async () => {
    // The bass track's note was deleted a moment ago.
    const { bridge } = await renderApp({ ...twoTracks, notes: [low, high] });
    expect(showing()).toBe("Synth");
    // The core undoes that delete: the note is back.
    bridge.respondHistory = () => ({ project: twoTracks, notes: [ref(bassNote)] });

    await pressKey("z", { metaKey: true });

    expect(showing()).toBe("Bass");
    expect(selected()).toBe("1 note selected");
  });
});

describe("a selection never outlives its track being shown", () => {
  it("is let go when an undo on another track takes the view there", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await user.click(row("Bass"));
    // The core undoes an add on the synth track: `high` is gone, and nothing is handed back to select.
    bridge.respondHistory = () => ({ project: { ...twoTracks, notes: [low, bassNote] }, notes: [] });

    await pressKey("z", { metaKey: true });

    // The change is shown, not made behind the track that was showing.
    expect(showing()).toBe("Synth");
    expect(selected()).toBeNull();
  });

  it("cannot be acted on once another track is showing, whatever put it there", async () => {
    const bridge = createFakeBridge(twoTracks);
    bridge.proposalTrack = BASS;
    const write = { id: "w1", name: "write_notes", input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "", variation: null, extend: false } };
    const provider = createScriptedProvider(asks(write), says("A bassline."));
    render(<App bridge={bridge} createProvider={() => provider} />);
    const canvas = await screen.findByLabelText("Piano roll");
    await act(async () => {});
    const user = userEvent.setup();
    await click(canvas, onLow);
    expect(selected()).toBe("1 note selected");

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("a bassline{Enter}");
    await screen.findByText("A bassline.");
    (document.activeElement as HTMLElement).blur();
    // Let the app finish bringing the proposal's track into view.
    await act(async () => {});

    // The bass track is showing now; the synth note that was selected is not this track's.
    expect(showing()).toBe("Bass");
    expect(selected()).toBeNull();
    await pressKey("Delete");
    await pressKey("q");
    expect(bridge.commands).toEqual([]);
  });
});

describe("the editing keys with another track showing", () => {
  it("duplicate, quantise and velocity act on the showing track's notes only", async () => {
    const { bridge, user } = await renderApp({ ...twoTracks, lengthBars: 2 });
    await user.click(row("Bass"));
    await pressKey("a", { metaKey: true });

    await pressKey("q");
    await pressKey("ArrowUp", { altKey: true });
    await pressKey("d", { metaKey: true });

    expect(bridge.commands).toEqual([
      { type: "quantiseNotes", notes: [ref(bassNote)], stepTicks: 240 },
      { type: "setVelocities", notes: [{ ...ref(bassNote), velocity: 110 }] },
    ]);
    expect(bridge.batches).toHaveLength(1);
    expect(bridge.batches[0]).toEqual([expect.objectContaining({ type: "addNote", trackId: BASS, pitch: bassNote.pitch })]);
  });

  it("pastes notes copied from one track onto the one showing", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await pressKey("c", { metaKey: true });
    await user.click(row("Bass"));

    await pressKey("v", { metaKey: true });

    expect(bridge.batches).toEqual([[expect.objectContaining({ type: "addNote", trackId: BASS, pitch: low.pitch })]]);
  });
});

describe("a proposal for a track that is not showing", () => {
  it("brings that track into view", async () => {
    const bridge = createFakeBridge(twoTracks);
    bridge.proposalTrack = BASS;
    const write = { id: "w1", name: "write_notes", input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "", variation: null, extend: false } };
    const provider = createScriptedProvider(asks(write), says("A bassline."));
    render(<App bridge={bridge} createProvider={() => provider} />);
    await screen.findByLabelText("Piano roll");
    await act(async () => {});
    const user = userEvent.setup();
    expect(showing()).toBe("Synth");

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("a bassline{Enter}");
    await screen.findByText("A bassline.");

    expect(showing()).toBe("Bass");
  });
});

describe("which notes the editor works on", () => {
  const withProposal = { ...twoTracks, proposal: { ...openProposal, trackId: BASS } };

  it("gives it the showing track's notes, and the others to draw behind", () => {
    const shown = showTrack(twoTracks, BASS);

    expect(shown.trackId).toBe(BASS);
    expect(shown.project.notes).toEqual([bassNote]);
    expect(shown.project.trackId).toBe(BASS);
    expect(shown.behind).toEqual([low, high]);
  });

  it("shows the first track when none was chosen, or the one chosen is gone", () => {
    expect(showTrack(twoTracks, null).trackId).toBe(SYNTH);
    expect(showTrack(twoTracks, 99).trackId).toBe(SYNTH);
    expect(showTrack(twoTracks, 99).project.notes).toEqual([low, high]);
  });

  it("keeps the proposal, whichever track it is for, but its ghost notes only on that track's roll", () => {
    expect(showTrack(withProposal, BASS).project.proposal).not.toBeNull();
    expect(showTrack(withProposal, BASS).onRoll.proposal).not.toBeNull();
    // With the synth showing, the proposal is still open to be answered; its notes are not this track's to draw.
    expect(showTrack(withProposal, SYNTH).project.proposal).not.toBeNull();
    expect(showTrack(withProposal, SYNTH).onRoll.proposal).toBeNull();
  });

  it("can tell which tracks a change touched", () => {
    const withoutHigh = { ...twoTracks, notes: [low, bassNote] };
    const bassMoved = { ...twoTracks, notes: [low, high, { ...bassNote, pitch: 62 }] };

    expect(changedTracks(twoTracks, twoTracks)).toEqual([]);
    expect(changedTracks(twoTracks, withoutHigh)).toEqual([SYNTH]);
    expect(changedTracks(twoTracks, bassMoved)).toEqual([BASS]);
    // A track that came or went is not a change to another's notes.
    expect(changedTracks(project, twoTracks)).toEqual([BASS]);
  });
});

describe("which other tracks' notes are drawn behind", () => {
  const LEAD = 3;
  const leadNote: NoteView = { clipId: 3, noteId: 1, trackId: LEAD, pitch: 72, startTick: 0, durationTicks: 480, velocity: 100 };
  const threeTracks: ProjectView = {
    ...twoTracks,
    tracks: [...twoTracks.tracks, track(LEAD, "Lead")],
    notes: [...twoTracks.notes, leadNote],
  };
  /** `threeTracks` with these settings on the track `id`. */
  const withTrack = (base: ProjectView, id: number, settings: Partial<TrackView>): ProjectView => ({
    ...base,
    tracks: base.tracks.map((each) => (each.id === id ? { ...each, ...settings } : each)),
  });
  /** The notes drawn behind track `showing` in `open`. */
  const behind = (open: ProjectView, showing: number) => showTrack(open, showing).behind;

  it("is every other track's, with everything switched on", () => {
    expect(behind(threeTracks, SYNTH)).toEqual([bassNote, leadNote]);
    expect(behind(threeTracks, BASS)).toEqual([low, high, leadNote]);
  });

  it("is none at all when the project does not show other tracks", () => {
    const hidden = { ...threeTracks, othersShown: false };

    expect(behind(hidden, SYNTH)).toEqual([]);
    expect(behind(hidden, BASS)).toEqual([]);
  });

  it("leaves out a track that is not shown on others, and still shows that track its own notes and theirs", () => {
    const bassUnseen = withTrack(threeTracks, BASS, { shownOnOthers: false });

    expect(behind(bassUnseen, SYNTH)).toEqual([leadNote]);
    expect(behind(bassUnseen, LEAD)).toEqual([low, high]);
    expect(behind(bassUnseen, BASS)).toEqual([low, high, leadNote]);
    expect(showTrack(bassUnseen, BASS).project.notes).toEqual([bassNote]);
  });

  it("is none for a track that does not show others, and that track is still shown on them", () => {
    const bassAlone = withTrack(threeTracks, BASS, { showsOthers: false });

    expect(behind(bassAlone, BASS)).toEqual([]);
    expect(behind(bassAlone, SYNTH)).toEqual([bassNote, leadNote]);
  });

  it("needs all three to allow it", () => {
    // The synth is not shown on others and the lead shows none.
    const settings = withTrack(withTrack(threeTracks, SYNTH, { shownOnOthers: false }), LEAD, { showsOthers: false });

    expect(behind(settings, BASS)).toEqual([leadNote]);
    expect(behind(settings, LEAD)).toEqual([]);
    expect(behind(settings, SYNTH)).toEqual([bassNote, leadNote]);
    expect(behind({ ...settings, othersShown: false }, BASS)).toEqual([]);
  });
});

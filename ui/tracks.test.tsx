import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView, TrackView } from "./bridge";
import type { ToolCall } from "./model/provider";
import { rowsOn, unfold } from "./testing/cardRows";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { addNoteByHand, click, GUTTER, high, low, onLow, openProposal, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";
import { changedTracks, showTrack } from "./tracks";
import { proposalBar } from "./testing/proposalBar";
import { trackMenuItem } from "./testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const bassNoteInTheMiddleOfBar1: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100, lyric: "" };
const onBassNoteShowingOrBehind = { clientX: GUTTER + 240, clientY: 230 };
const twoTracks: ProjectView = {
  ...project,
  tracks: [
    track(SYNTH, "Synth"),
    track(BASS, "Bass"),
  ],
  notes: [low, high, bassNoteInTheMiddleOfBar1],
};

async function renderApp(open: ProjectView = twoTracks) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const row = (name: string) => within(trackList()).getByRole("button", { name });
const trackNamesInOrderNotTheirSwitches = () => [...trackList().querySelectorAll("button.track")].map((button) => button.textContent);
const addSynthFromTheAddTrackMenu = (user: ReturnType<typeof userEvent.setup>) =>
  user.selectOptions(within(trackList()).getByRole("combobox", { name: "Add track" }), "synth");
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
const selected = () => screen.queryByText(/selected$/)?.textContent ?? null;

describe("the track list", () => {
  it("lists the tracks in order and marks the one showing: the first, to begin with", async () => {
    await renderApp();

    expect(trackNamesInOrderNotTheirSwitches()).toEqual(["Synth", "Bass"]);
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

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(bassNoteInTheMiddleOfBar1)] }]);
  });
});

describe("adding a track", () => {
  it("asks the core for one and shows it", async () => {
    const { bridge, user } = await renderApp(project);

    await addSynthFromTheAddTrackMenu(user);

    await waitFor(() => expect(showing()).toBe("Synth 2"));
    expect(bridge.addTrackCalls).toBe(1);
    expect(trackNamesInOrderNotTheirSwitches()).toEqual(["Synth", "Synth 2"]);
  });

  it("goes back to the first track when the add is undone", async () => {
    const { bridge, user } = await renderApp(project);
    await addSynthFromTheAddTrackMenu(user);
    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });

    await pressKey("z", { metaKey: true });

    expect(showing()).toBe("Synth");
  });

  it("says why if the core refuses", async () => {
    const { bridge, user } = await renderApp(project);
    bridge.respondAddTrack = () => {
      throw "the project is full";
    };

    await addSynthFromTheAddTrackMenu(user);

    expect((await screen.findByRole("alert")).textContent).toBe("Could not add a track: the project is full");
    expect(showing()).toBe("Synth");
  });
});

describe("editing with several tracks", () => {
  it("draws new notes on the track that is showing", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(row("Bass"));

    const anEmptyCellOnTheTopRow = { clientX: GUTTER + 500, clientY: 30 };
    await addNoteByHand(canvas, anEmptyCellOnTheTopRow);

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

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(bassNoteInTheMiddleOfBar1)] }]);
  });

  it("does not select or move a note of a track that is only showing behind, but puts a new note of the showing track there", async () => {
    const { bridge, canvas } = await renderApp();

    await addNoteByHand(canvas, onBassNoteShowingOrBehind);

    expect(bridge.commands).toHaveLength(1);
    expect(bridge.commands[0]).toMatchObject({ type: "addNote", trackId: SYNTH });
  });

  it("selects the same note once its track is showing", async () => {
    const { bridge, canvas, user } = await renderApp();
    await user.click(row("Bass"));

    await click(canvas, onBassNoteShowingOrBehind);

    expect(bridge.commands).toEqual([]);
    expect(selected()).toBe("1 note selected");
  });

  it("shows the track an undo changed, so nothing changes out of sight", async () => {
    const twoTracksJustAfterTheBassNoteWasDeleted = { ...twoTracks, notes: [low, high] };
    const { bridge } = await renderApp(twoTracksJustAfterTheBassNoteWasDeleted);
    expect(showing()).toBe("Synth");
    const theCoreUndoesTheDelete = () => ({ project: twoTracks, notes: [ref(bassNoteInTheMiddleOfBar1)] });
    bridge.respondHistory = theCoreUndoesTheDelete;

    await pressKey("z", { metaKey: true });

    expect(showing()).toBe("Bass");
    expect(selected()).toBe("1 note selected");
  });
});

describe("a selection never outlives its track being shown", () => {
  it("is let go when an undo on another track takes the view there, so the change is not made out of sight", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await user.click(row("Bass"));
    const theCoreUndoesAddingHighOnTheSynthSelectingNothing = () => ({ project: { ...twoTracks, notes: [low, bassNoteInTheMiddleOfBar1] }, notes: [] });
    bridge.respondHistory = theCoreUndoesAddingHighOnTheSynthSelectingNothing;

    await pressKey("z", { metaKey: true });

    expect(showing()).toBe("Synth");
    expect(selected()).toBeNull();
  });

  it("cannot be acted on once another track is showing, whatever put it there", async () => {
    const bridge = createFakeBridge(twoTracks);
    bridge.proposalTrack = BASS;
    const write = { id: "w1", name: "write_notes", input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "", variation: null, extend: false, summary: "A test change." } };
    const provider = createScriptedProvider(asks(write), says("A bassline."));
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await click(canvas, onLow);
    expect(selected()).toBe("1 note selected");

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("a bassline{Enter}");
    await screen.findByText("A bassline.");
    (document.activeElement as HTMLElement).blur();

    await waitFor(() => expect(showing()).toBe("Bass"));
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
      { type: "quantiseNotes", notes: [ref(bassNoteInTheMiddleOfBar1)], stepTicks: 240 },
      { type: "setVelocities", notes: [{ ...ref(bassNoteInTheMiddleOfBar1), velocity: 110 }] },
    ]);
    expect(bridge.batches).toHaveLength(1);
    expect(bridge.batches[0]).toEqual([expect.objectContaining({ type: "addNote", trackId: BASS, pitch: bassNoteInTheMiddleOfBar1.pitch })]);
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
    const write = { id: "w1", name: "write_notes", input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "", variation: null, extend: false, summary: "A test change." } };
    const provider = createScriptedProvider(asks(write), says("A bassline."));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    expect(showing()).toBe("Synth");

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("a bassline{Enter}");
    await screen.findByText("A bassline.");

    await waitFor(() => expect(showing()).toBe("Bass"));
  });
});

describe("duplicating a track", () => {
  const LEAD = 3;
  const leadAfterTheBass = { ...twoTracks, tracks: [...twoTracks.tracks, track(LEAD, "Lead")] };

  async function renderThree() {
    const bridge = createFakeBridge(leadAfterTheBass);
    const provider = createScriptedProvider();
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    return { bridge, user: userEvent.setup() };
  }

  it("has an item in each track's menu that asks the core for a copy of that track", async () => {
    const { bridge, user } = await renderThree();

    await user.click(trackMenuItem("Bass", "Duplicate"));

    expect(bridge.duplicateCalls).toEqual([BASS]);
  });

  it("puts the copy straight after the original and shows it", async () => {
    const { user } = await renderThree();

    await user.click(trackMenuItem("Bass", "Duplicate"));

    await waitFor(() => expect(trackNamesInOrderNotTheirSwitches()).toEqual(["Synth", "Bass", "Bass copy", "Lead"]));
    expect(showing()).toBe("Bass copy");
  });

  it("goes back to the original, not to the track after it, when the duplicate is undone", async () => {
    const { bridge, user } = await renderThree();
    await user.click(trackMenuItem("Bass", "Duplicate"));
    await waitFor(() => expect(showing()).toBe("Bass copy"));
    bridge.respondHistory = () => ({ project: { ...leadAfterTheBass, redoStep: 1 }, notes: [] });

    await pressKey("z", { metaKey: true });

    expect(trackNamesInOrderNotTheirSwitches()).toEqual(["Synth", "Bass", "Lead"]);
    expect(showing()).toBe("Bass");
  });

  it("gives the keyboard back: Enter straight after does not duplicate again", async () => {
    const { bridge, user } = await renderThree();
    const button = trackMenuItem("Bass", "Duplicate");

    await user.click(button);
    expect(document.activeElement).not.toBe(button);
    await user.keyboard("{Enter}");

    expect(bridge.duplicateCalls).toEqual([BASS]);
  });

  it("shows the copy's own notes: what is then selected and deleted is the copy's, not the original's", async () => {
    const { bridge, user } = await renderThree();

    await user.click(trackMenuItem("Bass", "Duplicate"));
    await waitFor(() => expect(showing()).toBe("Bass copy"));
    await user.keyboard("{Meta>}a{/Meta}{Delete}");

    const deleted = bridge.commands.at(-1) as { type: string; notes: { clipId: number; noteId: number }[] };
    expect(deleted.type).toBe("deleteNotes");
    expect(deleted.notes).toHaveLength(1);
    expect(deleted.notes[0].clipId).not.toBe(bassNoteInTheMiddleOfBar1.clipId);
  });

  it("shows the copy again when the duplicate is redone", async () => {
    const { bridge, user } = await renderThree();
    await user.click(trackMenuItem("Bass", "Duplicate"));
    await waitFor(() => expect(showing()).toBe("Bass copy"));
    const duplicated = bridge.respondDuplicate(BASS).project;
    bridge.respondHistory = () => ({ project: { ...leadAfterTheBass, redoStep: 1 }, notes: [] });
    await pressKey("z", { metaKey: true });
    await waitFor(() => expect(showing()).toBe("Bass"));
    bridge.respondHistory = () => ({ project: duplicated, notes: [] });

    await pressKey("z", { metaKey: true, shiftKey: true });

    await waitFor(() => expect(showing()).toBe("Bass copy"));
  });

  it("shows the track after a copy that is deleted by hand as a new step, as for any track deleted", async () => {
    const { bridge, user } = await renderThree();
    await user.click(trackMenuItem("Bass", "Duplicate"));
    await waitFor(() => expect(showing()).toBe("Bass copy"));
    const theCoreTakesTheCopyAwayAsANewStep = () => ({ project: { ...leadAfterTheBass, doneSteps: [1, 2] }, notes: [] });
    bridge.respond = theCoreTakesTheCopyAwayAsANewStep;

    await user.click(trackMenuItem("Bass copy", "Delete"));

    await waitFor(() => expect(showing()).toBe("Lead"));
  });

  it("says why if the core refuses", async () => {
    const { bridge, user } = await renderThree();
    bridge.respondDuplicate = () => {
      throw "the project is full";
    };

    await user.click(trackMenuItem("Bass", "Duplicate"));

    expect((await screen.findByRole("alert")).textContent).toBe("Could not duplicate the track: the project is full");
    expect(showing()).toBe("Synth");
  });
});

describe("a proposal that changes several tracks", () => {
  const DRUMS = 3;
  const withDrums = { ...twoTracks, tracks: [...twoTracks.tracks, track(DRUMS, "Drums", { sound: "drums" })] };
  const writes = (track: string, id: string, variation: string | null = null) => ({
    id,
    name: "write_notes",
    input: { track, start_bar: 1, end_bar: 1, notes: "", variation, extend: false, summary: "A test change." },
  });
  const tracksMarkedAsChangedByTheProposal = () =>
    within(trackList())
      .queryAllByRole("img", { name: /the open proposal changes this track/ })
      .map((mark) => mark.getAttribute("aria-label")?.split(":")[0]);

  async function renderAsking(...calls: ToolCall[]) {
    const bridge = createFakeBridge(withDrums);
    bridge.nextProposal = { ...bridge.nextProposal, added: [{ pitch: 36, startTick: 0, durationTicks: 240, velocity: 100, lyric: "" }] };
    const provider = createScriptedProvider(...calls.map((call) => asks(call)), says("A groove."));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    return { bridge, user };
  }
  const askFor = (...tracks: string[]) => renderAsking(...tracks.map((name, n) => writes(name, `w${n}`)));
  async function ask(user: ReturnType<typeof userEvent.setup>) {
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("a groove{Enter}");
    await screen.findByText("A groove.");
    await screen.findByRole("group", { name: "Proposed change" });
  }

  it("is one proposal, with every track it changes marked in the track list and the others not", async () => {
    const { bridge, user } = await askFor("Drums", "Bass");
    expect(tracksMarkedAsChangedByTheProposal()).toEqual([]);

    await ask(user);

    await waitFor(() => expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Bass", "Drums"]));
    expect(bridge.proposalsOpened).toBe(1);
    expect(unfold(screen.getByRole("group", { name: "Proposed change" })).textContent).toContain("on 2 tracks");
  });

  it("brings one of its tracks into view when the one showing is not among them", async () => {
    const { user } = await askFor("Drums", "Bass");
    expect(showing()).toBe("Synth");

    await ask(user);

    await waitFor(() => expect(showing()).toBe("Drums"));
  });

  it("leaves the editor on the track showing when that is one it changes", async () => {
    const { user } = await askFor("Synth", "Bass");

    await ask(user);

    await waitFor(() => expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Synth", "Bass"]));
    expect(showing()).toBe("Synth");
  });

  it("does not move the editor when another of its variations, changing other tracks, is chosen: the bass's mark goes and the bass stays showing", async () => {
    const bridge = createFakeBridge(withDrums);
    const provider = createScriptedProvider(
      asks(writes("Drums", "a", "1")),
      asks(writes("Bass", "b", "1")),
      asks(writes("Drums", "c", "2")),
      says("A groove."),
    );
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await ask(user);
    await waitFor(() => expect(showing()).toBe("Drums"));
    expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Bass", "Drums"]);
    await user.click(within(trackList()).getByRole("button", { name: "Bass" }));
    await waitFor(() => expect(showing()).toBe("Bass"));

    await user.click(screen.getByRole("tab", { name: /2/ }));

    await waitFor(() => expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Drums"]));
    expect(showing()).toBe("Bass");
  });

  async function busyAndSparseOnDrumsAndBass() {
    const { bridge, user } = await renderAsking(writes("Drums", "a", "busy"), writes("Bass", "b", "busy"), writes("Drums", "c", "sparse"));
    await ask(user);
    return { bridge, user, card: unfold(screen.getByRole("group", { name: "Proposed change" })) };
  }
  const rowPicks = (card: HTMLElement, name: string) => within(card).getByRole("group", { name: `Variation for ${name}` });
  const pressed = (group: HTMLElement) =>
    within(group)
      .getAllByRole("button")
      .filter((button) => button.getAttribute("aria-pressed") === "true")
      .map((button) => button.textContent);

  it("lets each track's row pick its own variation, changing only that track's part, marks and what plays", async () => {
    const { bridge, user, card } = await busyAndSparseOnDrumsAndBass();
    expect([pressed(rowPicks(card, "Drums")), pressed(rowPicks(card, "Bass"))]).toEqual([["1 busy"], ["1 busy"]]);

    await user.click(within(rowPicks(card, "Bass")).getByRole("button", { name: "2 sparse" }));

    await waitFor(() => expect([pressed(rowPicks(card, "Drums")), pressed(rowPicks(card, "Bass"))]).toEqual([["1 busy"], ["2 sparse"]]));
    expect(bridge.pickCalls).toEqual([{ trackId: BASS, index: 1 }]);
    expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Drums"]);
    expect(bridge.openProposal?.parts.map((part) => part.trackId)).toEqual([DRUMS]);
    expect(bridge.openProposal?.hearing).toBe("proposal");
    expect(within(proposalBar()).getAllByRole("tab").filter((tab) => tab.getAttribute("aria-selected") === "true")).toEqual([]);
    expect(within(card).getByText("Bass: unchanged")).toBeTruthy();
  });

  it("accepts each track's picked part, and the card names no one variation when the picks differ", async () => {
    const { bridge, user, card } = await busyAndSparseOnDrumsAndBass();
    await user.click(within(rowPicks(card, "Drums")).getByRole("button", { name: "2 sparse" }));
    await waitFor(() => expect(pressed(rowPicks(card, "Drums"))).toEqual(["2 sparse"]));

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

    expect(await within(card).findByText("Accepted: 2 tracks, 2 new")).toBeTruthy();
    expect(bridge.acceptCalls).toEqual([1]);
    expect(rowsOn(unfold(card))).toEqual(["Drums: 1 note · 1 new", "Bass: 1 note · 1 new"]);
  });

  it("picks one variation on every track from a tab, after rows were picked one by one", async () => {
    const { bridge, user, card } = await busyAndSparseOnDrumsAndBass();
    await user.click(within(rowPicks(card, "Drums")).getByRole("button", { name: "2 sparse" }));
    await waitFor(() => expect(pressed(rowPicks(card, "Drums"))).toEqual(["2 sparse"]));

    await user.click(within(proposalBar()).getByRole("tab", { name: "1 busy" }));

    await waitFor(() => expect([pressed(rowPicks(card, "Drums")), pressed(rowPicks(card, "Bass"))]).toEqual([["1 busy"], ["1 busy"]]));
    expect(bridge.pickCalls).toEqual([
      { trackId: DRUMS, index: 1 },
      { trackId: null, index: 0 },
    ]);
  });

  it("loses its marks when it is rejected", async () => {
    const { user } = await askFor("Drums", "Bass");
    await ask(user);
    await waitFor(() => expect(tracksMarkedAsChangedByTheProposal()).toEqual(["Bass", "Drums"]));

    await user.click(within(proposalBar()).getByRole("button", { name: /Reject/ }));

    await waitFor(() => expect(tracksMarkedAsChangedByTheProposal()).toEqual([]));
  });

  it("gives each track's roll its own part of the proposal, and a track it does not change none, though it is still open to be answered there", () => {
    const part = (trackId: number, pitch: number) => ({
      trackId,
      range: { startTick: 0, endTick: 3_840 },
      removed: [],
      added: [{ pitch, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" }],
      clips: [],
    });
    const overTwo = { ...withDrums, proposal: { ...openProposal, parts: [part(BASS, 40), part(DRUMS, 36)] } };

    expect(showTrack(overTwo, BASS).onRoll.proposal?.parts).toEqual([part(BASS, 40)]);
    expect(showTrack(overTwo, DRUMS).onRoll.proposal?.parts).toEqual([part(DRUMS, 36)]);
    expect(showTrack(overTwo, SYNTH).onRoll.proposal).toBeNull();
    expect(showTrack(overTwo, SYNTH).project.proposal?.parts).toHaveLength(2);
  });
});

describe("which notes the editor works on", () => {
  const withProposal = { ...twoTracks, proposal: { ...openProposal, parts: [{ ...openProposal.parts[0], trackId: BASS }] } };

  it("gives it the showing track's notes, and the others to draw behind", () => {
    const shown = showTrack(twoTracks, BASS);

    expect(shown.trackId).toBe(BASS);
    expect(shown.project.notes).toEqual([bassNoteInTheMiddleOfBar1]);
    expect(shown.project.trackId).toBe(BASS);
    expect(shown.behind).toEqual([low, high]);
  });

  it("shows the first track when none was chosen, or the one chosen is gone", () => {
    expect(showTrack(twoTracks, null).trackId).toBe(SYNTH);
    expect(showTrack(twoTracks, 99).trackId).toBe(SYNTH);
    expect(showTrack(twoTracks, 99).project.notes).toEqual([low, high]);
  });

  it("keeps the proposal open to be answered, whichever track it is for, but its ghost notes only on that track's roll", () => {
    expect(showTrack(withProposal, BASS).project.proposal).not.toBeNull();
    expect(showTrack(withProposal, BASS).onRoll.proposal).not.toBeNull();
    expect(showTrack(withProposal, SYNTH).project.proposal).not.toBeNull();
    expect(showTrack(withProposal, SYNTH).onRoll.proposal).toBeNull();
  });

  it("can tell which tracks a change touched, a track that came or went changing no other's notes", () => {
    const withoutHigh = { ...twoTracks, notes: [low, bassNoteInTheMiddleOfBar1] };
    const bassMoved = { ...twoTracks, notes: [low, high, { ...bassNoteInTheMiddleOfBar1, pitch: 62 }] };

    expect(changedTracks(twoTracks, twoTracks)).toEqual([]);
    expect(changedTracks(twoTracks, withoutHigh)).toEqual([SYNTH]);
    expect(changedTracks(twoTracks, bassMoved)).toEqual([BASS]);
    expect(changedTracks(project, twoTracks)).toEqual([BASS]);
  });
});

describe("which other tracks' notes are drawn behind", () => {
  const LEAD = 3;
  const leadNote: NoteView = { clipId: 3, noteId: 1, trackId: LEAD, pitch: 72, startTick: 0, durationTicks: 480, velocity: 100, lyric: "" };
  const threeTracks: ProjectView = {
    ...twoTracks,
    tracks: [...twoTracks.tracks, track(LEAD, "Lead")],
    notes: [...twoTracks.notes, leadNote],
  };
  const withTrack = (base: ProjectView, id: number, settings: Partial<TrackView>): ProjectView => ({
    ...base,
    tracks: base.tracks.map((each) => (each.id === id ? { ...each, ...settings } : each)),
  });
  const behind = (open: ProjectView, showing: number) => showTrack(open, showing).behind;

  it("is every other track's, with everything switched on", () => {
    expect(behind(threeTracks, SYNTH)).toEqual([bassNoteInTheMiddleOfBar1, leadNote]);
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
    expect(showTrack(bassUnseen, BASS).project.notes).toEqual([bassNoteInTheMiddleOfBar1]);
  });

  it("is none for a track that does not show others, and that track is still shown on them", () => {
    const bassAlone = withTrack(threeTracks, BASS, { showsOthers: false });

    expect(behind(bassAlone, BASS)).toEqual([]);
    expect(behind(bassAlone, SYNTH)).toEqual([bassNoteInTheMiddleOfBar1, leadNote]);
  });

  it("needs all three to allow it", () => {
    const synthNotShownOnOthersAndLeadShowingNone = withTrack(withTrack(threeTracks, SYNTH, { shownOnOthers: false }), LEAD, { showsOthers: false });

    expect(behind(synthNotShownOnOthersAndLeadShowingNone, BASS)).toEqual([leadNote]);
    expect(behind(synthNotShownOnOthersAndLeadShowingNone, LEAD)).toEqual([]);
    expect(behind(synthNotShownOnOthersAndLeadShowingNone, SYNTH)).toEqual([bassNoteInTheMiddleOfBar1, leadNote]);
    expect(behind({ ...synthNotShownOnOthersAndLeadShowingNone, othersShown: false }, BASS)).toEqual([]);
  });
});

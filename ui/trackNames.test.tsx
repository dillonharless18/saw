// Seam: renaming and deleting tracks in the track list, through the UI.
//
// The bridge is faked at the IPC boundary; `respond` and `respondHistory`
// play the Rust core, which owns the rules for a track's name and takes a
// deleted track's notes with it.

import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, high, low, onLow, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { neighbourOf } from "./tracks";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { trackMenuItem, trackMenuOf } from "./testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const LEAD = 3;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 100, lyric: "" };
const threeTracks: ProjectView = {
  ...project,
  tracks: [
    track(SYNTH, "Synth"),
    track(BASS, "Bass"),
    track(LEAD, "Lead"),
  ],
  notes: [low, high, bassNote],
};
/** `threeTracks` without the track `id` and its notes, as the core leaves it after a delete (its step 1). */
const without = (id: number): ProjectView => ({
  ...threeTracks,
  tracks: threeTracks.tracks.filter((track) => track.id !== id),
  notes: threeTracks.notes.filter((note) => note.trackId !== id),
  doneSteps: [1],
});

async function renderApp(open: ProjectView = threeTracks) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const nameOf = (name: string) => within(trackList()).getByRole("button", { name });
const names = () => [...trackList().querySelectorAll("button.track")].map((button) => button.textContent);
const showing = () => within(trackList()).getByRole("button", { current: true }).textContent;
const deleteButton = (track: string) => trackMenuItem(track, "Delete");
const nameBox = () => within(trackList()).queryByRole("textbox", { name: "Track name" }) as HTMLInputElement | null;
const notice = () => screen.queryByRole("alert")?.textContent ?? null;

describe("renaming a track", () => {
  it("opens the name for typing on a double-click, holding the name it has", async () => {
    const { user } = await renderApp();

    await user.dblClick(nameOf("Bass"));

    expect(nameBox()?.value).toBe("Bass");
    expect(document.activeElement).toBe(nameBox());
  });

  it("opens it on F2 too, while the name has the keyboard", async () => {
    const { user } = await renderApp();
    nameOf("Lead").focus();

    await user.keyboard("{F2}");

    expect(nameBox()?.value).toBe("Lead");
  });

  it("asks the core for the new name on Enter, and shows what the core returns", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({
      project: { ...threeTracks, tracks: threeTracks.tracks.map((t) => (t.id === BASS ? { ...t, name: "Sub" } : t)) },
      notes: [],
    });
    await user.dblClick(nameOf("Bass"));

    await user.clear(nameBox()!);
    await user.keyboard("Sub{Enter}");

    await waitFor(() => expect(names()).toEqual(["Synth", "Sub", "Lead"]));
    expect(bridge.commands).toEqual([{ type: "renameTrack", trackId: BASS, name: "Sub" }]);
    expect(nameBox()).toBeNull();
  });

  it("keeps what was typed when the box is left", async () => {
    const { bridge, user } = await renderApp();
    await user.dblClick(nameOf("Bass"));
    await user.clear(nameBox()!);
    await user.keyboard("Sub");

    await user.click(screen.getByLabelText("Tempo"));

    expect(bridge.commands).toEqual([{ type: "renameTrack", trackId: BASS, name: "Sub" }]);
  });

  it("leaves the name as it was on Escape", async () => {
    const { bridge, user } = await renderApp();
    await user.dblClick(nameOf("Bass"));
    await user.clear(nameBox()!);

    await user.keyboard("Sub{Escape}");

    expect(bridge.commands).toEqual([]);
    expect(nameBox()).toBeNull();
    expect(names()).toEqual(["Synth", "Bass", "Lead"]);
  });

  it("asks for nothing when the name was not changed", async () => {
    const { bridge, user } = await renderApp();
    await user.dblClick(nameOf("Bass"));

    await user.keyboard("{Enter}");

    expect(bridge.commands).toEqual([]);
  });

  it("says why when the core refuses the name, and keeps the box open with what was typed", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw 'there is already a track called "Synth"';
    };
    await user.dblClick(nameOf("Bass"));
    await user.clear(nameBox()!);

    await user.keyboard("Synth{Enter}");

    await waitFor(() => expect(notice()).toBe('Could not rename the track: there is already a track called "Synth"'));
    // Still open, to be put right; Escape gives the old name back.
    expect(nameBox()?.value).toBe("Synth");
    expect(document.activeElement).toBe(nameBox());
    await user.keyboard("{Escape}");
    expect(names()).toEqual(["Synth", "Bass", "Lead"]);
  });

  it("leaves an empty name to the core to refuse, with its reason", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw "a track needs a name";
    };
    await user.dblClick(nameOf("Bass"));

    await user.clear(nameBox()!);
    await user.keyboard("{Enter}");

    expect(bridge.commands).toEqual([{ type: "renameTrack", trackId: BASS, name: "" }]);
    await waitFor(() => expect(notice()).toBe("Could not rename the track: a track needs a name"));
  });

  it("is undone like any other edit, and the list follows", async () => {
    const { bridge, user } = await renderApp();
    const renamed = { ...threeTracks, tracks: threeTracks.tracks.map((t) => (t.id === BASS ? { ...t, name: "Sub" } : t)), doneSteps: [1] };
    bridge.respond = () => ({ project: renamed, notes: [] });
    await user.dblClick(nameOf("Bass"));
    await user.clear(nameBox()!);
    await user.keyboard("Sub{Enter}");
    await waitFor(() => expect(names()).toEqual(["Synth", "Sub", "Lead"]));
    bridge.respondHistory = () => ({ project: { ...threeTracks, redoStep: 1 }, notes: [] });

    await pressKey("z", { metaKey: true }, document.activeElement ?? undefined);

    await waitFor(() => expect(names()).toEqual(["Synth", "Bass", "Lead"]));
    expect(bridge.undoCalls).toBe(1);
  });

  it("puts the track's menu, and its Delete, away while its name is open, so it cannot cut across the typing", async () => {
    const { user } = await renderApp();

    await user.dblClick(nameOf("Bass"));
    fireEvent.contextMenu(screen.getByRole("textbox", { name: "Track name" }));

    expect(trackMenuOf("Bass")).toBeNull();
    expect(deleteButton("Lead")).toBeTruthy();
  });

  it("keeps the selected notes when the showing track's own name is double-clicked", async () => {
    const { user } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await user.dblClick(nameOf("Synth"));
    await user.keyboard("{Escape}");

    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("takes the keys that are the app's elsewhere as typing: Space, Delete, letters", async () => {
    const { bridge, user } = await renderApp();
    await user.dblClick(nameOf("Bass"));
    await user.clear(nameBox()!);

    await user.keyboard("a q f{Backspace}");

    expect(nameBox()?.value).toBe("a q ");
    expect(bridge.toggleCalls).toBe(0);
    expect(bridge.commands).toEqual([]);
  });

  it("shows the track on a single click, without opening its name", async () => {
    const { user } = await renderApp();

    await user.click(nameOf("Bass"));

    expect(showing()).toBe("Bass");
    expect(nameBox()).toBeNull();
  });
});

describe("deleting a track", () => {
  it("asks the core to take it away, without asking the user first", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: without(LEAD), notes: [] });

    await user.click(deleteButton("Lead"));

    await waitFor(() => expect(names()).toEqual(["Synth", "Bass"]));
    expect(bridge.commands).toEqual([{ type: "removeTrack", trackId: LEAD }]);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows the track after the one deleted, when that was the one showing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(nameOf("Bass"));
    bridge.respond = () => ({ project: without(BASS), notes: [] });

    await user.click(deleteButton("Bass"));

    await waitFor(() => expect(showing()).toBe("Lead"));
  });

  it("shows the track before it, when the one deleted was last and showing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(nameOf("Lead"));
    bridge.respond = () => ({ project: without(LEAD), notes: [] });

    await user.click(deleteButton("Lead"));

    await waitFor(() => expect(showing()).toBe("Bass"));
  });

  it("leaves the showing track showing when another is deleted", async () => {
    const { bridge, user } = await renderApp();
    await user.click(nameOf("Lead"));
    bridge.respond = () => ({ project: without(SYNTH), notes: [] });

    await user.click(deleteButton("Synth"));

    await waitFor(() => expect(names()).toEqual(["Bass", "Lead"]));
    expect(showing()).toBe("Lead");
  });

  it("shows the track again when the delete is undone", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: without(BASS), notes: [] });
    await user.click(deleteButton("Bass"));
    await waitFor(() => expect(names()).toEqual(["Synth", "Lead"]));
    expect(showing()).toBe("Synth");
    // The core undoes step 1: the track is back, and its note with it.
    bridge.respondHistory = () => ({ project: { ...threeTracks, redoStep: 1 }, notes: [ref(bassNote)] });

    await pressKey("z", { metaKey: true });

    await waitFor(() => expect(names()).toEqual(["Synth", "Bass", "Lead"]));
    expect(showing()).toBe("Bass");
  });

  it("shows an empty track again too when its delete is undone", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: without(LEAD), notes: [] });
    await user.click(deleteButton("Lead"));
    await waitFor(() => expect(names()).toEqual(["Synth", "Bass"]));
    bridge.respondHistory = () => ({ project: { ...threeTracks, redoStep: 1 }, notes: [] });

    await pressKey("z", { metaKey: true });

    await waitFor(() => expect(showing()).toBe("Lead"));
  });

  it("shows the same neighbour when the delete is undone and then done again", async () => {
    const { bridge, user } = await renderApp();
    await user.click(nameOf("Bass"));
    bridge.respond = () => ({ project: without(BASS), notes: [] });
    await user.click(deleteButton("Bass"));
    await waitFor(() => expect(names()).toEqual(["Synth", "Lead"]));
    bridge.respondHistory = () => ({ project: { ...threeTracks, redoStep: 1 }, notes: [ref(bassNote)] });
    await pressKey("z", { metaKey: true });
    await waitFor(() => expect(showing()).toBe("Bass"));
    // The core redoes the delete.
    bridge.respondHistory = () => ({ project: without(BASS), notes: [] });

    await pressKey("z", { metaKey: true, shiftKey: true });

    await waitFor(() => expect(showing()).toBe("Lead"));
  });

  it("says what was deleted and that it can be undone, until the next change", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: without(LEAD), notes: [] });

    await user.click(deleteButton("Lead"));
    await waitFor(() => expect(notice()).toBe("Deleted \u201cLead\u201d. \u2318Z brings it back."));

    bridge.respondHistory = () => ({ project: { ...threeTracks, redoStep: 1 }, notes: [] });
    await pressKey("z", { metaKey: true });
    await waitFor(() => expect(names()).toEqual(["Synth", "Bass", "Lead"]));
    expect(notice()).toBeNull();
  });

  it("deletes one track on a double-click, not the one that moves up under the pointer", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: without(BASS), notes: [] });

    await user.dblClick(deleteButton("Bass"));

    expect(bridge.commands).toEqual([{ type: "removeTrack", trackId: BASS }]);
  });

  it("is not offered for the only track, and says why", async () => {
    await renderApp(project);

    expect(deleteButton("Synth").disabled).toBe(true);
    expect(deleteButton("Synth").title).toMatch(/at least one track/);
  });

  it("says why if the core refuses", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw "a project keeps at least one track";
    };

    await user.click(deleteButton("Bass"));

    await waitFor(() => expect(notice()).toBe("Could not delete the track: a project keeps at least one track"));
    expect(names()).toEqual(["Synth", "Bass", "Lead"]);
  });

  it("is never what the Delete key does: that still deletes notes", async () => {
    const { bridge } = await renderApp();
    await pressKey("a", { metaKey: true });

    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low), ref(high)] }]);
  });
});

describe("the track shown after one has gone", () => {
  const gone = (id: number) => neighbourOf(threeTracks, without(id), id);

  it("is the one that came after it, or the one before if it was last", () => {
    expect(gone(BASS)).toBe(LEAD);
    expect(gone(LEAD)).toBe(BASS);
    expect(gone(SYNTH)).toBe(BASS);
  });

  it("is none when the track is still there, or was never there", () => {
    expect(neighbourOf(threeTracks, threeTracks, BASS)).toBeNull();
    // Asked for the one before (the track went because what made it was undone): the one before, or after if it was first.
    expect(neighbourOf(threeTracks, without(BASS), BASS, "before")).toBe(threeTracks.tracks[0].id);
    expect(neighbourOf(threeTracks, without(threeTracks.tracks[0].id), threeTracks.tracks[0].id, "before")).toBe(BASS);
    expect(neighbourOf(threeTracks, without(BASS), 99)).toBeNull();
  });
});

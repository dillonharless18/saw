import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { NO_LIVE_NOTES, type LiveNoteView, type LiveNotesView, type NoteView, type ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { liveOn } from "./useLiveNotes";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const twoTracks: ProjectView = { ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })] };
const middleC: LiveNoteView = { pitch: 60, startTick: 1_920, durationTicks: 960, velocity: 90 };
const heldE: LiveNoteView = { pitch: 64, startTick: 2_880, durationTicks: 120, velocity: 90 };
const ON_MIDDLE_C = { clientX: 44 + 240, clientY: 230 };
const liveOnSynth: LiveNotesView = { trackId: SYNTH, notes: [middleC, heldE] };

async function renderApp() {
  const bridge = createFakeBridge(twoTracks);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const roll = () => screen.getByLabelText("Piano roll");
const liveDrawn = () => Number(roll().dataset.liveNotes);
const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const shellSends = async (bridge: ReturnType<typeof createFakeBridge>, live: LiveNotesView) => {
  await act(async () => bridge.emitLiveNotes(live));
};

describe("notes played while recording", () => {
  it("are drawn on the track being recorded as the shell sends them, a held one growing with each send", async () => {
    const { bridge } = await renderApp();
    expect(liveDrawn()).toBe(0);

    await shellSends(bridge, { trackId: SYNTH, notes: [middleC] });
    expect(liveDrawn()).toBe(1);

    await shellSends(bridge, liveOnSynth);
    await shellSends(bridge, { trackId: SYNTH, notes: [middleC, { ...heldE, durationTicks: 480 }] });
    expect(liveDrawn()).toBe(2);
  });

  it("cannot be selected or edited: a click on one selects nothing and ⌘A selects only the project's notes", async () => {
    const { bridge, canvas } = await renderApp();
    await shellSends(bridge, liveOnSynth);

    await click(canvas, ON_MIDDLE_C);
    expect(screen.queryByText(/selected/)).toBeNull();

    await pressKey("a", { metaKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
  });

  it("are replaced at stop by the take's notes, which are ordinary notes", async () => {
    const { bridge } = await renderApp();
    await shellSends(bridge, liveOnSynth);
    const take: NoteView[] = [
      { ...middleC, clipId: 1, noteId: 3, trackId: SYNTH, lyric: "" },
      { ...heldE, clipId: 1, noteId: 4, trackId: SYNTH, lyric: "" },
    ];

    await act(async () => bridge.emitRecorded({ project: { ...twoTracks, notes: [...twoTracks.notes, ...take] }, leftOut: "", beatbox: null }));
    await shellSends(bridge, NO_LIVE_NOTES);

    expect(liveDrawn()).toBe(0);
    await pressKey("a", { metaKey: true });
    expect(screen.getByText("4 notes selected")).toBeTruthy();
  });

  it("are drawn only on the track being recorded while another track shows", async () => {
    const { bridge, user } = await renderApp();
    await shellSends(bridge, { trackId: BASS, notes: [middleC] });
    expect(liveDrawn()).toBe(0);

    await user.click(row("Bass"));
    expect(liveDrawn()).toBe(1);

    await user.click(row("Synth"));
    expect(liveDrawn()).toBe(0);
  });
});

describe("the live notes for the track showing", () => {
  it("are the ones sent for that track, and none for any other track or none showing", () => {
    expect(liveOn(liveOnSynth, SYNTH)).toEqual([middleC, heldE]);
    expect(liveOn(liveOnSynth, BASS)).toEqual([]);
    expect(liveOn(liveOnSynth, null)).toEqual([]);
    expect(liveOn(NO_LIVE_NOTES, SYNTH)).toEqual([]);
  });
});

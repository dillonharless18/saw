import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyboardName, NoteView, ProjectView, TransportView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { playOrStopShown } from "./testing/playButton";
import { renderLoaded } from "./testing/renderLoaded";
import { openProposal, project, useFixedRollSize } from "./testing/rollFixture";
import { unsavedPrompt } from "./testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const twoTracks: ProjectView = { ...project, notes: [], tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })] };
const played = (noteId: number, startTick: number): NoteView => ({
  clipId: 7,
  noteId,
  trackId: BASS,
  pitch: 40,
  startTick,
  durationTicks: 480,
  velocity: 90, lyric: "",
});
const withTheTake: ProjectView = { ...twoTracks, notes: [played(1, 0), played(2, 480), played(3, 960)] };

const VOCALS = 3;
const withVocals: ProjectView = { ...twoTracks, tracks: [...twoTracks.tracks, track(VOCALS, "Vocals", { sound: "audio", clips: [] })] };

async function renderApp(opened: KeyboardName[] = ["Keys"], start: ProjectView = twoTracks) {
  const bridge = createFakeBridge(start);
  bridge.keyboardsOpened = opened;
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const recordButton = () => screen.getByRole("button", { name: "Record" }) as HTMLButtonElement;
const engineReports = async (bridge: ReturnType<typeof createFakeBridge>, transport: TransportView) => {
  await act(async () => bridge.emitTransport(transport));
};

describe("recording a take onto the track showing", () => {
  it("R asks to record the track showing once, and R while recording asks nothing more", async () => {
    const { bridge, user } = await renderApp();
    await user.click(row("Bass"));

    await user.keyboard("r");
    await user.keyboard("r");

    expect(bridge.recordCalls).toEqual([BASS]);
  });

  it("R while playing asks to record at once, with no stop and no new play", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(" ");
    expect(screen.getByText("Playing")).toBeTruthy();

    await user.keyboard("r");

    expect(bridge.recordCalls).toEqual([SYNTH]);
    expect(bridge.toggleCalls).toBe(1);
    expect(screen.getByText("Recording")).toBeTruthy();
  });

  it("the Record button beside Play asks the same", async () => {
    const { bridge, user } = await renderApp();

    await user.click(recordButton());

    expect(bridge.recordCalls).toEqual([SYNTH]);
  });

  it("the toolbar says Recording in red and offers Stop while the engine says it records, and follows it back", async () => {
    const { bridge } = await renderApp();

    await engineReports(bridge, { playing: true, recording: true, countInBeat: null });
    const words = screen.getByText("Recording");
    expect(words.style.color).toBe("var(--recording)");
    expect(playOrStopShown()).toBe("Stop");
    expect(recordButton().disabled).toBe(true);

    await engineReports(bridge, { playing: false, recording: false, countInBeat: null });
    expect(screen.queryByText("Recording")).toBeNull();
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(playOrStopShown()).toBe("Play");
    expect(recordButton().disabled).toBe(false);
  });

  it("R asks to record with a count-in", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard("r");

    expect(bridge.recordCountIns).toEqual([true]);
  });

  it("the Record button asks for a count-in too", async () => {
    const { bridge, user } = await renderApp();

    await user.click(recordButton());

    expect(bridge.recordCountIns).toEqual([true]);
  });

  it("the toolbar counts the beats in from the transport event, offers Stop and no second Record, then says Recording", async () => {
    const { bridge, user } = await renderApp();

    await engineReports(bridge, { playing: false, recording: false, countInBeat: 1 });
    expect(screen.getByText("Count-in 1").style.color).toBe("var(--recording)");
    expect(playOrStopShown()).toBe("Stop");
    expect(recordButton().disabled).toBe(true);
    await user.keyboard("r");
    expect(bridge.recordCalls).toEqual([]);

    await engineReports(bridge, { playing: false, recording: false, countInBeat: 2 });
    expect(screen.getByText("Count-in 2")).toBeTruthy();
    expect(screen.queryByText("Count-in 1")).toBeNull();

    await engineReports(bridge, { playing: true, recording: true, countInBeat: null });
    expect(screen.queryByText(/Count-in \d/)).toBeNull();
    expect(screen.getByText("Recording")).toBeTruthy();
  });

  it("Space during the count-in asks the engine to stop, and the toolbar goes back to Stopped", async () => {
    const { bridge, user } = await renderApp();
    await act(async () => bridge.countsIn(3));
    expect(screen.getByText("Count-in 3")).toBeTruthy();

    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(1);

    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(playOrStopShown()).toBe("Play");
    expect(recordButton().disabled).toBe(false);
  });

  it("the engine stopping by itself at the project's end turns Recording to Stopped with no stop asked", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");
    expect(screen.getByText("Recording")).toBeTruthy();

    await engineReports(bridge, { playing: false, recording: false, countInBeat: null });

    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(playOrStopShown()).toBe("Play");
    expect(recordButton().disabled).toBe(false);
    expect(bridge.toggleCalls).toBe(0);
  });

  it("Space stops a recording", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard("r");
    expect(screen.getByText("Recording")).toBeTruthy();

    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(1);
    expect(screen.getByText("Stopped")).toBeTruthy();
  });

  it("the recorded project is drawn at once, on the track that was showing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(row("Bass"));

    await act(async () => bridge.emitRecorded({ project: withTheTake, leftOut: "", beatbox: null }));
    await user.keyboard("{Meta>}a{/Meta}");

    expect(screen.getByText("3 notes selected")).toBeTruthy();
    expect(row("Bass").getAttribute("aria-current")).toBeTruthy();
  });

  it("a pass that joins as the cycle goes round is drawn while the take goes on", async () => {
    const { bridge, user } = await renderApp();
    await user.click(row("Bass"));
    await user.keyboard("r");

    await act(async () => bridge.emitRecorded({ project: withTheTake, leftOut: "", beatbox: null }));
    await user.keyboard("{Meta>}a{/Meta}");

    expect(screen.getByText("3 notes selected")).toBeTruthy();
    expect(screen.getByText("Recording")).toBeTruthy();
    expect(playOrStopShown()).toBe("Stop");
  });
});

describe("recording refused where it cannot work", () => {
  const notice = () => screen.queryByRole("alert")?.textContent ?? null;

  it("R with a proposal open says to settle it first and asks nothing", async () => {
    const { bridge, user } = await renderApp(["Keys"], { ...twoTracks, proposal: openProposal });

    await user.keyboard("r");

    expect(notice()).toBe("Accept or reject the proposal first");
    expect(bridge.recordCalls).toEqual([]);
  });

  it("R on an audio track says audio recording isn't built yet and asks nothing", async () => {
    const { bridge, user } = await renderApp(["Keys"], withVocals);
    await user.click(row("Vocals"));

    await user.keyboard("r");

    expect(notice()).toBe("Audio recording isn't built yet: show an instrument or drum track");
    expect(bridge.recordCalls).toEqual([]);
  });

  it("R with no keyboard connected says so and asks nothing, and so does the Record button", async () => {
    const { bridge, user } = await renderApp([]);

    await user.keyboard("r");
    expect(notice()).toBe("No MIDI keyboard is connected");
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    await user.click(recordButton());

    expect(notice()).toBe("No MIDI keyboard is connected");
    expect(bridge.recordCalls).toEqual([]);
  });

  it("a refusal's notice goes once recording starts", async () => {
    const { bridge, user } = await renderApp([]);
    await user.keyboard("r");

    await act(async () => bridge.emitKeyboards(["Keys"]));
    await user.keyboard("r");

    expect(notice()).toBeNull();
    expect(bridge.recordCalls).toEqual([SYNTH]);
  });

  it("a take that left notes out says how many and why", async () => {
    const { bridge } = await renderApp();

    await act(async () => bridge.emitRecorded({ project: withTheTake, leftOut: "2 notes were left out: 2 on a looped clip's repeats.", beatbox: null }));

    expect(notice()).toBe("2 notes were left out: 2 on a looped clip's repeats.");
  });

  it("a take that left nothing out says nothing", async () => {
    const { bridge } = await renderApp();

    await act(async () => bridge.emitRecorded({ project: withTheTake, leftOut: "", beatbox: null }));

    expect(notice()).toBeNull();
  });
});

describe("leaving while recording", () => {
  const NEW = "{Meta>}n{/Meta}";
  const OPEN = "{Meta>}o{/Meta}";
  const newDialog = () => screen.queryByRole("dialog", { name: "New project" });

  for (const [how, keys] of [
    ["New", NEW],
    ["Open", OPEN],
  ] as const) {
    it(`${how} first keeps the take, then asks to save it`, async () => {
      const { bridge, user } = await renderApp();
      await user.keyboard("r");
      bridge.settledProject = { ...withTheTake, unsaved: true };

      await user.keyboard(keys);

      await waitFor(() => expect(unsavedPrompt()).not.toBeNull());
      expect(bridge.settleBeforeLeavingCalls).toBe(1);
      expect(newDialog()).toBeNull();
      expect(bridge.openCalls).toBe(0);
    });
  }

  it("New during the count-in keeps what there is before asking", async () => {
    const { bridge, user } = await renderApp();
    await engineReports(bridge, { playing: false, recording: false, countInBeat: 2 });

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(1);
  });

  it("New straight after R, before the engine says it records, still keeps the take first", async () => {
    const { bridge, user } = await renderApp();
    bridge.record = async (trackId: number) => {
      bridge.recordCalls.push(trackId);
      return "recording";
    };
    await user.keyboard("r");

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(1);
  });

  it("New while not recording asks nothing of the engine", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(0);
  });
});

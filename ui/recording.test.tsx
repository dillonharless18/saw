import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, ProjectView, TransportView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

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
  velocity: 90,
});
const withTheTake: ProjectView = { ...twoTracks, notes: [played(1, 0), played(2, 480), played(3, 960)] };

async function renderApp() {
  const bridge = createFakeBridge(twoTracks);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const transportButton = () => screen.getByRole("button", { name: /^(Play|Stop)$/ }).textContent;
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

  it("the Record button beside Play asks the same", async () => {
    const { bridge, user } = await renderApp();

    await user.click(recordButton());

    expect(bridge.recordCalls).toEqual([SYNTH]);
  });

  it("the toolbar says Recording in red and offers Stop while the engine says it records, and follows it back", async () => {
    const { bridge } = await renderApp();

    await engineReports(bridge, { playing: true, recording: true });
    const words = screen.getByText("Recording");
    expect(words.style.color).toBe("var(--recording)");
    expect(transportButton()).toBe("Stop");
    expect(recordButton().disabled).toBe(true);

    await engineReports(bridge, { playing: false, recording: false });
    expect(screen.queryByText("Recording")).toBeNull();
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(transportButton()).toBe("Play");
    expect(recordButton().disabled).toBe(false);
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

    await act(async () => bridge.emitRecorded(withTheTake));
    await user.keyboard("{Meta>}a{/Meta}");

    expect(screen.getByText("3 notes selected")).toBeTruthy();
    expect(row("Bass").getAttribute("aria-current")).toBeTruthy();
  });
});

import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ClipView, PeaksView, ProjectView, WaveformSource } from "./bridge";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { GUTTER, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const VOCALS = 2;
const TAKE = 7;
const OTHER_TAKE = 8;
const DEVICE_RATE = 48_000;
const FRAMES_A_PEAK = 256;
const BAR = emptyProject.ticksPerBar;

const take = (fileKey: number): WaveformSource => ({ fileKey, rate: DEVICE_RATE, sourceStartFrame: 0, firstFrame: 0, endFrame: 4 * DEVICE_RATE, framesATick: 25 });

const audioClip = (id: number, name: string, firstBar: number, fileKey: number): ClipView => ({
  ...clipOverBars(id, name, firstBar, 1, BAR),
  kind: "audio",
  waveform: take(fileKey),
});

const swelling: PeaksView = {
  peaksASecond: DEVICE_RATE / FRAMES_A_PEAK,
  lows: Array.from({ length: 750 }, (_, index) => -(index % 128)),
  highs: Array.from({ length: 750 }, (_, index) => index % 128),
};

function withVocals(clips: ClipView[]): ProjectView {
  return { ...emptyProject, tracks: [track(SYNTH, "Synth"), track(VOCALS, "Vocals", { sound: "audio", clips })] };
}

async function showingVocals(open: ProjectView) {
  const bridge = createFakeBridge(open);
  bridge.peaksOfFiles.set(TAKE, swelling);
  bridge.peaksOfFiles.set(OTHER_TAKE, swelling);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const user = userEvent.setup();
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));
  return { bridge, user };
}

const lane = () => screen.getByRole("region", { name: "Audio lane" });
const laneWaveforms = () => [...lane().querySelectorAll("path")].map((path) => path.getAttribute("d") ?? "");
const blockWaveform = (name: RegExp) => within(screen.getByRole("list", { name: "Clips" })).getByRole("listitem", { name }).querySelector("path")?.getAttribute("d") ?? "";

async function pinchIn() {
  await act(async () => {
    fireEvent.wheel(lane(), { deltaY: -200, ctrlKey: true, clientX: GUTTER + 100, clientY: 200 });
  });
}

describe("waveforms on audio clips", () => {
  it("are drawn in the audio lane and on the clip's block, from peaks asked for once", async () => {
    const { bridge } = await showingVocals(withVocals([audioClip(1, "Vox", 1, TAKE)]));

    await waitFor(() => expect(laneWaveforms()).toHaveLength(1));
    expect(laneWaveforms()[0]).toMatch(/^M0\.5 /);
    expect(blockWaveform(/^Vox/)).toMatch(/^M0\.5 /);
    expect(bridge.audioPeaksCalls).toEqual([TAKE]);
  });

  it("are redrawn at the new zoom without asking for the peaks again", async () => {
    const { bridge } = await showingVocals(withVocals([audioClip(1, "Vox", 1, TAKE)]));
    const before = laneWaveforms()[0];

    await pinchIn();

    expect(laneWaveforms()[0]).not.toBe(before);
    expect(laneWaveforms()[0]).not.toBe("");
    expect(bridge.audioPeaksCalls).toEqual([TAKE]);
  });

  it("ask once for a file two clips play, and once for each other file", async () => {
    const { bridge } = await showingVocals(withVocals([audioClip(1, "Vox", 1, TAKE), audioClip(2, "Vox again", 2, TAKE), audioClip(3, "Backing", 3, OTHER_TAKE)]));

    await waitFor(() => expect(laneWaveforms()).toHaveLength(3));
    expect([...bridge.audioPeaksCalls].sort((a, b) => a - b)).toEqual([TAKE, OTHER_TAKE]);
  });

  it("are not asked for again on going to another track and back", async () => {
    const { bridge, user } = await showingVocals(withVocals([audioClip(1, "Vox", 1, TAKE)]));
    const tracks = within(screen.getByRole("navigation", { name: "Tracks" }));

    await user.click(tracks.getByRole("button", { name: "Synth" }));
    await user.click(tracks.getByRole("button", { name: "Vocals" }));

    expect(laneWaveforms()).toHaveLength(1);
    expect(bridge.audioPeaksCalls).toEqual([TAKE]);
  });

  it("are asked for again, once the clips shown change, for a file that had no peaks yet", async () => {
    const bridge = createFakeBridge(withVocals([audioClip(1, "Vox", 1, TAKE)]));
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup();
    const tracks = within(screen.getByRole("navigation", { name: "Tracks" }));
    await user.click(tracks.getByRole("button", { name: "Vocals" }));
    bridge.peaksOfFiles.set(TAKE, swelling);

    await user.click(tracks.getByRole("button", { name: "Synth" }));
    await user.click(tracks.getByRole("button", { name: "Vocals" }));

    expect(bridge.audioPeaksCalls).toEqual([TAKE, TAKE]);
    await waitFor(() => expect(laneWaveforms()).toHaveLength(1));
  });

  it("are not drawn for a clip whose audio is missing", async () => {
    const { bridge } = await showingVocals(withVocals([{ ...audioClip(1, "Vox", 1, TAKE), kind: "missingAudio", waveform: null }]));

    expect(laneWaveforms()).toEqual([]);
    expect(blockWaveform(/^Vox/)).toBe("");
    expect(bridge.audioPeaksCalls).toEqual([]);
  });
});

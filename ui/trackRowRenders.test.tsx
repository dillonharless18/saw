import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import { overviewBlocks } from "./pianoRoll/clipBlocks";
import { openScene } from "./preview/openScene";
import { previewProps } from "./preview/previewProps";
import { sceneNamed, type Scene } from "./preview/scenes";
import { renderLoaded } from "./testing/renderLoaded";
import { useFixedRollSize } from "./testing/rollFixture";
import { TrackMix } from "./trackMixControls";

vi.mock("./trackMixControls", async (actualModule) => {
  const actual = await actualModule<typeof import("./trackMixControls")>();
  return { ...actual, TrackMix: vi.fn(actual.TrackMix) };
});

vi.mock("./pianoRoll/clipBlocks", async (actualModule) => {
  const actual = await actualModule<typeof import("./pianoRoll/clipBlocks")>();
  return { ...actual, overviewBlocks: vi.fn(actual.overviewBlocks) };
});

beforeEach(useFixedRollSize);
afterEach(cleanup);

const scene = sceneNamed("song-map") as Scene;

const trackHolding = (clipId: number) => scene.project.tracks.find((track) => track.clips.some((clip) => clip.id === clipId))?.name;

const redrawn = () => ({
  rows: new Set(vi.mocked(TrackMix).mock.calls.map(([props]) => props.track.name)),
  lanes: new Set(vi.mocked(overviewBlocks).mock.calls.map(([clips]) => trackHolding(clips[0].id))),
});

async function showSong() {
  const props = previewProps(scene);
  await renderLoaded(<App {...props} />);
  await openScene(scene, props.bridge);
  vi.mocked(TrackMix).mockClear();
  vi.mocked(overviewBlocks).mockClear();
}

describe("a click on one track of a song", () => {
  it("draws again only the track list's rows and the song map's lanes of the track shown before and the track clicked", async () => {
    await showSong();
    const bass = screen.getByRole("button", { name: "Bass" });
    await act(async () => fireEvent.click(bass));
    await waitFor(() => expect(bass.getAttribute("aria-current")).toBe("true"));
    expect(redrawn()).toEqual({ rows: new Set(["Keys", "Bass"]), lanes: new Set(["Keys", "Bass"]) });
  });

  it("draws again only the row of the track muted, and no lane", async () => {
    await showSong();
    const mute = screen.getByRole("button", { name: "Pad: mute" });
    await act(async () => fireEvent.click(mute));
    await waitFor(() => expect(mute.getAttribute("aria-pressed")).toBe("true"));
    expect(redrawn()).toEqual({ rows: new Set(["Pad"]), lanes: new Set() });
  });
});

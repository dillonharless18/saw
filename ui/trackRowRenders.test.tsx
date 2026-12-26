import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

vi.mock("./trackMixControls", async (actualModule) => {
  const actual = await actualModule<typeof import("./trackMixControls")>();
  return { ...actual, TrackMix: vi.fn(actual.TrackMix) };
});

vi.mock("./pianoRoll/clipBlocks", async (actualModule) => {
  const actual = await actualModule<typeof import("./pianoRoll/clipBlocks")>();
  return { ...actual, overviewBlocks: vi.fn(actual.overviewBlocks) };
});

const freshlyLoaded = async () => {
  vi.resetModules();
  return {
    App: (await import("./App")).default,
    TrackMix: vi.mocked((await import("./trackMixControls")).TrackMix),
    overviewBlocks: vi.mocked((await import("./pianoRoll/clipBlocks")).overviewBlocks),
    openScene: (await import("./preview/openScene")).openScene,
    previewProps: (await import("./preview/previewProps")).previewProps,
    sceneNamed: (await import("./preview/scenes")).sceneNamed,
    renderLoaded: (await import("./testing/renderLoaded")).renderLoaded,
    useFixedRollSize: (await import("./testing/rollFixture")).useFixedRollSize,
  };
};

let loaded: Awaited<ReturnType<typeof freshlyLoaded>>;

beforeAll(async () => {
  loaded = await freshlyLoaded();
});
afterEach(cleanup);

const SCENE = "song-map";

const trackHolding = (clipId: number) => loaded.sceneNamed(SCENE)?.project.tracks.find((track) => track.clips.some((clip) => clip.id === clipId))?.name;

const redrawn = () => ({
  rows: new Set(loaded.TrackMix.mock.calls.map(([props]) => props.track.name)),
  lanes: new Set(loaded.overviewBlocks.mock.calls.map(([clips]) => trackHolding(clips[0].id))),
});

async function showSong() {
  const { App, openScene, previewProps, sceneNamed, renderLoaded, useFixedRollSize, TrackMix, overviewBlocks } = loaded;
  // oxlint-disable-next-line react-hooks/rules-of-hooks -- a test setup helper named like a hook, not a React hook
  useFixedRollSize();
  const scene = sceneNamed(SCENE);
  if (scene === null) throw new Error(`no scene ${SCENE}`);
  const props = previewProps(scene);
  await renderLoaded(<App {...props} />);
  await openScene(scene, props.bridge);
  expect(TrackMix).toHaveBeenCalled();
  TrackMix.mockClear();
  overviewBlocks.mockClear();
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

import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ClipKind, ProjectView } from "./bridge";
import { overviewBlock as inOverviewOf } from "./testing/clipsOverview";
import { blockNamed, blocksInTheStrip } from "./testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const SYNTH = 1;
const BASS = 2;
const VERSE = 11;
const CHORUS = 12;
const BASSLINE = 21;
const song: ProjectView = {
  ...emptyProject,
  clipsShown: true,
  tracks: [
    track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR), clipOverBars(CHORUS, "Chorus", 2, 1, BAR)] }),
    track(BASS, "Bass", { clips: [clipOverBars(BASSLINE, "Bassline", 2, 1, BAR)] }),
  ],
};

const VOCALS = 3;
const VOX = 31;

const withVocals = (kind: ClipKind): ProjectView => ({
  ...song,
  tracks: [...song.tracks, track(VOCALS, "Vocals", { sound: "audio", clips: [{ ...clipOverBars(VOX, "Vox", 1, 1, BAR), kind }] })],
});

async function clickInOverview(track: string, clip: string) {
  await act(async () => {
    fireEvent.click(inOverviewOf(track, clip));
  });
}

const trackShowing = () => screen.getByRole("navigation", { name: "Tracks" }).querySelector("[aria-current='true'].track")?.textContent;
const stripNames = () => blocksInTheStrip().map((block) => block.getAttribute("aria-label"));
const isSelected = (block: HTMLElement) => block.getAttribute("aria-current") === "true";
const selectedInStrip = () =>
  blocksInTheStrip()
    .filter(isSelected)
    .map((block) => block.getAttribute("aria-label"));

describe("the clips overview in the track list", () => {
  it("shows another track in the editor with the clicked clip selected", async () => {
    await renderLoaded(<App bridge={createFakeBridge(song)} />);
    expect(trackShowing()).toBe("Synth");

    await clickInOverview("Bass", "Bassline");

    expect(trackShowing()).toBe("Bass");
    expect(stripNames()).toEqual(["Bassline, bar 2"]);
    expect(selectedInStrip()).toEqual(["Bassline, bar 2"]);
    expect(inOverviewOf("Bass", "Bassline").getAttribute("aria-current")).toBe("true");
  });

  it("selects the clicked clip on the track already showing", async () => {
    await renderLoaded(<App bridge={createFakeBridge(song)} />);

    await clickInOverview("Synth", "Chorus");

    expect(trackShowing()).toBe("Synth");
    expect(selectedInStrip()).toEqual(["Chorus, bar 2"]);
    expect(blockNamed("Verse").getAttribute("aria-current")).toBeNull();
  });

  it("marks an audio clip whose file is missing, in the overview and in the strip", async () => {
    await renderLoaded(<App bridge={createFakeBridge(withVocals("missingAudio"))} />);
    await clickInOverview("Vocals", "Vox");

    const inOverview = inOverviewOf("Vocals", "Vox");
    const inStrip = blockNamed("Vox");

    for (const block of [inOverview, inStrip]) {
      expect(block.getAttribute("aria-label")).toBe("Vox, bar 1: its audio file is missing");
      expect(block.classList.contains("is-missing")).toBe(true);
      expect(block.getAttribute("title")).toMatch(/^Its audio file is missing or cannot be read, so it is silent\./);
    }
  });

  it("does not mark an audio clip whose file is there", async () => {
    await renderLoaded(<App bridge={createFakeBridge(withVocals("audio"))} />);
    await clickInOverview("Vocals", "Vox");

    expect(blockNamed("Vox").getAttribute("aria-label")).toBe("Vox, bar 1");
    expect(blockNamed("Vox").classList.contains("is-missing")).toBe(false);
  });
});

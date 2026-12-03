import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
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
  tracks: [
    track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR), clipOverBars(CHORUS, "Chorus", 2, 1, BAR)] }),
    track(BASS, "Bass", { clips: [clipOverBars(BASSLINE, "Bassline", 2, 1, BAR)] }),
  ],
};

const inOverviewOf = (track: string, clip: string) =>
  within(screen.getByRole("list", { name: `${track}: clips` })).getByRole("button", { name: new RegExp(`^${clip},`) });

async function clickInOverview(track: string, clip: string) {
  await act(async () => {
    fireEvent.click(inOverviewOf(track, clip));
  });
}

const trackShowing = () => screen.getByRole("navigation", { name: "Tracks" }).querySelector("[aria-current='true'].track")?.textContent;
const stripNames = () => blocksInTheStrip().map((block) => block.getAttribute("aria-label"));
const selectedInStrip = () => blocksInTheStrip().filter((block) => block.getAttribute("aria-current") === "true").map((block) => block.getAttribute("aria-label"));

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
});

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { cleanup, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { askForBarOne, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blocksInTheStrip } from "../testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 4;
const SYNTH = 1;

const verseInBar1Only: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(1, "Verse", 1, 1, BAR)] })],
  notes: [],
};

const aNoteInBar3 = { pitch: 62, startTick: 2 * BAR + 480, durationTicks: 480, velocity: 100, lyric: "" };

const bars = (first: number, last: number) => ({ startTick: (first - 1) * BAR, endTick: last * BAR });

async function proposeOverTheGap(clips = [bars(2, 4)]) {
  const bridge = createFakeBridge(verseInBar1Only);
  bridge.nextProposal = { range: { startTick: BAR, endTick: BARS * BAR }, removed: [], added: [aNoteInBar3], clips };
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider(...PROPOSES_BAR_1)} />);
  const user = userEvent.setup();
  await askForBarOne(user);
  return user;
}

const proposedBlocks = () => blocksInTheStrip().filter((block) => block.classList.contains("is-proposed"));

describe("a clip Claude's proposal would make", () => {
  it("is drawn as a dashed block over the gap's bars while the proposal is open", async () => {
    await proposeOverTheGap();

    expect(proposedBlocks().map((block) => block.getAttribute("aria-label"))).toEqual(["Proposed clip, bars 2 to 4"]);
    expect(blocksInTheStrip().map((block) => block.getAttribute("aria-label"))).toEqual(["Verse, bar 1", "Proposed clip, bars 2 to 4"]);
  });

  it("is each clip the core says accept would make, however the part's notes lie", async () => {
    await proposeOverTheGap([bars(2, 2), bars(4, 4)]);

    expect(proposedBlocks().map((block) => block.getAttribute("aria-label"))).toEqual(["Proposed clip, bar 2", "Proposed clip, bar 4"]);
  });

  it("is nothing where the core says accept makes no clip", async () => {
    await proposeOverTheGap([]);

    expect(proposedBlocks()).toEqual([]);
  });

  it("goes when the proposal is rejected", async () => {
    const user = await proposeOverTheGap();
    expect(proposedBlocks()).toHaveLength(1);

    await user.click(within(proposalBar()).getByRole("button", { name: /Reject/ }));

    await waitFor(() => expect(proposedBlocks()).toEqual([]));
    expect(blocksInTheStrip().map((block) => block.getAttribute("aria-label"))).toEqual(["Verse, bar 1"]);
  });
});

describe("the look of a proposed clip", () => {
  const theme = readFileSync(join(__dirname, "../theme.css"), "utf8");
  const ruleFor = (selector: string) => theme.match(new RegExp(`${selector.replaceAll(".", "\\.")} \\{([^}]*)\\}`))?.[1] ?? "";

  it("has a dashed border and lets presses through to the strip", () => {
    expect(ruleFor(".clip-block.is-proposed")).toMatch(/border-style: dashed;/);
    expect(ruleFor(".clip-block.is-proposed")).toMatch(/pointer-events: none;/);
  });
});

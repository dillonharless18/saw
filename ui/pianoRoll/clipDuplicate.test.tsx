import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blocksInTheStrip, pressBlock } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GUTTER, low, onLow, pressKey, project, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const BARS = 8;
const VERSE = 1;
const CHORUS = 2;
const COPY = 3;
const startOfBar = (bar: number) => (bar - 1) * BAR;

const verseAndChorus = (clips = [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", 5, 2, BAR)], doneSteps: number[] = []): ProjectView => ({
  ...project,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips })],
  doneSteps,
});

const before = verseAndChorus();
const withCopyOfTheChorus = verseAndChorus(
  [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", 5, 2, BAR), clipOverBars(COPY, "Chorus", 7, 2, BAR)],
  [1],
);

const duplicateTheChorus = [{ type: "duplicateClip", clipId: CHORUS, startTick: startOfBar(7) }];
const pressDuplicate = () => pressKey("d", { metaKey: true });
const onLowInEightBars = { ...onLow, clientX: GUTTER + 10 };

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(before);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

describe("duplicating a clip with ⌘D", () => {
  it("sends one duplicate of the selected clip, to start straight after it", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Chorus");

    const event = await pressDuplicate();

    expect(bridge.commands).toEqual(duplicateTheChorus);
    expect(bridge.batches).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
  });

  it("selects the copy once it is made, so the next ⌘D copies the copy", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: withCopyOfTheChorus, notes: [] });
    await pressBlock("Chorus");

    await pressDuplicate();
    await pressDuplicate();

    const [, original, copy] = blocksInTheStrip();
    expect(copy.getAttribute("aria-label")).toBe("Chorus, bars 7 to 8");
    expect(copy.getAttribute("aria-current")).not.toBeNull();
    expect(original.getAttribute("aria-current")).toBeNull();
    expect(bridge.commands).toEqual([...duplicateTheChorus, { type: "duplicateClip", clipId: COPY, startTick: startOfBar(9) }]);
  });

  it("says the core's refusal", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw new Error("the project is 8 bars long, so a clip cannot start at bar 9");
    };
    await pressBlock("Chorus");

    await pressDuplicate();

    expect(await screen.findByText("Could not duplicate the clip: the project is 8 bars long, so a clip cannot start at bar 9")).toBeTruthy();
  });

  it("duplicates the notes instead once a note is clicked after the clip", async () => {
    const { bridge, canvas } = await renderApp();
    await pressBlock("Chorus");
    await click(canvas, onLowInEightBars);

    await pressDuplicate();

    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(bridge.batches).toEqual([
      [{ type: "addNote", trackId: 1, pitch: low.pitch, startTick: low.startTick + low.durationTicks, durationTicks: low.durationTicks, velocity: low.velocity }],
    ]);
  });
});

describe("duplicating a clip with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    await pressBlock("Chorus");

    await pressDuplicate();
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blocksInTheStrip()).toHaveLength(2);
  });

  it("makes the copy on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, withCopyOfTheChorus);
    await pressBlock("Chorus");

    await pressDuplicate();
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "duplicateClip")).toEqual(duplicateTheChorus);
    await expectSetAsideByAnEdit(card);
  });
});

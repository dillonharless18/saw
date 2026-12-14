import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blockNamed, pressBlock } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GRID_STEP, GUTTER, low, onLow, pressKey, project, ref, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const BARS = 8;
const VERSE = 1;
const CHORUS = 2;
const startOfBar = (bar: number) => (bar - 1) * BAR;

const withChorusAt = (chorusFirstBar: number, doneSteps: number[] = []): ProjectView => ({
  ...project,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", chorusFirstBar, 2, BAR)] })],
  doneSteps,
});

const onLowInEightBars = { ...onLow, clientX: GUTTER + 10 };

const chorusAtBar5 = withChorusAt(5);
const chorusMovedToBar6 = withChorusAt(6, [1]);

const moveTheChorusTo = (bar: number) => [{ type: "moveClip", clipId: CHORUS, startTick: startOfBar(bar) }];

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(chorusAtBar5);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

describe("nudging a clip with the arrows", () => {
  it("sends one move of the selected clip at bar 5 to bar 6 on the right arrow", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Chorus");

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual(moveTheChorusTo(6));
    expect(bridge.batches).toEqual([]);
  });

  it("sends one move to bar 4 on the left arrow", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Chorus");

    await pressKey("ArrowLeft");

    expect(bridge.commands).toEqual(moveTheChorusTo(4));
  });

  it("sends nothing for a nudge that would reach bar 0, and says why", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Verse");

    await pressKey("ArrowLeft");

    expect(bridge.commands).toEqual([]);
    expect(await screen.findByText("Could not move the clip: it starts in bar 1, so it cannot move a bar earlier.")).toBeTruthy();
  });

  it("keeps the clip selected after the move, so the next press nudges it again", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: chorusMovedToBar6, notes: [] });
    await pressBlock("Chorus");

    await pressKey("ArrowRight");
    await pressKey("ArrowRight");

    expect(blockNamed("Chorus").getAttribute("aria-current")).not.toBeNull();
    expect(bridge.commands).toEqual([...moveTheChorusTo(6), ...moveTheChorusTo(7)]);
  });

  it("moves the notes instead once a note is clicked after the clip", async () => {
    const { bridge, canvas } = await renderApp();
    await pressBlock("Chorus");
    await click(canvas, onLowInEightBars);

    await pressKey("ArrowRight");

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(low)], deltaTicks: GRID_STEP, deltaPitch: 0 }]);
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
  });
});

describe("nudging a clip with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    await openBarOneProposal(user);
    await pressBlock("Chorus");

    await pressKey("ArrowRight");
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blockNamed("Chorus").getAttribute("aria-label")).toBe("Chorus, bars 5 to 6");
  });

  it("makes the move on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, chorusMovedToBar6);
    await pressBlock("Chorus");

    await pressKey("ArrowRight");
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "moveClip")).toEqual(moveTheChorusTo(6));
    await expectSetAsideByAnEdit(card);
  });
});

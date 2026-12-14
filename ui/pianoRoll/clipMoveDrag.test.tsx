import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blockNamed, blocksInTheStrip, letGoAt, moveThePointerTo, pressInTheStrip } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pinchOver, pressKey, sentOfType, tickANoteIsAddedAt, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const VERSE = 1;
const CHORUS = 2;
const IN_THE_VERSE = GUTTER + 10;
const IN_THE_CHORUS = GUTTER + 4 * PX_PER_BAR + 10;
const A_QUARTER_OF_THE_WAY = 192;
const NOT_QUITE_TWO_BARS_LEFT = -1.8 * PX_PER_BAR;
const TOO_LITTLE_TO_BE_A_DRAG = 2;
const REFUSED = "the clip \"Chorus\" on \"Synth\" cannot move to bars 3 to 4";

const clipsAt = (chorusFirstBar: number) => [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", chorusFirstBar, 2, BAR)];

const withChorusAt = (chorusFirstBar: number, doneSteps: number[] = []): ProjectView => ({
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: clipsAt(chorusFirstBar) })],
  doneSteps,
});

const verseThenChorusAtBar5 = withChorusAt(5);
const chorusMovedToBar3 = withChorusAt(3, [1]);

const barsOfTheChorus = () => blockNamed("Chorus").getAttribute("aria-label");

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseThenChorusAtBar5);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const pressTheBlock = (name: string, from: number) => pressInTheStrip(blockNamed(name), from);

const pressTheChorus = () => pressTheBlock("Chorus", IN_THE_CHORUS);

const moveThePointerBy = (travel: number, from = IN_THE_CHORUS) => moveThePointerTo(from + travel);

const letGoAfter = (travel: number, from = IN_THE_CHORUS) => letGoAt(from + travel);

async function dragTheChorusBy(travel: number) {
  await pressTheChorus();
  await moveThePointerBy(travel);
  await letGoAfter(travel);
}

async function dragTheVerseBy(travel: number) {
  await pressTheBlock("Verse", IN_THE_VERSE);
  await moveThePointerBy(travel, IN_THE_VERSE);
  await letGoAfter(travel, IN_THE_VERSE);
}

describe("moving a clip by dragging its block", () => {
  it("marks only the block being moved, and only until it is let go", async () => {
    await renderApp();
    await pressTheChorus();

    await moveThePointerBy(NOT_QUITE_TWO_BARS_LEFT);

    expect(blockNamed("Chorus").classList.contains("is-moving")).toBe(true);
    expect(blockNamed("Verse").classList.contains("is-moving")).toBe(false);
    await letGoAfter(NOT_QUITE_TWO_BARS_LEFT);
    expect(blockNamed("Chorus").classList.contains("is-moving")).toBe(false);
  });

  it("sends one move, to the nearest whole bar", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusBy(NOT_QUITE_TWO_BARS_LEFT);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: 2 * BAR }]);
    expect(bridge.batches).toEqual([]);
  });

  it("draws the block at the bars it would move to while it is dragged", async () => {
    await renderApp();
    await pressTheChorus();

    await moveThePointerBy(NOT_QUITE_TWO_BARS_LEFT);

    expect(barsOfTheChorus()).toBe("Chorus, bars 3 to 4");
  });

  it("draws what the core answers with once dropped", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: chorusMovedToBar3, notes: [] });

    await dragTheChorusBy(NOT_QUITE_TWO_BARS_LEFT);

    expect(barsOfTheChorus()).toBe("Chorus, bars 3 to 4");
  });

  it("sends nothing on Escape mid-drag, and the block goes back", async () => {
    const { bridge } = await renderApp();
    await pressTheChorus();
    await moveThePointerBy(NOT_QUITE_TWO_BARS_LEFT);

    await pressKey("Escape");
    await letGoAfter(NOT_QUITE_TWO_BARS_LEFT);

    expect(bridge.commands).toEqual([]);
    expect(barsOfTheChorus()).toBe("Chorus, bars 5 to 6");
  });

  it("ignores the wheel mid-drag, and heeds it again after the drop", async () => {
    const { bridge, canvas } = await renderApp();
    await pressTheChorus();
    await moveThePointerBy(NOT_QUITE_TWO_BARS_LEFT);

    const leftToThePage = await pinchOver(canvas);
    await letGoAfter(NOT_QUITE_TWO_BARS_LEFT);

    expect(leftToThePage).toBe(false);
    expect(sentOfType(bridge, "moveClip")).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: 2 * BAR }]);
    expect(await tickANoteIsAddedAt(bridge, canvas, A_QUARTER_OF_THE_WAY)).toBe(2 * BAR);

    await pinchOver(canvas);

    expect(await tickANoteIsAddedAt(bridge, canvas, A_QUARTER_OF_THE_WAY)).toBeGreaterThan(2 * BAR);
  });

  it("sends the move for a drop onto another clip's end, which the core cuts", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusBy(-3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: BAR }]);
  });

  it("sends the move for a drop over another clip's start, which the core trims", async () => {
    const { bridge } = await renderApp();

    await dragTheVerseBy(3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: VERSE, startTick: 3 * BAR }]);
  });

  it("heeds the wheel again after Escape", async () => {
    const { bridge, canvas } = await renderApp();
    await pressTheChorus();
    await moveThePointerBy(NOT_QUITE_TWO_BARS_LEFT);
    await pressKey("Escape");

    await pinchOver(canvas);

    expect(await tickANoteIsAddedAt(bridge, canvas, A_QUARTER_OF_THE_WAY)).toBeGreaterThan(2 * BAR);
  });

  it("sends nothing for a drop on its own bars", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusBy(0.4 * PX_PER_BAR);

    expect(bridge.commands).toEqual([]);
  });

  it("sends nothing for a press that hardly moves, and selects the clip", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusBy(TOO_LITTLE_TO_BE_A_DRAG);

    expect(bridge.commands).toEqual([]);
    expect(blockNamed("Chorus").getAttribute("aria-current")).toBe("true");
  });

  it("says why when the core refuses the move", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSED;
    };

    await dragTheChorusBy(NOT_QUITE_TWO_BARS_LEFT);

    expect(await screen.findByText(`Could not move the clip: ${REFUSED}`)).toBeTruthy();
  });
});

describe("moving a clip by hand with a proposal open", () => {
  it("asks at the drop, and on Cancel sends nothing and leaves the clip and the proposal as they were", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    await openBarOneProposal(user);

    await dragTheChorusBy(NOT_QUITE_TWO_BARS_LEFT);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(barsOfTheChorus()).toBe("Chorus, bars 5 to 6");
    expect(blocksInTheStrip()).toHaveLength(2);
  });

  it("makes the move on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, chorusMovedToBar3);

    await dragTheChorusBy(NOT_QUITE_TWO_BARS_LEFT);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "moveClip")).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: 2 * BAR }]);
    await expectSetAsideByAnEdit(card);
  });
});

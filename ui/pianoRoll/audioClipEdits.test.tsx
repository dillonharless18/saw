import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipView, ProjectView } from "../bridge";
import { openBarOneProposal, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blockNamed, letGoAt, moveThePointerTo, pressBlock, pressInTheStrip } from "../testing/clipStrip";
import { discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pressKey, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const SYNTH = 1;
const VOCALS = 2;
const VERSE_TAKE = 1;
const CHORUS_TAKE = 2;
const IN_THE_CHORUS_TAKE = GUTTER + 4 * PX_PER_BAR + 10;

const audioOverBars = (id: number, name: string, firstBar: number, bars: number): ClipView => ({ ...clipOverBars(id, name, firstBar, bars, BAR), kind: "audio" });

const synthAndTwoTakes: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [
    track(SYNTH, "Synth"),
    track(VOCALS, "Vocals", { sound: "audio", clips: [audioOverBars(VERSE_TAKE, "Verse take", 1, 2), audioOverBars(CHORUS_TAKE, "Chorus take", 5, 2)] }),
  ],
};

async function withAProposalOpenShowingVocals() {
  const bridge = createFakeBridge(synthAndTwoTakes);
  const provider = createScriptedProvider(...PROPOSES_BAR_1);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  const card = await openBarOneProposal(user);
  bridge.respond = () => ({ project: { ...synthAndTwoTakes, proposal: bridge.openProposal }, notes: [] });
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));
  return { bridge, card, user };
}

const stillOpen = (card: HTMLElement) => within(card).getByRole("button", { name: "Accept" });

describe("an audio clip with a proposal open", () => {
  it("is deleted without asking, and the proposal stays open", async () => {
    const { bridge, card } = await withAProposalOpenShowingVocals();
    await pressBlock("Chorus take");

    await pressKey("Delete");

    const deleted = { type: "deleteClip", clipId: CHORUS_TAKE };
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: deleted }]);
    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "deleteClip")).toEqual([deleted]);
    expect(stillOpen(card)).toBeTruthy();
  });

  it("is moved by dragging its block without asking, and the proposal stays open", async () => {
    const { bridge, card } = await withAProposalOpenShowingVocals();
    const twoBarsLeft = IN_THE_CHORUS_TAKE - 2 * PX_PER_BAR;

    await pressInTheStrip(blockNamed("Chorus take"), IN_THE_CHORUS_TAKE);
    await moveThePointerTo(twoBarsLeft);
    await letGoAt(twoBarsLeft);

    const moved = { type: "moveClip", clipId: CHORUS_TAKE, startTick: 2 * BAR };
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: moved }]);
    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "moveClip")).toEqual([moved]);
    expect(stillOpen(card)).toBeTruthy();
  });

  it("is duplicated with ⌘D without asking, and the proposal stays open", async () => {
    const { bridge, card } = await withAProposalOpenShowingVocals();
    await pressBlock("Chorus take");

    await pressKey("d", { metaKey: true });

    const duplicated = { type: "duplicateClip", clipId: CHORUS_TAKE, startTick: 6 * BAR };
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: duplicated }]);
    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "duplicateClip")).toEqual([duplicated]);
    expect(stillOpen(card)).toBeTruthy();
  });

  it("is renamed with a double-click without asking, and the proposal stays open", async () => {
    const { bridge, card, user } = await withAProposalOpenShowingVocals();
    await user.dblClick(blockNamed("Chorus take"));
    const box = screen.getByRole("textbox", { name: "Clip name" });

    await user.clear(box);
    await user.type(box, "Chorus double{Enter}");

    const renamed = { type: "renameClip", clipId: CHORUS_TAKE, name: "Chorus double" };
    await waitFor(() => expect(sentOfType(bridge, "renameClip")).toEqual([renamed]));
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: renamed }]);
    expect(discardPrompt()).toBeNull();
    expect(stillOpen(card)).toBeTruthy();
  });
});

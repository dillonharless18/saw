import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blocksInTheStrip, pressBlock } from "../testing/clipStrip";
import { answerDiscardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, FIXED_ROLL_WIDTH, GUTTER, pressKey, project, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const VERSE = 1;
const SECOND_PART = 2;
const BARS = 4;
const fourBars = { ...project, lengthBars: BARS, lengthTicks: BARS * BAR, cycleRange: { startTick: 0, endTick: BARS * BAR } };
const oneVerse: ProjectView = { ...fourBars, tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, BARS, BAR)] })] };
const splitInTwo: ProjectView = {
  ...fourBars,
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(SECOND_PART, "Verse", 3, 2, BAR)] })],
  doneSteps: [1],
};
const INSIDE_BAR_3 = 2 * BAR + BAR / 4;
const BAR_3 = 2 * BAR;
const BAR_PX = (FIXED_ROLL_WIDTH - GUTTER) / BARS;
const BAR_3_LINE_PX = 2 * BAR_PX;
const A_HAIR_PAST_PX = 2;
const REFUSAL = 'the clip "Verse" on "Synth" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 4.';

async function playheadAt(bridge: ReturnType<typeof createFakeBridge>, tick: number) {
  await act(async () => bridge.emitPlayhead(tick));
}

async function renderApp(start: ProjectView = oneVerse, scripts: Script[] = []) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

describe("splitting a clip by hand", () => {
  it("sends one split of the selected clip at the bar line at or before the playhead on ⌘T", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Verse");
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });

    expect(sentOfType(bridge, "splitClip")).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
    expect(bridge.batches).toEqual([]);
  });

  it("splits at bar 3 after a ruler click on bar 3's line, once the engine reports the tick it was sent to", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Verse");
    await click(screen.getByLabelText("Ruler"), { clientX: GUTTER + BAR_3_LINE_PX + A_HAIR_PAST_PX });
    expect(bridge.seekCalls).toEqual([BAR_3]);
    await playheadAt(bridge, BAR_3);

    await pressKey("t", { metaKey: true });

    expect(sentOfType(bridge, "splitClip")).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
  });

  it("sends nothing on ⌘T with no clip selected", async () => {
    const { bridge } = await renderApp();
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });

    expect(bridge.commands).toEqual([]);
  });

  it("draws the two parts the core answers with as two blocks, and keeps the first selected", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: splitInTwo, notes: [] });
    await pressBlock("Verse");
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });

    await waitFor(() => expect(blocksInTheStrip()).toHaveLength(2));
    expect(blocksInTheStrip().map((each) => each.getAttribute("aria-label")?.split(",")[0])).toEqual(["Verse", "Verse"]);
    expect(blocksInTheStrip().map((each) => each.getAttribute("aria-current"))).toEqual(["true", null]);
  });

  it("says why when the core refuses the split, naming the bars", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSAL;
    };
    await pressBlock("Verse");

    await pressKey("t", { metaKey: true });

    expect(await screen.findByText(`Could not split the clip: ${REFUSAL}`)).toBeTruthy();
    expect(sentOfType(bridge, "splitClip")).toEqual([{ type: "splitClip", clipId: VERSE, bar: 1 }]);
  });
});

describe("splitting a looped clip by hand", () => {
  it("sends the split with the playhead in its repeats and shows the core's refusal, which says to unloop first", async () => {
    const looped = { ...clipOverBars(VERSE, "Verse", 1, 2, BAR), loopEndTick: BARS * BAR };
    const { bridge } = await renderApp({ ...fourBars, tracks: [track(1, "Synth", { clips: [looped] })] });
    const refusal = 'bars 3 to 4 of "Synth" repeat bars 1 to 2 of "Verse", and a looped clip cannot be split: unloop "Verse" first';
    bridge.respond = () => {
      throw refusal;
    };
    await pressBlock("Verse");
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });

    expect(await screen.findByText(`Could not split the clip: ${refusal}`)).toBeTruthy();
    expect(sentOfType(bridge, "splitClip")).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
  });
});

describe("splitting a clip by hand with a proposal open", () => {
  it("asks first, sends the split through the gate on Discard proposal, and the proposal the core sets aside offers Bring back on its card", async () => {
    const { bridge, user } = await renderApp(oneVerse, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, splitInTwo);
    await pressBlock("Verse");
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "splitClip")).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
    await expectSetAsideByAnEdit(card);
  });
});

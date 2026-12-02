import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blockNamed, letGoAt, moveThePointerTo, pressInTheStrip } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pressKey, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const VERSE = 1;
const CHORUS = 2;
const AT_THE_VERSES_END = GUTTER + 2 * PX_PER_BAR - 2;
const IN_THE_VERSE = GUTTER + 10;
const NOT_QUITE_TWO_BARS_LATER = 1.6 * PX_PER_BAR;
const REFUSED = "the project is 8 bars long, so a clip cannot end at bar 9";

const project = (verseBars: number, doneSteps: number[] = []): ProjectView => ({
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, verseBars, BAR), clipOverBars(CHORUS, "Chorus", 5, 2, BAR)] })],
  doneSteps,
});

const verseOverBars1To2 = project(2);
const verseLengthenedTo4Bars = project(4, [1]);

const endHandleOf = (name: string) => within(blockNamed(name)).getByTitle("Drag to change where it ends.");

const barsOfTheVerse = () => blockNamed("Verse").getAttribute("aria-label");

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseOverBars1To2);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function dragTheVersesEndBy(travel: number) {
  await pressInTheStrip(endHandleOf("Verse"), AT_THE_VERSES_END);
  await moveThePointerTo(AT_THE_VERSES_END + travel);
  await letGoAt(AT_THE_VERSES_END + travel);
}

describe("resizing a clip by dragging its end", () => {
  it("sends one resize, to the nearest bar line", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, endTick: 4 * BAR }]);
  });

  it("sends a shorter end when dragged back", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(-PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, endTick: BAR }]);
  });

  it("sends the resize over the next clip's start, which the core trims", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, endTick: 5 * BAR }]);
  });

  it("draws the block to the bar it would end at while it is dragged, and selects it", async () => {
    await renderApp();
    await pressInTheStrip(endHandleOf("Verse"), AT_THE_VERSES_END);

    await moveThePointerTo(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);

    expect(barsOfTheVerse()).toBe("Verse, bars 1 to 4");
    expect(blockNamed("Verse").getAttribute("aria-current")).toBe("true");
  });

  it("draws what the core answers with once let go", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: verseLengthenedTo4Bars, notes: [] });

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);

    expect(barsOfTheVerse()).toBe("Verse, bars 1 to 4");
  });

  it("sends nothing on Escape mid-drag, and the block goes back", async () => {
    const { bridge } = await renderApp();
    await pressInTheStrip(endHandleOf("Verse"), AT_THE_VERSES_END);
    await moveThePointerTo(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);

    await pressKey("Escape");
    await letGoAt(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);

    expect(bridge.commands).toEqual([]);
    expect(barsOfTheVerse()).toBe("Verse, bars 1 to 2");
  });

  it("sends nothing when let go at the bar line it already ends at", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(0.4 * PX_PER_BAR);

    expect(bridge.commands).toEqual([]);
  });

  it("still moves the clip when the body is dragged", async () => {
    const { bridge } = await renderApp();

    await pressInTheStrip(blockNamed("Verse"), IN_THE_VERSE);
    await moveThePointerTo(IN_THE_VERSE + PX_PER_BAR);
    await letGoAt(IN_THE_VERSE + PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: VERSE, startTick: BAR }]);
  });

  it("says why when the core refuses the resize", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSED;
    };

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);

    expect(await screen.findByText(`Could not resize the clip: ${REFUSED}`)).toBeTruthy();
  });
});

describe("the clip end's resize arrow", () => {
  it("shows only over the lower half of the block's right edge", async () => {
    await renderApp();

    const handle = endHandleOf("Verse") as HTMLElement;

    expect(handle.style.cursor).toBe("ew-resize");
    expect(handle.style.right).toBe("0px");
    expect(handle.style.bottom).toBe("0px");
    expect(handle.style.height).toBe("50%");
    expect(handle.style.top).toBe("");
    expect(blockNamed("Verse").style.cursor).not.toBe("ew-resize");
  });
});

describe("resizing a clip by hand with a proposal open", () => {
  it("asks on letting go, and on Cancel sends nothing and leaves the clip and the proposal as they were", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "resizeClip")).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(barsOfTheVerse()).toBe("Verse, bars 1 to 2");
  });

  it("makes the resize on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: verseLengthenedTo4Bars, notes: [] };
    };

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "resizeClip")).toEqual([{ type: "resizeClip", clipId: VERSE, endTick: 4 * BAR }]);
    await expectSetAsideByAnEdit(card);
  });
});

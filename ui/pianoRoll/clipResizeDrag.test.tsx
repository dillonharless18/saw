import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blockNamed, dragInTheStrip, letGoAt, moveThePointerTo, pressInTheStrip } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pressKey, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { DRAG_START_PX } from "./pointerDrag";
import { proposalBar } from "../testing/proposalBar";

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
const startHandleOf = (name: string) => within(blockNamed(name)).getByTitle("Drag to change where it starts.");
const AT_THE_CHORUS_START = GUTTER + 4 * PX_PER_BAR + 2;
const barsOfTheChorus = () => blockNamed("Chorus").getAttribute("aria-label");
const chorusTrimmedToBar6 = (): ProjectView => {
  const trimmed = project(2, [1]);
  const [synth] = trimmed.tracks;
  return { ...trimmed, tracks: [{ ...synth, clips: [synth.clips[0], clipOverBars(CHORUS, "Chorus", 6, 1, BAR)] }] };
};

const barsOfTheVerse = () => blockNamed("Verse").getAttribute("aria-label");

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseOverBars1To2);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function dragTheVersesEndBy(travel: number) {
  await dragInTheStrip(endHandleOf("Verse"), AT_THE_VERSES_END, AT_THE_VERSES_END + travel);
}

describe("resizing a clip by dragging its end", () => {
  it("marks only the block being resized, and only until it is let go", async () => {
    await renderApp();
    await pressInTheStrip(endHandleOf("Verse"), AT_THE_VERSES_END);

    await moveThePointerTo(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);

    expect(blockNamed("Verse").classList.contains("is-resizing")).toBe(true);
    expect(blockNamed("Chorus").classList.contains("is-resizing")).toBe(false);
    await letGoAt(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);
    expect(blockNamed("Verse").classList.contains("is-resizing")).toBe(false);
  });

  it("sends one resize, to the nearest bar line", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, startTick: 0, endTick: 4 * BAR }]);
  });

  it("sends a shorter end when dragged back", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(-PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, startTick: 0, endTick: BAR }]);
  });

  it("sends the resize over the next clip's start, which the core trims", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesEndBy(3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: VERSE, startTick: 0, endTick: 5 * BAR }]);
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

    await dragInTheStrip(blockNamed("Verse"), IN_THE_VERSE, IN_THE_VERSE + PX_PER_BAR);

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

async function dragTheChorusStartBy(travel: number) {
  await dragInTheStrip(startHandleOf("Chorus"), AT_THE_CHORUS_START, AT_THE_CHORUS_START + travel);
}

describe("trimming a clip's start by dragging its left edge", () => {
  it("sends one resize with only the start changed, to the nearest bar line", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusStartBy(0.7 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: CHORUS, startTick: 5 * BAR, endTick: 6 * BAR }]);
  });

  it("sends an earlier start over the previous clip, which the core cuts", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusStartBy(-3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "resizeClip", clipId: CHORUS, startTick: BAR, endTick: 6 * BAR }]);
  });

  it("draws the block from the bar it would start at while it is dragged, and selects it", async () => {
    await renderApp();
    await pressInTheStrip(startHandleOf("Chorus"), AT_THE_CHORUS_START);

    await moveThePointerTo(AT_THE_CHORUS_START + 0.7 * PX_PER_BAR);

    expect(barsOfTheChorus()).toBe("Chorus, bar 6");
    expect(blockNamed("Chorus").getAttribute("aria-current")).toBe("true");
  });

  it("sends nothing on Escape mid-drag, and the block goes back", async () => {
    const { bridge } = await renderApp();
    await pressInTheStrip(startHandleOf("Chorus"), AT_THE_CHORUS_START);
    await moveThePointerTo(AT_THE_CHORUS_START + 0.7 * PX_PER_BAR);

    await pressKey("Escape");
    await letGoAt(AT_THE_CHORUS_START + 0.7 * PX_PER_BAR);

    expect(bridge.commands).toEqual([]);
    expect(barsOfTheChorus()).toBe("Chorus, bars 5 to 6");
  });

  it("sends nothing when let go at the bar line it already starts at", async () => {
    const { bridge } = await renderApp();

    await dragTheChorusStartBy(-0.4 * PX_PER_BAR);

    expect(bridge.commands).toEqual([]);
  });

  it("shows the resize arrow over the block's whole left edge", async () => {
    await renderApp();

    const handle = startHandleOf("Chorus") as HTMLElement;

    expect(handle.style.cursor).toBe("ew-resize");
    expect(handle.style.left).toBe("0px");
    expect(handle.style.top).toBe("0px");
    expect(handle.style.height).toBe("100%");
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
    await openBarOneProposal(user);

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "resizeClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(barsOfTheVerse()).toBe("Verse, bars 1 to 2");
  });

  it("makes the resize on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, verseLengthenedTo4Bars);

    await dragTheVersesEndBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "resizeClip")).toEqual([{ type: "resizeClip", clipId: VERSE, startTick: 0, endTick: 4 * BAR }]);
    await expectSetAsideByAnEdit(card);
  });
});

describe("trimming a clip's start by hand with a proposal open", () => {
  it("asks on letting go, and on Cancel sends nothing and leaves the clip and the proposal as they were", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    await openBarOneProposal(user);

    await dragTheChorusStartBy(0.7 * PX_PER_BAR);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "resizeClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(barsOfTheChorus()).toBe("Chorus, bars 5 to 6");
  });

  it("makes the trim on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, chorusTrimmedToBar6());

    await dragTheChorusStartBy(0.7 * PX_PER_BAR);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "resizeClip")).toEqual([{ type: "resizeClip", clipId: CHORUS, startTick: 5 * BAR, endTick: 6 * BAR }]);
    await expectSetAsideByAnEdit(card);
    expect(barsOfTheChorus()).toBe("Chorus, bar 6");
  });
});

describe("pressing the edge of a clip off a bar line", () => {
  const PICKUP = 3;
  const BEAT = BAR / 4;
  const pickup = { ...clipOverBars(PICKUP, "Pickup", 3, 2, BAR), startTick: 2 * BAR + BEAT, endTick: 4 * BAR + BEAT };
  const AT_THE_PICKUPS_START = GUTTER + (pickup.startTick / BAR) * PX_PER_BAR + 2;
  const AT_THE_PICKUPS_END = GUTTER + (pickup.endTick / BAR) * PX_PER_BAR - 2;
  const edges = [
    { edge: "start", handle: () => startHandleOf("Pickup"), at: AT_THE_PICKUPS_START },
    { edge: "end", handle: () => endHandleOf("Pickup"), at: AT_THE_PICKUPS_END },
  ];

  async function renderThePickup() {
    const bridge = createFakeBridge({ ...verseOverBars1To2, tracks: [track(1, "Synth", { clips: [pickup] })] });
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    return { bridge, asDrawn: blockNamed("Pickup").getAttribute("aria-label") };
  }

  for (const { edge, handle, at } of edges) {
    it(`sends nothing when its ${edge} is let go without moving`, async () => {
      const { bridge } = await renderThePickup();

      await dragInTheStrip(handle(), at, at);

      expect(bridge.commands).toEqual([]);
    });

    it(`sends nothing when its ${edge} is dragged away and let go back nearer where it was pressed than a drag starts, and draws it as it was`, async () => {
      const { bridge, asDrawn } = await renderThePickup();
      await pressInTheStrip(handle(), at);
      await moveThePointerTo(at - 0.7 * PX_PER_BAR);

      await moveThePointerTo(at + DRAG_START_PX - 1);
      const drawnBackThere = blockNamed("Pickup").getAttribute("aria-label");
      await letGoAt(at + DRAG_START_PX - 1);

      expect(drawnBackThere).toBe(asDrawn);
      expect(bridge.commands).toEqual([]);
    });
  }
});

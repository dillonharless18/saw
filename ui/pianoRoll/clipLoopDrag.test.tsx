import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipView, ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blockNamed, dragInTheStrip, letGoAt, moveThePointerTo, pressInTheStrip } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GUTTER, high, low, onLow, pressKey, project as rollProject, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const VERSE = 1;
const CHORUS = 2;
const AT_THE_VERSES_END = GUTTER + 2 * PX_PER_BAR - 2;
const NOT_QUITE_TWO_BARS_LATER = 1.6 * PX_PER_BAR;
const REFUSED = "the project is 8 bars long, so a clip cannot end at bar 9";

const looped = (clip: ClipView, toBar: number): ClipView => ({ ...clip, loopEndTick: toBar * BAR });

const project = (verse: ClipView, doneSteps: number[] = []): ProjectView => ({
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: [verse, clipOverBars(CHORUS, "Chorus", 5, 2, BAR)] })],
  doneSteps,
});

const verse = clipOverBars(VERSE, "Verse", 1, 2, BAR);
const verseUnlooped = project(verse);
const verseLoopedToBar4 = project(looped(verse, 4), [1]);

const loopHandleOf = (name: string) => within(blockNamed(name)).getByTitle("Drag to loop it.");
const repeatsOf = (name: string) => screen.queryByRole("listitem", { name: (label) => label.startsWith(`Repeats of “${name}”`) });

async function renderApp(start: ProjectView = verseUnlooped, scripts: Script[] = []) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function dragTheVersesCornerBy(travel: number) {
  await dragInTheStrip(loopHandleOf("Verse"), AT_THE_VERSES_END, AT_THE_VERSES_END + travel);
}

describe("looping a clip by dragging its corner", () => {
  it("marks only the block being looped, and only until it is let go", async () => {
    await renderApp();
    await pressInTheStrip(loopHandleOf("Verse"), AT_THE_VERSES_END);

    await moveThePointerTo(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);

    expect(blockNamed("Verse").classList.contains("is-looping")).toBe(true);
    expect(blockNamed("Chorus").classList.contains("is-looping")).toBe(false);
    await letGoAt(AT_THE_VERSES_END + NOT_QUITE_TWO_BARS_LATER);
    expect(blockNamed("Verse").classList.contains("is-looping")).toBe(false);
  });

  it("sends one loop, to the nearest bar line", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesCornerBy(NOT_QUITE_TWO_BARS_LATER);

    expect(bridge.commands).toEqual([{ type: "loopClip", clipId: VERSE, endTick: 4 * BAR }]);
  });

  it("draws the repeats faint after the clip once the core answers, and they are no clip of their own", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: verseLoopedToBar4, notes: [] });

    await dragTheVersesCornerBy(NOT_QUITE_TWO_BARS_LATER);

    const repeats = repeatsOf("Verse");
    expect(repeats?.getAttribute("aria-label")).toBe("Repeats of “Verse”, bars 3 to 4");
    expect(repeats?.className).toBe("clip-repeats");
    expect(blockNamed("Verse").getAttribute("aria-label")).toBe("Verse, bars 1 to 2");
  });

  it("stops at the next clip's start, and says so once the core has looped it", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: verseLoopedToBar4, notes: [] });

    await dragTheVersesCornerBy(5 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "loopClip", clipId: VERSE, endTick: 4 * BAR }]);
    expect(await screen.findByText("“Verse” loops to bar 4, where “Chorus” starts.")).toBeTruthy();
  });

  it("stops the loop when the corner is dragged back to the clip's end", async () => {
    const { bridge } = await renderApp(project(looped(verse, 4)));

    await dragTheVersesCornerBy(0.3 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "loopClip", clipId: VERSE, endTick: 2 * BAR }]);
  });

  it("sends nothing when let go where the loop already ends", async () => {
    const { bridge } = await renderApp();

    await dragTheVersesCornerBy(0.4 * PX_PER_BAR);

    expect(bridge.commands).toEqual([]);
  });

  it("says why when the core refuses the loop", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSED;
    };

    await dragTheVersesCornerBy(NOT_QUITE_TWO_BARS_LATER);

    expect(await screen.findByText(`Could not loop the clip: ${REFUSED}`)).toBeTruthy();
  });

  it("has its corner in the upper half of the block's right edge, over the resize handle in the lower half", async () => {
    await renderApp();

    const corner = loopHandleOf("Verse") as HTMLElement;

    expect([corner.style.right, corner.style.top, corner.style.height, corner.style.cursor]).toEqual(["0px", "0px", "50%", "alias"]);
    expect(corner.style.bottom).toBe("");
  });
});

describe("pressing a loop's repeats in the clip strip", () => {
  it("names the bars they repeat, and selects, moves and sends nothing", async () => {
    const { bridge } = await renderApp(project(looped(verse, 4)));
    const repeats = repeatsOf("Verse") as HTMLElement;

    await dragInTheStrip(repeats, GUTTER + 2.5 * PX_PER_BAR, GUTTER + 3.5 * PX_PER_BAR);

    expect(await screen.findByText("Bars 3 to 4 repeat bars 1 to 2 of “Verse”: change bars 1 to 2 to change every repeat, or unloop it first.")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
    expect(blockNamed("Verse").getAttribute("aria-current")).toBeNull();
  });
});

describe("looping a clip by hand with a proposal open", () => {
  it("asks on letting go, and on Cancel sends nothing and leaves the clip and the proposal as they were", async () => {
    const { bridge, user } = await renderApp(verseUnlooped, PROPOSES_BAR_1);
    await openBarOneProposal(user);

    await dragTheVersesCornerBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "loopClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(repeatsOf("Verse")).toBeNull();
  });

  it("makes the loop on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(verseUnlooped, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, verseLoopedToBar4);

    await dragTheVersesCornerBy(NOT_QUITE_TWO_BARS_LATER);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "loopClip")).toEqual([{ type: "loopClip", clipId: VERSE, endTick: 4 * BAR }]);
    await expectSetAsideByAnEdit(card);
  });
});

describe("a press or a paste on a loop's repeats", () => {
  const verseInBar1LoopedToBar2: ProjectView = {
    ...rollProject,
    tracks: [track(1, "Synth", { clips: [looped(clipOverBars(VERSE, "Verse", 1, 1, BAR), 2)] })],
    notes: [low, { ...high, startTick: BAR / 2 }],
  };

  it("in the note area, a press on one names the bars they repeat, and selects and sends nothing", async () => {
    const lowRepeated = { clipId: VERSE, trackId: 1, pitch: low.pitch, startTick: BAR, durationTicks: low.durationTicks, velocity: low.velocity };
    const bridge = createFakeBridge({ ...verseInBar1LoopedToBar2, repeats: [lowRepeated] });
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await click(canvas, { clientX: onLow.clientX + BAR / 10, clientY: onLow.clientY });

    expect(await screen.findByText("Bar 2 repeats bar 1 of \u201cVerse\u201d: change bar 1 to change every repeat, or unloop it first.")).toBeTruthy();
    expect(screen.queryByText(/notes? selected/)).toBeNull();
    expect(bridge.batches).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });

  it("shows the notice naming the bars they repeat, and sends nothing", async () => {
    const bridge = createFakeBridge(verseInBar1LoopedToBar2);
    const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await click(canvas, onLow);
    await pressKey("c", { metaKey: true });
    await act(() => bridge.emitPlayhead(BAR));
    await pressKey("v", { metaKey: true });

    expect(await screen.findByText("Could not paste: bar 2 repeats bar 1 of “Verse”: change bar 1 to change every repeat, or unloop it first.")).toBeTruthy();
    expect(bridge.batches).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });
});


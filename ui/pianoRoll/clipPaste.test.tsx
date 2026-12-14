import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blockNamed, blocksInTheStrip, pressBlock } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GUTTER, onLow, pressKey, project, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const BARS = 8;
const SYNTH = 1;
const LEAD = 2;
const DRUMS = 3;
const FILL = 11;
const COPY = 12;
const startOfBar = (bar: number) => (bar - 1) * BAR;
const onLowInEightBars = { ...onLow, clientX: GUTTER + 10 };

const onBars = (tracks: ProjectView["tracks"], doneSteps: number[] = []): ProjectView => ({
  ...project,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks,
  doneSteps,
});

const fill = clipOverBars(FILL, "Fill", 1, 2, BAR);
const fillOnTheSynth = onBars([
  track(SYNTH, "Synth", { clips: [fill] }),
  track(LEAD, "Lead", { clips: [] }),
  track(DRUMS, "Drums", { sound: "drums", clips: [] }),
]);
const pastedOnTheLead = onBars(
  [
    track(SYNTH, "Synth", { clips: [fill] }),
    track(LEAD, "Lead", { clips: [clipOverBars(COPY, "Fill", 5, 2, BAR)] }),
    track(DRUMS, "Drums", { sound: "drums", clips: [] }),
  ],
  [1],
);

const pastedOnTheSynth = onBars(
  [
    track(SYNTH, "Synth", { clips: [fill, clipOverBars(COPY, "Fill", 5, 2, BAR)] }),
    track(LEAD, "Lead", { clips: [] }),
    track(DRUMS, "Drums", { sound: "drums", clips: [] }),
  ],
  [1],
);

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(fillOnTheSynth);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const row = (name: string) => within(trackList()).getByRole("button", { name });
const pressCommand = (key: string) => pressKey(key, { metaKey: true });
const movePlayhead = (bridge: ReturnType<typeof createFakeBridge>, tick: number) => act(() => bridge.emitPlayhead(tick));

describe("copying and pasting a clip with ⌘C and ⌘V", () => {
  it("pastes one duplicate onto the track showing, at the start of the playhead's bar, and selects the copy", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: pastedOnTheLead, notes: [] });
    await pressBlock("Fill");
    await pressCommand("c");
    await user.click(row("Lead"));
    await movePlayhead(bridge, startOfBar(5) + BAR / 3);

    const event = await pressCommand("v");

    expect(bridge.commands).toEqual([{ type: "duplicateClip", clipId: FILL, startTick: startOfBar(5), toTrackId: LEAD }]);
    expect(bridge.batches).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
    const [copy] = blocksInTheStrip();
    expect(copy.getAttribute("aria-label")).toBe("Fill, bars 5 to 6");
    expect(copy.getAttribute("aria-current")).not.toBeNull();
  });

  it("pastes the same clip again wherever the playhead is", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Fill");
    await pressCommand("c");

    await movePlayhead(bridge, startOfBar(3));
    await pressCommand("v");
    await movePlayhead(bridge, startOfBar(7));
    await pressCommand("v");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([
      { type: "duplicateClip", clipId: FILL, startTick: startOfBar(3), toTrackId: SYNTH },
      { type: "duplicateClip", clipId: FILL, startTick: startOfBar(7), toTrackId: SYNTH },
    ]);
  });

  it("says why when a pitched clip is pasted onto a drum track, and nothing changes", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw new Error('the clip "Fill" holds notes that are not among the drum kit\'s pads, counting those hidden past its end, so it cannot go on the drum track "Drums"');
    };
    await pressBlock("Fill");
    await pressCommand("c");
    await user.click(row("Drums"));

    await pressCommand("v");

    expect(await screen.findByText(/^Could not paste the clip: the clip "Fill" holds notes that are not among the drum kit's pads/)).toBeTruthy();
    expect(blocksInTheStrip()).toEqual([]);
  });

  it("says so when the clip copied has been deleted since, sending nothing", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: onBars(fillOnTheSynth.tracks.map((t) => ({ ...t, clips: [] })), [1]), notes: [] });
    await pressBlock("Fill");
    await pressCommand("c");
    await pressKey("Delete");

    await pressCommand("v");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(screen.getByText("Could not paste the clip: the clip copied is no longer in the project")).toBeTruthy();
  });

  it("says so when it would land on itself, sending nothing", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Fill");
    await pressCommand("c");
    await movePlayhead(bridge, startOfBar(1) + BAR / 2);

    await pressCommand("v");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(screen.getByText("Could not paste the clip: it would land on itself; move the playhead to another bar")).toBeTruthy();
  });

  it("is let go when notes are copied after it, so ⌘V pastes the notes", async () => {
    const { bridge, canvas } = await renderApp();
    await pressBlock("Fill");
    await pressCommand("c");
    await click(canvas, onLowInEightBars);
    await pressCommand("c");

    await pressCommand("v");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(bridge.batches).toHaveLength(1);
  });
});

describe("pasting a clip with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    await openBarOneProposal(user);
    await pressBlock("Fill");
    await pressCommand("c");
    await movePlayhead(bridge, startOfBar(5));

    await pressCommand("v");
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blockNamed("Fill")).toBeTruthy();
  });

  it("pastes on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, pastedOnTheSynth);
    await pressBlock("Fill");
    await pressCommand("c");
    await movePlayhead(bridge, startOfBar(5));

    await pressCommand("v");
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([{ type: "duplicateClip", clipId: FILL, startTick: startOfBar(5), toTrackId: SYNTH }]);
    await expectSetAsideByAnEdit(card);
  });
});

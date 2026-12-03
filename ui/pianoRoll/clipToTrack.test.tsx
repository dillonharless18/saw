import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { AUDIO, type ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blockNamed } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const SYNTH = 1;
const LEAD = 2;
const DRUMS = 3;
const VOX = 4;
const FILL = 11;

const onBars = (tracks: ProjectView["tracks"]): ProjectView => ({
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks,
});

const fill = clipOverBars(FILL, "Fill", 5, 2, BAR);

const fillOnTheSynth = onBars([
  track(SYNTH, "Synth", { clips: [fill] }),
  track(LEAD, "Lead", { clips: [] }),
  track(DRUMS, "Drums", { sound: "drums", clips: [] }),
  track(VOX, "Vox", { sound: AUDIO, clips: [] }),
]);

const fillOnTheLead = { ...onBars(fillOnTheSynth.tracks.map((t) => ({ ...t, clips: t.id === LEAD ? [fill] : [] }))), doneSteps: [1] };

const COPY = 12;
const fillOnBoth = {
  ...onBars(fillOnTheSynth.tracks.map((t) => ({ ...t, clips: t.id === SYNTH ? [fill] : t.id === LEAD ? [{ ...fill, id: COPY }] : [] }))),
  doneSteps: [1],
};
const copyOfTheFill = { type: "duplicateClip", clipId: FILL, startTick: 4 * BAR, toTrackId: LEAD };

async function renderApp(project: ProjectView = fillOnTheSynth, scripts: Script[] = []) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

async function rightClickTheFill() {
  await act(async () => {
    fireEvent.contextMenu(blockNamed("Fill"), { clientX: 300, clientY: 30 });
  });
}

const menuItem = (menu: string, item: string) => within(screen.getByRole("menu", { name: menu })).getByRole("menuitem", { name: item });

async function chooseMoveToTrack(user: ReturnType<typeof userEvent.setup>) {
  await rightClickTheFill();
  await user.click(menuItem("Clip", "Move to track…"));
}

describe("moving a clip to another track by hand", () => {
  it("offers Move to track… on a right-click, listing only the other tracks that play notes", async () => {
    const { user } = await renderApp();

    await chooseMoveToTrack(user);

    const tracks = within(screen.getByRole("menu", { name: "Move to track" })).getAllByRole("menuitem");
    expect(tracks.map((item) => item.textContent)).toEqual(["Lead", "Drums"]);
  });

  it("sends a move with the track chosen, at the clip's own bars, and the menu closes", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: fillOnTheLead, notes: [] });

    await chooseMoveToTrack(user);
    await user.click(menuItem("Move to track", "Lead"));

    expect(sentOfType(bridge, "moveClip")).toEqual([{ type: "moveClip", clipId: FILL, startTick: 4 * BAR, toTrackId: LEAD }]);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("says why when the core refuses the move", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw new Error('the clip "Fill" holds notes that are not among the drum kit\'s pads');
    };

    await chooseMoveToTrack(user);
    await user.click(menuItem("Move to track", "Drums"));

    expect(await screen.findByText(/^Could not move the clip: the clip "Fill" holds notes that are not among the drum kit's pads/)).toBeTruthy();
  });

  it("closes on Escape, sending nothing", async () => {
    const { bridge, user } = await renderApp();
    await rightClickTheFill();

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("menu")).toBeNull();
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
  });

  it("cannot be chosen when no other track plays notes", async () => {
    await renderApp(onBars([track(SYNTH, "Synth", { clips: [fill] }), track(VOX, "Vox", { sound: AUDIO, clips: [] })]));

    await rightClickTheFill();

    expect((menuItem("Clip", "Move to track…") as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("moving a clip to another track by hand with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(fillOnTheSynth, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);

    await chooseMoveToTrack(user);
    await user.click(menuItem("Move to track", "Lead"));
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blockNamed("Fill")).toBeTruthy();
  });

  it("makes the move on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(fillOnTheSynth, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: fillOnTheLead, notes: [] };
    };

    await chooseMoveToTrack(user);
    await user.click(menuItem("Move to track", "Lead"));
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "moveClip")).toEqual([{ type: "moveClip", clipId: FILL, startTick: 4 * BAR, toTrackId: LEAD }]);
    await expectSetAsideByAnEdit(card);
  });
});

async function chooseCopyToTrack(user: ReturnType<typeof userEvent.setup>) {
  await rightClickTheFill();
  await user.click(menuItem("Clip", "Copy to track…"));
}

describe("copying a clip to another track by hand", () => {
  it("offers Copy to track… on a right-click, listing the same tracks as a move", async () => {
    const { user } = await renderApp();

    await chooseCopyToTrack(user);

    const tracks = within(screen.getByRole("menu", { name: "Copy to track" })).getAllByRole("menuitem");
    expect(tracks.map((item) => item.textContent)).toEqual(["Lead", "Drums"]);
  });

  it("sends a duplicate with the track chosen, at the clip's own bars, and the original stays", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: fillOnBoth, notes: [] });

    await chooseCopyToTrack(user);
    await user.click(menuItem("Copy to track", "Lead"));

    expect(sentOfType(bridge, "duplicateClip")).toEqual([copyOfTheFill]);
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(blockNamed("Fill")).toBeTruthy();
  });

  it("says why when the core refuses the copy", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw new Error('the clip "Fill" holds notes that are not among the drum kit\'s pads');
    };

    await chooseCopyToTrack(user);
    await user.click(menuItem("Copy to track", "Drums"));

    expect(await screen.findByText(/^Could not copy the clip: the clip "Fill" holds notes that are not among the drum kit's pads/)).toBeTruthy();
  });

  it("cannot be chosen when no other track plays notes", async () => {
    await renderApp(onBars([track(SYNTH, "Synth", { clips: [fill] }), track(VOX, "Vox", { sound: AUDIO, clips: [] })]));

    await rightClickTheFill();

    expect((menuItem("Clip", "Copy to track…") as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("copying a clip to another track by hand with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(fillOnTheSynth, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);

    await chooseCopyToTrack(user);
    await user.click(menuItem("Copy to track", "Lead"));
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "duplicateClip")).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("makes the copy on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(fillOnTheSynth, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: fillOnBoth, notes: [] };
    };

    await chooseCopyToTrack(user);
    await user.click(menuItem("Copy to track", "Lead"));
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "duplicateClip")).toEqual([copyOfTheFill]);
    await expectSetAsideByAnEdit(card);
  });
});

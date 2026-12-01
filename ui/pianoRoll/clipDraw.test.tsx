import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blockNamed, blocksInTheStrip } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pressKey, tickANoteIsAddedAt, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 16;
const PX_PER_BAR = 768 / BARS;
const SYNTH = 1;
const VERSE = 1;
const CHORUS = 2;
const MIDDLE_OF_THE_GRID = 384;
const A_QUARTER_OF_THE_WAY = 192;
const TOO_LITTLE_TO_BE_A_DRAG = 2;
const PINCH_IN = { deltaY: -200, ctrlKey: true, clientY: 200 };
const REFUSED = "the project is 16 bars long, so a clip cannot end at bar 17; end it at bar 16 or earlier";

const inBar = (bar: number) => GUTTER + (bar - 0.5) * PX_PER_BAR;
const IN_THE_CHORUS = inBar(13);
const PAST_THE_GRID = GUTTER + 768 + 100;

const verseAndChorusWithBars5To12Empty: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 4, BAR), clipOverBars(CHORUS, "Chorus", 13, 4, BAR)] })],
};

const withAnEmptyClipOverBars9To12: ProjectView = {
  ...verseAndChorusWithBars5To12Empty,
  tracks: [
    track(SYNTH, "Synth", {
      clips: [clipOverBars(VERSE, "Verse", 1, 4, BAR), clipOverBars(3, "Synth", 9, 4, BAR), clipOverBars(CHORUS, "Chorus", 13, 4, BAR)],
    }),
  ],
  doneSteps: [1],
};

const createsForBars = (first: number, last: number): EditCommand => ({
  type: "createClip",
  trackId: SYNTH,
  startTick: (first - 1) * BAR,
  endTick: last * BAR,
  name: "",
});

const createsSent = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command: EditCommand) => command.type === "createClip");

const theStrip = () => screen.getByRole("list", { name: "Clips" });

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseAndChorusWithBars5To12Empty);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

async function pressTheStripAt(clientX: number) {
  await act(async () => {
    fireEvent.mouseDown(theStrip(), { button: 0, clientX, clientY: 30 });
  });
}

async function moveThePointerTo(clientX: number) {
  await act(async () => {
    fireEvent.mouseMove(window, { clientX, clientY: 30 });
  });
}

async function letGoAt(clientX: number) {
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0, clientX, clientY: 30 });
  });
}

async function drawFrom(from: number, to: number) {
  await pressTheStripAt(from);
  await moveThePointerTo(to);
  await letGoAt(to);
}

const theDrawnClip = () => within(theStrip()).queryByRole("listitem", { name: /^New clip,/ });

describe("drawing an empty clip across the strip", () => {
  it("sends one create for the bars dragged across, from bar 9 to bar 12", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(9), inBar(12));

    expect(bridge.commands).toEqual([createsForBars(9, 12)]);
    expect(bridge.batches).toEqual([]);
  });

  it("sends the same bars when dragged from right to left", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(12), inBar(9));

    expect(bridge.commands).toEqual([createsForBars(9, 12)]);
  });

  it("draws the new clip over the bars it would cover while it is dragged, and not once let go", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: withAnEmptyClipOverBars9To12, notes: [] });
    await pressTheStripAt(inBar(9));

    await moveThePointerTo(inBar(12));

    expect(theDrawnClip()?.getAttribute("aria-label")).toBe("New clip, bars 9 to 12");

    await letGoAt(inBar(12));

    expect(theDrawnClip()).toBeNull();
    expect(blockNamed("Synth").getAttribute("aria-label")).toBe("Synth, bars 9 to 12");
  });

  it("draws from the first bar when dragged left past the grid's edge into the keys", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(6), GUTTER / 2);

    expect(bridge.commands).toEqual([createsForBars(1, 6)]);
  });

  it("stops at the project's last bar when dragged past its end", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(9), PAST_THE_GRID);

    expect(bridge.commands).toEqual([createsForBars(9, BARS)]);
  });

  it("draws nothing for a press in the keys beside the strip", async () => {
    const { bridge } = await renderApp();

    await drawFrom(GUTTER / 2, inBar(3));

    expect(bridge.commands).toEqual([]);
  });

  it("sends the create for a drag over another clip, which the core cuts", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(9), inBar(14));

    expect(bridge.commands).toEqual([createsForBars(9, 14)]);
  });

  it("sends nothing on Escape mid-drag, and the drawn clip goes", async () => {
    const { bridge } = await renderApp();
    await pressTheStripAt(inBar(9));
    await moveThePointerTo(inBar(12));

    await pressKey("Escape");
    await letGoAt(inBar(12));

    expect(bridge.commands).toEqual([]);
    expect(theDrawnClip()).toBeNull();
  });

  it("sends nothing for a press that hardly moves", async () => {
    const { bridge } = await renderApp();

    await drawFrom(inBar(9), inBar(9) + TOO_LITTLE_TO_BE_A_DRAG);

    expect(bridge.commands).toEqual([]);
    expect(blocksInTheStrip()).toHaveLength(2);
  });

  it("moves a block, rather than drawing, when the drag starts on it", async () => {
    const { bridge } = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(blockNamed("Chorus"), { button: 0, clientX: IN_THE_CHORUS, clientY: 30 });
    });
    await moveThePointerTo(IN_THE_CHORUS - 4 * PX_PER_BAR);
    await letGoAt(IN_THE_CHORUS - 4 * PX_PER_BAR);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: 8 * BAR }]);
  });

  it("ignores the wheel mid-drag, and heeds it again after the drop", async () => {
    const { bridge, canvas } = await renderApp();
    await pressTheStripAt(inBar(9));
    await moveThePointerTo(inBar(12));

    let leftToThePage = true;
    await act(async () => {
      leftToThePage = fireEvent.wheel(canvas, { clientX: GUTTER + MIDDLE_OF_THE_GRID, ...PINCH_IN });
    });
    await letGoAt(inBar(12));

    expect(leftToThePage).toBe(false);
    expect(createsSent(bridge)).toEqual([createsForBars(9, 12)]);
    expect(await tickANoteIsAddedAt(bridge, canvas, A_QUARTER_OF_THE_WAY)).toBe(4 * BAR);
  });

  it("says why when the core refuses the clip", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSED;
    };

    await drawFrom(inBar(9), inBar(12));

    expect(await screen.findByText(`Could not make the clip: ${REFUSED}`)).toBeTruthy();
  });
});

describe("drawing an empty clip with a proposal open", () => {
  it("asks on letting go, and on Cancel sends nothing and leaves the strip and the proposal as they were", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);

    await drawFrom(inBar(9), inBar(12));
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(createsSent(bridge)).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blocksInTheStrip()).toHaveLength(2);
  });

  it("makes the clip on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, user } = await renderApp(PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: withAnEmptyClipOverBars9To12, notes: [] };
    };

    await drawFrom(inBar(9), inBar(12));
    await answerDiscardPrompt(user, "Discard proposal");

    expect(createsSent(bridge)).toEqual([createsForBars(9, 12)]);
    await expectSetAsideByAnEdit(card);
  });
});

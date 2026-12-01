import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { answerDiscardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, FIXED_ROLL_WIDTH, GUTTER, pressKey, project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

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

const blocks = () => within(screen.getByRole("list", { name: "Clips" })).getAllByRole("listitem");
const block = (name: string) => blocks().find((each) => each.getAttribute("aria-label")?.startsWith(`${name},`)) as HTMLElement;

async function pressBlock(name: string) {
  await act(async () => {
    fireEvent.mouseDown(block(name), { button: 0 });
    fireEvent.mouseUp(block(name), { button: 0 });
  });
}

async function playheadAt(bridge: ReturnType<typeof createFakeBridge>, tick: number) {
  await act(async () => bridge.emitPlayhead(tick));
}

const splitsSent = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command: EditCommand) => command.type === "splitClip");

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

    expect(splitsSent(bridge)).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
    expect(bridge.batches).toEqual([]);
  });

  it("splits at bar 3 after a ruler click on bar 3's line, once the engine reports the tick it was sent to", async () => {
    const { bridge } = await renderApp();
    await pressBlock("Verse");
    await click(screen.getByLabelText("Ruler"), { clientX: GUTTER + BAR_3_LINE_PX + A_HAIR_PAST_PX });
    expect(bridge.seekCalls).toEqual([BAR_3]);
    await playheadAt(bridge, BAR_3);

    await pressKey("t", { metaKey: true });

    expect(splitsSent(bridge)).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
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

    await waitFor(() => expect(blocks()).toHaveLength(2));
    expect(blocks().map((each) => each.getAttribute("aria-label")?.split(",")[0])).toEqual(["Verse", "Verse"]);
    expect(blocks().map((each) => each.getAttribute("aria-current"))).toEqual(["true", null]);
  });

  it("says why when the core refuses the split, naming the bars", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSAL;
    };
    await pressBlock("Verse");

    await pressKey("t", { metaKey: true });

    expect(await screen.findByText(`Could not split the clip: ${REFUSAL}`)).toBeTruthy();
    expect(splitsSent(bridge)).toEqual([{ type: "splitClip", clipId: VERSE, bar: 1 }]);
  });
});

const write: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false },
};
const proposes: Script[] = [asks(write), says("I wrote bar 1.")];

describe("splitting a clip by hand with a proposal open", () => {
  it("asks first, sends the split through the gate on Discard proposal, and the proposal the core sets aside offers Bring back on its card", async () => {
    const { bridge, user } = await renderApp(oneVerse, proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");
    const card = screen.getByRole("group", { name: "Proposed change" });
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: splitInTwo, notes: [] };
    };
    await pressBlock("Verse");
    await playheadAt(bridge, INSIDE_BAR_3);

    await pressKey("t", { metaKey: true });
    await answerDiscardPrompt(user, "Discard proposal");

    expect(splitsSent(bridge)).toEqual([{ type: "splitClip", clipId: VERSE, bar: 3 }]);
    expect(await within(card).findByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(within(card).getByText("Set aside by an edit")).toBeTruthy();
  });
});

import { cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { answerDiscardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { addNoteByHand, click, drag, GRID_STEP, GUTTER, low, pressKey, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 4;
const TICKS_PER_PX = (BARS * BAR) / 768;
const SYNTH = 1;
const VERSE = 1;
const NOT_PLACED = '"Synth" has no clip at bar 3. Its clip is bar 1.';

const verseInBar1Only: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR)] })],
  notes: [low],
};

const atTick = (tick: number) => ({ clientX: GUTTER + tick / TICKS_PER_PX, clientY: 230 });
const IN_BAR_1 = 4 * GRID_STEP;
const IN_BAR_3 = 2 * BAR + 3 * GRID_STEP;

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseInBar1Only);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const fillUnder = (add: EditCommand): EditCommand => {
  if (add.type !== "addNote") throw new Error(`a fill goes under an added note, not a ${add.type}`);
  return { type: "fillGaps", trackId: add.trackId, startTick: add.startTick, endTick: add.startTick + add.durationTicks };
};

function theOneBatch(bridge: ReturnType<typeof createFakeBridge>): EditCommand[] {
  expect(bridge.commands).toEqual([]);
  expect(bridge.batches).toHaveLength(1);
  return bridge.batches[0];
}

describe("adding a note by hand in bars with no clip", () => {
  it("sends a fill of the bars the note plays in, then the note, as one edit, on a double-click in a gap", async () => {
    const { bridge, canvas } = await renderApp();

    await addNoteByHand(canvas, atTick(IN_BAR_3));

    const [fill, add] = theOneBatch(bridge);
    expect(add).toMatchObject({ type: "addNote", trackId: SYNTH, startTick: IN_BAR_3, durationTicks: GRID_STEP });
    expect(fill).toEqual(fillUnder(add));
  });

  it("sends the note alone on a double-click inside a clip", async () => {
    const { bridge, canvas } = await renderApp();

    await addNoteByHand(canvas, atTick(IN_BAR_1));

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote", startTick: IN_BAR_1 })]);
    expect(bridge.batches).toEqual([]);
  });

  it("sends nothing on a single click in a gap", async () => {
    const { bridge, canvas } = await renderApp();

    await click(canvas, atTick(IN_BAR_3), { detail: 1 });

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });

  it("sends a fill, then the note, on a pencil click in a gap", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await click(canvas, atTick(IN_BAR_3), { detail: 1 });

    const [fill, add] = theOneBatch(bridge);
    expect(add).toMatchObject({ type: "addNote", startTick: IN_BAR_3, durationTicks: GRID_STEP });
    expect(fill).toEqual(fillUnder(add));
  });

  it("sends a fill over the bars a pencil drag reaches from a clip into the empty bars after it, then the note", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await drag(canvas, atTick(IN_BAR_1), atTick(IN_BAR_3));

    const [fill, add] = theOneBatch(bridge);
    expect(add).toMatchObject({ type: "addNote", startTick: IN_BAR_1, durationTicks: IN_BAR_3 - IN_BAR_1 });
    expect(fill).toEqual({ type: "fillGaps", trackId: SYNTH, startTick: IN_BAR_1, endTick: IN_BAR_3 });
  });

  it("sends the note alone for a pencil drag that stays inside a clip", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await drag(canvas, atTick(IN_BAR_1), atTick(BAR - GRID_STEP));

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote", startTick: IN_BAR_1 })]);
    expect(bridge.batches).toEqual([]);
  });

  it("says why, in the core's words, when the core refuses the fill and the note", async () => {
    const { bridge, canvas } = await renderApp();
    bridge.respondBatch = () => {
      throw NOT_PLACED;
    };

    await addNoteByHand(canvas, atTick(IN_BAR_3));

    expect(await screen.findByText(`Could not add the note: ${NOT_PLACED}`)).toBeTruthy();
  });
});

const write: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false },
};
const proposes: Script[] = [asks(write), says("I wrote bar 1.")];

describe("adding a note by hand in a gap with a proposal open", () => {
  it("asks first, and on Cancel sends neither the fill nor the note", async () => {
    const { bridge, canvas, user } = await renderApp(proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");

    await addNoteByHand(canvas, atTick(IN_BAR_3));
    await answerDiscardPrompt(user, "Cancel");

    expect(bridge.batches).toEqual([]);
    expect(screen.getByRole("group", { name: "Proposed change" })).toBeTruthy();
  });

  it("asks first, and on Discard proposal sends the fill and the note as one edit", async () => {
    const { bridge, canvas, user } = await renderApp(proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");

    await addNoteByHand(canvas, atTick(IN_BAR_3));
    await answerDiscardPrompt(user, "Discard proposal");

    expect(theOneBatch(bridge).map((command) => command.type)).toEqual(["fillGaps", "addNote"]);
  });
});

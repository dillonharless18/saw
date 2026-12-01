import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, NoteView, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GUTTER, high, low, onHigh, onLow, pressKey, project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const BEAT = project.ticksPerBeat;
const SYNTH = 1;
const VERSE = 1;
const lastBeat: NoteView = { ...high, startTick: BAR - BEAT, durationTicks: BEAT };
const onLastBeat = { clientX: GUTTER + (BAR - BEAT) / 10 + 10, clientY: onHigh.clientY };

const verseInBar1Only: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR)] })],
  notes: [low, lastBeat],
};

const copyAt = ({ pitch, durationTicks, velocity }: NoteView, startTick: number): EditCommand => ({
  type: "addNote",
  trackId: SYNTH,
  pitch,
  startTick,
  durationTicks,
  velocity,
});
const lowAt = (startTick: number) => copyAt(low, startTick);
const fillOver = (startTick: number, endTick: number): EditCommand => ({ type: "fillGaps", trackId: SYNTH, startTick, endTick });

async function renderApp(scripts: Script[] = []) {
  const bridge = createFakeBridge(verseInBar1Only);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const pressCommand = (key: string, init: KeyboardEventInit = {}) => pressKey(key, { metaKey: true, ...init });
const movePlayhead = (bridge: ReturnType<typeof createFakeBridge>, tick: number) => act(() => bridge.emitPlayhead(tick));

async function copyLowAndPasteAt(bridge: ReturnType<typeof createFakeBridge>, canvas: HTMLElement, tick: number) {
  await click(canvas, onLow);
  await pressCommand("c");
  await movePlayhead(bridge, tick);
  await pressCommand("v");
}

describe("pasting into bars with no clip", () => {
  it("sends a fill of the bars the pasted note spans, then the note, as one edit", async () => {
    const { bridge, canvas } = await renderApp();

    await copyLowAndPasteAt(bridge, canvas, BAR);

    expect(bridge.batches).toEqual([[fillOver(BAR, BAR + low.durationTicks), lowAt(BAR)]]);
    expect(bridge.commands).toEqual([]);
  });

  it("sends one fill over the span of all the notes pasted, then each note", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onLastBeat, { shiftKey: true });
    expect(screen.getByText("2 notes selected")).toBeTruthy();

    await pressCommand("c");
    await movePlayhead(bridge, BAR);
    await pressCommand("v");

    expect(bridge.batches).toEqual([[fillOver(BAR, 2 * BAR), lowAt(BAR), copyAt(lastBeat, 2 * BAR - BEAT)]]);
  });

  it("sends the notes alone when a clip holds every tick they play", async () => {
    const { bridge, canvas } = await renderApp();

    await copyLowAndPasteAt(bridge, canvas, BEAT);

    expect(bridge.batches).toEqual([[lowAt(BEAT)]]);
  });
});

describe("duplicating notes into bars with no clip", () => {
  it("sends a fill of the bars the copy spans, then the copy, as one edit", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLastBeat);

    await pressCommand("d");

    expect(bridge.batches).toEqual([[fillOver(BAR, BAR + BEAT), copyAt(lastBeat, BAR)]]);
  });
});

const write: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false },
};
const proposes: Script[] = [asks(write), says("I wrote bar 1.")];

describe("pasting into bars with no clip with a proposal open", () => {
  it("asks first, and on Cancel sends neither the fill nor the notes and leaves the proposal open", async () => {
    const { bridge, canvas, user } = await renderApp(proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");
    const card = screen.getByRole("group", { name: "Proposed change" });

    await copyLowAndPasteAt(bridge, canvas, BAR);
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(bridge.batches).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
  });

  it("asks first, and on Discard proposal sends the fill and the notes as one edit, and the card offers Bring back", async () => {
    const { bridge, canvas, user } = await renderApp(proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");
    const card = screen.getByRole("group", { name: "Proposed change" });
    bridge.respondBatch = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: verseInBar1Only, notes: [] };
    };

    await copyLowAndPasteAt(bridge, canvas, BAR);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(bridge.batches).toEqual([[fillOver(BAR, BAR + low.durationTicks), lowAt(BAR)]]);
    expect(await within(card).findByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(within(card).getByText("Set aside by an edit")).toBeTruthy();
  });
});

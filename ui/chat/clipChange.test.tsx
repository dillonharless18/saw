import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { transformNotesTool } from "../model/tools";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const splitCall: ToolCall = { id: "c1", name: "change_clip", input: { operation: "split", track: "Synth", bar: 2 } };
const splits: Script[] = [asks(splitCall), says("I split the clip at bar 2.")];
const SPLIT_STEP = 1;
const REFUSAL = 'nothing was changed: the clip "Synth" on "Synth" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 2.';

async function renderApp(scripts: Script[] = splits, bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const card = () => screen.findByRole("group", { name: "Project changed" });

describe("a clip Claude splits", () => {
  it("is split at once, with the 'Project changed' card under the reply saying what became of it", async () => {
    const { bridge, provider, user } = await renderApp();

    await askClaude(user, "cut the clip where the verse ends", "I split the clip at bar 2.");

    expect(bridge.clipChanges).toEqual([{ type: "split", track: "Synth", bar: 2 }]);
    const shown = await card();
    expect(within(shown).getByText('Split the clip on "Synth" at bar 2')).toBeTruthy();
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: 'Done: Split the clip on "Synth" at bar 2.', isError: false }],
    });
  });

  it("is undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "cut the clip where the verse ends", "I split the clip at bar 2.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([SPLIT_STEP]);
    expect(within(await card()).getByText(/Undone/)).toBeTruthy();
  });

  it("is refused in the core's words, naming the bars, with no card", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseClipChange = REFUSAL;
    const refused: Script[] = [asks({ ...splitCall, input: { operation: "split", track: "Synth", bar: 1 } }), says("That bar starts the clip.")];
    const { provider, user } = await renderApp(refused, bridge);

    await askClaude(user, "split it at bar 1", "That bar starts the clip.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: REFUSAL, isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });
});

const moveCall: ToolCall = { id: "m1", name: "change_clip", input: { operation: "move", track: "Synth", bar: 1, name: "", to_bar: 2 } };
const moves: Script[] = [asks(moveCall), says("I moved the clip to bar 2.")];
const MOVE_STEP = 1;

describe("a clip Claude moves", () => {
  it("is moved at once, with the 'Project changed' card saying where it went, and undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp(moves);

    await askClaude(user, "move the clip to bar 2", "I moved the clip to bar 2.");

    expect(bridge.clipChanges).toEqual([{ type: "move", track: "Synth", bar: 1, toBar: 2 }]);
    const shown = await card();
    expect(within(shown).getByText('Moved the clip at bar 1 of "Synth" to bar 2')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([MOVE_STEP]);
  });
});

const moveOperationWords = () => {
  const { spec } = transformNotesTool(createFakeBridge(), () => {}, () => []);
  return JSON.stringify(spec.inputSchema);
};

describe("what Claude is told about the clips it changes", () => {
  it("picks a clip by its track and any bar, and arranges before it proposes notes", () => {
    expect(SYSTEM_PROMPT).toContain("The change_clip tool splits a clip in two");
    expect(SYSTEM_PROMPT).toContain("Pick the clip by its track and any bar it plays in");
    expect(SYSTEM_PROMPT).toContain("so arrange the clips first and propose notes after");
  });

  it("moves a clip by whole bars into bars the track has no clip in, its notes going with it", () => {
    expect(SYSTEM_PROMPT).toContain("moves one along its track by whole bars, its notes going with it");
    expect(SYSTEM_PROMPT).toContain("it must land in bars the track has no clip in");
  });

  it("keeps notes inside their clip when it moves them, and writes them into another clip instead", () => {
    expect(SYSTEM_PROMPT).toContain("Notes stay inside their clip");
    expect(SYSTEM_PROMPT).toContain("write them there with write_notes");
    expect(moveOperationWords()).toContain("a note must stay inside its clip and the project");
  });

  it("makes a clip over bars with none when a write into them is accepted, and none when it is rejected", () => {
    expect(SYSTEM_PROMPT).toContain(
      "A write into bars where the track has no clip makes a clip over those bars when the user accepts it",
    );
    expect(SYSTEM_PROMPT).toContain("a deleted clip's bars are left with no clip until notes are written there");
    expect(SYSTEM_PROMPT).not.toContain("Notes go only where a track has a clip");
    expect(SYSTEM_PROMPT).not.toContain("so notes cannot be written there");
  });
});

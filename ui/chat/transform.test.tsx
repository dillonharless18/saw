// Seam: Claude transforming notes that exist, from prompt to proposal to
// accept, through the UI.
//
// The bridge is faked at the IPC boundary (it plays the Rust core, which
// works the transform out and holds the proposal) and the model provider is
// scripted. The tool loop, the transform_notes tool, the chat panel and the
// app run for real.

import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent, ModelProvider, ToolCall } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, high, low, onHigh, onLow, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, turn, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** A fifth up, in semitones. */
const FIFTH = 7;
const transformCall = (id: string, input: object): ToolCall => ({
  id,
  name: "transform_notes",
  input: { track: null, start_bar: null, end_bar: null, semitones: null, step: "none", velocity: null, percent: null, ...input },
});
const upAFifth = transformCall("t1", { target: "selection", operation: "transpose", semitones: FIFTH });
/** Claude transposes the selection, then says what it did. */
const transposes: Script[] = [asks(upAFifth), says("I moved them up a fifth.")];

async function renderApp(scripts: Script[] = transposes, scripted?: ModelProvider) {
  const bridge = createFakeBridge(project);
  // What the core would make of it: `low` goes, a D a fifth higher comes.
  bridge.nextProposal = {
    range: { startTick: 0, endTick: 3_840 },
    removed: [ref(low)],
    added: [{ pitch: low.pitch + FIFTH, startTick: low.startTick, durationTicks: low.durationTicks, velocity: low.velocity }],
  };
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => scripted ?? provider} />);
  return { bridge, provider, canvas, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

describe("a transform Claude makes", () => {
  it("is offered as a tool, between writing notes and changing the project", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    expect(provider.requests[0].tools.map((t) => t.name)).toEqual(["read_region", "write_notes", "copy_bars", "transform_notes", "set_project", "change_track", "mix_track", "set_view", "set_notes_behind"]);
  });

  it("acts on the selected notes and arrives as a proposal card under the reply", async () => {
    const { bridge, provider, canvas, user } = await renderApp();
    await click(canvas, onLow);

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    expect(bridge.transformCalls).toEqual([
      { notes: [ref(low)], track: null, startBar: null, endBar: null, transform: { type: "transpose", semitones: FIFTH } },
    ]);
    // Nothing was written out, and nothing has changed yet.
    expect(bridge.writeCalls).toEqual([]);
    expect(bridge.commands).toEqual([]);
    // Claude is told it was only proposed.
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: "Proposed a transform.", isError: false }],
    });
    const card = await screen.findByRole("group", { name: "Proposed change" });
    expect(within(card).getByText(/1 note in place of 1/)).toBeTruthy();
    expect(card.closest("[data-entry]")?.textContent).toContain("I moved them up a fifth.");
  });

  it("is accepted like any other proposal", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await ask(user, "up a fifth");
    const card = await screen.findByRole("group", { name: "Proposed change" });

    await user.click(within(card).getByRole("button", { name: "Accept" }));

    expect(bridge.acceptCalls).toEqual([1]);
  });

  it("means the notes selected when the question was asked, whatever is selected by the time it runs", async () => {
    let carryOn = () => {};
    const held = new Promise<void>((resolve) => (carryOn = resolve));
    let turns = 0;
    const slow: ModelProvider = {
      async *streamTurn(): AsyncIterable<ModelEvent> {
        turns += 1;
        if (turns === 1) {
          // Claude is still thinking while the user selects something else.
          await held;
          yield { type: "turn", turn: turn("", "tools", [upAFifth]) };
          return;
        }
        yield { type: "turn", turn: turn("Done.") };
      },
    };
    const { bridge, canvas, user } = await renderApp([], slow);
    await click(canvas, onLow);
    await ask(user, "up a fifth");

    await click(canvas, onHigh);
    await act(async () => carryOn());
    await screen.findByText("Done.");

    expect(bridge.transformCalls[0].notes).toEqual([ref(low)]);
    expect(bridge.transformCalls[0].notes).not.toContainEqual(ref(high));
  });

  it("shows what Claude is doing while the transform is worked out", async () => {
    let finish = () => {};
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    const answered = bridge.transformNotes.bind(bridge);
    bridge.transformNotes = async (request) => {
      await new Promise<void>((resolve) => (finish = resolve));
      return answered(request);
    };

    await ask(user, "up a fifth");

    expect(await screen.findByText("Changing the selected notes…")).toBeTruthy();
    await act(async () => finish());
    await screen.findByText("I moved them up a fifth.");
  });

  it("lets Claude put right a transform the core refuses", async () => {
    const { bridge, canvas, user } = await renderApp([
      asks(transformCall("t1", { target: "selection", operation: "transpose", semitones: 80 })),
      says("That is too far; I left them where they are."),
    ]);
    bridge.refuseTransform = "nothing was proposed: that would take D3 at 1.1.000 above the highest note there is (G9).";
    await click(canvas, onLow);

    await ask(user, "up as far as it goes");
    await screen.findByText("That is too far; I left them where they are.");

    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
  });
});

describe("what Claude is told about transforming", () => {
  it("is told to use transform_notes for moving, tightening and re-weighting, and write_notes for new notes", () => {
    expect(SYSTEM_PROMPT).toContain("transform_notes");
    expect(SYSTEM_PROMPT).toMatch(/transpos/);
    expect(SYSTEM_PROMPT).toMatch(/quantis/);
    expect(SYSTEM_PROMPT).toMatch(/velocit/);
  });

  it("is told that a hit's pad is changed with shift_pad, not with transpose or by writing the bars again", () => {
    expect(SYSTEM_PROMPT).toMatch(/A hit's pad is changed with transform_notes' shift_pad[^.]*, not with transpose[^.]* nor by writing the bars again/);
    expect(SYSTEM_PROMPT).not.toContain("to change which pads are hit, write the bars again");
  });
});

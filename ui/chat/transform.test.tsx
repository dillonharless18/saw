import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent, ModelProvider, ToolCall } from "../model/provider";
import { claudeHasAnswered } from "../testing/askClaude";
import { createFakeBridge, KINDS_OF_CHANGE } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, high, low, onHigh, onLow, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, toolNamesOffered, TOOLS_OFFERED_IN_ORDER, turn, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { unfold } from "../testing/cardRows";
import { proposalBar } from "../testing/proposalBar";
import { asOneOperation } from "../testing/oneOperation";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const FIFTH = 7;
const transformCall = (id: string, input: object): ToolCall => ({
  id,
  name: "transform_notes",
  input: asOneOperation({ track: null, start_bar: null, end_bar: null, semitones: null, step: "none", velocity: null, percent: null, ...input }),
});
const upAFifth = transformCall("t1", { target: "selection", operation: "transpose", semitones: FIFTH, summary: "A test change." });
const transposes: Script[] = [asks(upAFifth), says("I moved them up a fifth.")];

async function renderApp(scripts: Script[] = transposes, scripted?: ModelProvider) {
  const bridge = createFakeBridge(project);
  bridge.nextProposal = {
    range: { startTick: 0, endTick: 3_840 },
    removed: [ref(low)],
    added: [{ pitch: low.pitch + FIFTH, startTick: low.startTick, durationTicks: low.durationTicks, velocity: low.velocity, lyric: "" }],
  };
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => scripted ?? provider} />);
  return { bridge, provider, canvas, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

describe("what Claude is told a change of velocity is for", () => {
  it("is softer or harder playing, not a plain quieter, which is the fader", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    const transforming = offeredTool(provider.requests[0], "transform_notes").description;
    expect(transforming).toContain(
      'change how hard they are played ("softer", "harder", "play less hard"; a plain "quieter" or "louder", "turn it down" or "turn it up", about a track or the mix means the fader, with mix_track, not velocity)',
    );
    expect(transforming).toContain("(up a fifth and softer: transpose, then scale_velocity)");
    expect(transforming).not.toContain("and quieter)");
    const told = provider.requests[0].system;
    expect(told).toContain("or changing their velocity (softer, harder, all the same)");
    expect(told).toContain(
      'Velocity is for "softer", "harder" or "play less hard", not for a plain "quieter" or "louder", "turn it down" or "turn it up": that is the fader, with mix_track.',
    );
  });
});

describe("what Claude is told about aiming a transform at some pitches", () => {
  it("is to name them in pitches over bars, and never to select notes in order to aim a transform", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    const told = provider.requests[0].system;
    expect(told).toContain('To change only some pitches or pads in those bars ("make the hats softer", "quantise the G2s in the bass"), give target "bars" and name them in pitches');
    expect(told).toContain("the result names any you named that start nowhere there");
    expect(told).toContain(
      "Never select notes in order to aim a transform: the user's selection stays exactly as it was, and you change it only when they ask you to select.",
    );
  });
});

describe("a transform Claude makes", () => {
  it("is offered as a tool, between writing notes and changing the project", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    expect(toolNamesOffered(provider.requests[0])).toEqual(TOOLS_OFFERED_IN_ORDER);
  });

  it("acts on the selected notes and arrives as a proposal card under the reply", async () => {
    const { bridge, provider, canvas, user } = await renderApp();
    await click(canvas, onLow);

    await ask(user, "up a fifth");
    await screen.findByText("I moved them up a fifth.");

    expect(bridge.transformCalls).toEqual([
      { notes: [ref(low)], track: null, startBar: null, endBar: null, pitches: null, transforms: [{ type: "transpose", semitones: FIFTH }], into: null, summary: "A test change." },
    ]);
    expect(bridge.writeCalls).toEqual([]);
    expect(bridge.commands).toEqual([]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: "Proposed a transform.", isError: false }],
    });
    const card = unfold(await screen.findByRole("group", { name: "Proposed change" }));
    expect(within(card).getByText(/2 notes changed\./)).toBeTruthy();
    expect(card.closest("[data-entry]")?.textContent).toContain("I moved them up a fifth.");
  });

  it("aims at only the pitches named in a track's bars and leaves the user's selection exactly as it was", async () => {
    const onlyTheHighNote = transformCall("t1", {
      target: "bars",
      track: "Synth",
      start_bar: 1,
      end_bar: 2,
      pitches: "A4",
      operation: "change_velocity",
      velocity: -10,
      summary: "The top note softer.",
    });
    const { bridge, canvas, user } = await renderApp([asks(onlyTheHighNote), says("The top note is softer."), asks(upAFifth), says("I moved them up a fifth.")]);
    await click(canvas, onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();

    await ask(user, "make only the top note softer");
    await screen.findByText("The top note is softer.");

    expect(bridge.transformCalls).toEqual([
      { notes: null, track: "Synth", startBar: 1, endBar: 2, pitches: "A4", transforms: [{ type: "changeVelocity", amount: -10 }], into: null, summary: "The top note softer." },
    ]);
    expect(screen.getByText("1 note selected")).toBeTruthy();
    await ask(user, "now these up a fifth");
    await screen.findByText("I moved them up a fifth.");
    expect(bridge.transformCalls[1].notes).toEqual([ref(low)]);
  });

  const operation = (asked: object) => ({ semitones: 0, step: "none", count: 0, velocity: 0, percent: 0, ...asked });
  const inBars = (id: string, pitches: string, operations: object[]): ToolCall => ({
    id,
    name: "transform_notes",
    input: { target: "bars", track: "Synth", start_bar: 1, end_bar: 2, pitches, operations: operations.map(operation), extend: false, summary: "A test change." },
  });
  const UP_A_FIFTH = { operation: "transpose", semitones: FIFTH };
  const SOFTER = { operation: "scale_velocity", percent: 80 };

  it("makes several kinds of change at once in one call, in order, as one proposal, with no note written out", async () => {
    const upAFifthAndSofter = inBars("t1", "", [UP_A_FIFTH, SOFTER]);
    const { bridge, user } = await renderApp([asks(upAFifthAndSofter), says("Up a fifth and softer.")]);

    await ask(user, "up a fifth and quieter");
    await screen.findByText("Up a fifth and softer.");

    expect(bridge.transformCalls.map((asked) => asked.transforms)).toEqual([
      [
        { type: "transpose", semitones: FIFTH },
        { type: "scaleVelocity", percent: 80 },
      ],
    ]);
    expect(bridge.writeCalls).toEqual([]);
    expect(screen.getAllByRole("group", { name: "Proposed change" })).toHaveLength(1);
  });

  it("joins a second transform made while answering into the proposal the first opened, so notes can change in different ways at once", async () => {
    const topSofter = inBars("t1", "A4", [SOFTER]);
    const lowUp = inBars("t2", "D3", [{ operation: "transpose", semitones: 12 }]);
    const { bridge, user } = await renderApp([asks(topSofter, lowUp), says("The top softer and the low note up an octave.")]);

    await ask(user, "the top softer and the low note up an octave");
    await screen.findByText("The top softer and the low note up an octave.");

    expect(bridge.transformCalls.map((asked) => asked.into)).toEqual([null, 1]);
    expect(bridge.writeCalls).toEqual([]);
    expect(screen.getAllByRole("group", { name: "Proposed change" })).toHaveLength(1);
  });

  it("is accepted like any other proposal", async () => {
    const { bridge, canvas, user } = await renderApp();
    await click(canvas, onLow);
    await ask(user, "up a fifth");
    await screen.findByRole("group", { name: "Proposed change" });
    await claudeHasAnswered();

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));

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
      asks(transformCall("t1", { target: "selection", operation: "transpose", semitones: 80, summary: "A test change." })),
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

  it("is told that a nudge harder or softer is change_velocity, one press of the keys is 10, and when to set or scale instead", () => {
    expect(SYSTEM_PROMPT).toMatch(/change_velocity[^.]*one press of Option-Up or Option-Down[^.]*is 10/);
    expect(SYSTEM_PROMPT).toMatch(/"a little"[^.]*about 10/);
    expect(SYSTEM_PROMPT).toMatch(/set_velocity[^.]*"all the same"/);
    expect(SYSTEM_PROMPT).toMatch(/scale_velocity[^.]*"in proportion"/);
  });

  it("is told the card's words for how notes change, in the list's order, so a velocity change is harder or softer as on the card", () => {
    const wordings = KINDS_OF_CHANGE.map((kind) => kind.wording).join(", ");

    expect(SYSTEM_PROMPT).toContain(`how they change (${wordings})`);
    expect(wordings).toMatch(/harder, softer, with other words$/);
  });

  it("is told that quantise moves starts and snap_ends moves ends, and that both are one call", () => {
    expect(SYSTEM_PROMPT).toMatch(/quantise moves the starts[^.]*snap_ends moves the ends/);
    expect(SYSTEM_PROMPT).toContain("To do both, give quantise then snap_ends in one call.");
    expect(SYSTEM_PROMPT).not.toContain("two proposals");
  });

  it("is told that several kinds of change at once are one call, and other notes changed another way another call that joins", () => {
    expect(SYSTEM_PROMPT).toContain("Several kinds of change at once (up a fifth and softer) are several operations in one call");
    expect(SYSTEM_PROMPT).toContain("transform_notes calls join it too.");
    expect(SYSTEM_PROMPT).not.toContain("make two kinds of change at once");
    expect(SYSTEM_PROMPT).not.toContain("transform_notes always starts a new proposal");
  });

  it("is told that a hit's pad is changed with shift_pad, not with transpose or by writing the bars again", () => {
    expect(SYSTEM_PROMPT).toMatch(/A hit's pad is changed with transform_notes' shift_pad[^.]*, not with transpose[^.]* nor by writing the bars again/);
    expect(SYSTEM_PROMPT).not.toContain("to change which pads are hit, write the bars again");
  });
});

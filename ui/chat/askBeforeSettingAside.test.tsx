import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaudeAndLeaveTheBox } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import {
  answerDiscardPrompt,
  discardPrompt,
  EMPTY_SPACE,
  findDiscardPrompt,
  letTheAppTakeInTheAnswer,
  stillOpen,
  WROTE,
  WROTE_AGAIN,
  writeCall,
} from "../testing/discardPrompt";
import { renderLoaded } from "../testing/renderLoaded";
import { addNoteByHand, click, drag, GUTTER, onHigh, pressKey, project, ref, low, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const proposes: Script[] = [asks(writeCall("w1")), says(WROTE)];
const settingsCall: ToolCall = {
  id: "s1",
  name: "set_project",
  input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: 126 },
};
const SPED_UP = "A little faster now.";
const SPED_UP_STEP = 1;

const RULER_BAR_1 = { from: { clientX: GUTTER + 30 }, to: { clientX: GUTTER + 200 } };

type Fake = ReturnType<typeof createFakeBridge>;

async function renderApp(scripts: Script[] = proposes) {
  const bridge = createFakeBridge(project);
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

async function withAProposalOpen(scripts: Script[] = proposes) {
  const app = await renderApp(scripts);
  await askClaudeAndLeaveTheBox(app.user, "make this busier", WROTE);
  const card = screen.getAllByRole("group", { name: "Proposed change" }).at(-1) as HTMLElement;
  return { ...app, card };
}

function theCoreSetsTheProposalAsideOnTheStep(bridge: Fake) {
  const answer = () => {
    bridge.setOpenProposalAside("handEdit");
    return { project, notes: [] };
  };
  bridge.respond = answer;
  bridge.respondHistory = answer;
}

function theCoreKeepsTheProposalOpen(bridge: Fake) {
  bridge.respond = () => ({ project: { ...project, proposal: bridge.openProposal }, notes: [] });
}

function theWriteKeepsTheSpeedUpDone(bridge: Fake) {
  const write = bridge.writeNotes;
  bridge.writeNotes = async (asked) => {
    const made = await write(asked);
    return { ...made, project: { ...made.project, doneSteps: [SPED_UP_STEP] } };
  };
}

const readout = () => screen.queryByRole("status", { name: "Selected notes" })?.textContent ?? null;
const field = (label: string) => screen.getByLabelText(label) as HTMLInputElement;
const barsField = () => field("Bars");

describe("a hand edit that would set the open proposal aside", () => {
  it("asks first, from a double-click on empty space, and Discard proposal sends the note and sets the proposal aside", async () => {
    const { bridge, canvas, card, user } = await withAProposalOpen();
    theCoreSetsTheProposalAsideOnTheStep(bridge);

    await addNoteByHand(canvas, EMPTY_SPACE);

    const prompt = await findDiscardPrompt();
    expect(within(prompt).getByText("You can bring it back from its card in the chat.")).toBeTruthy();
    expect(bridge.commands).toEqual([]);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: expect.objectContaining({ type: "addNote" }) }]);

    await answerDiscardPrompt(user, "Discard proposal");

    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
    expect(await within(card).findByText("Set aside by an edit")).toBeTruthy();
    expect(within(card).getByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(discardPrompt()).toBeNull();
  });

  it.each([
    ["File ▸ Open", (bridge: Fake) => bridge.chooseFromFileMenu("open")],
    ["File ▸ New", (bridge: Fake) => bridge.chooseFromFileMenu("new")],
    ["File ▸ Revert to", (bridge: Fake) => bridge.chooseRevertToFromMenu("2026-12-17 14.03.22")],
  ])("ignores %s while it asks, so Discard proposal still sends the edit to the project it is in", async (_choice, choose) => {
    const { bridge, canvas, user } = await withAProposalOpen();
    theCoreSetsTheProposalAsideOnTheStep(bridge);
    await addNoteByHand(canvas, EMPTY_SPACE);
    await findDiscardPrompt();

    await act(async () => choose(bridge));

    expect(screen.queryByRole("alertdialog", { name: "Unsaved changes" })).toBeNull();
    expect(screen.queryByRole("dialog", { name: "New project" })).toBeNull();
    expect(discardPrompt()).not.toBeNull();

    await answerDiscardPrompt(user, "Discard proposal");

    expect(screen.queryByRole("alertdialog", { name: "Unsaved changes" })).toBeNull();
    expect(bridge.openCalls).toBe(0);
    expect(bridge.revertCalls).toEqual([]);
    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
  });

  it("sends nothing on Cancel, and the proposal stays open", async () => {
    const { bridge, canvas, card, user } = await withAProposalOpen();

    await addNoteByHand(canvas, EMPTY_SPACE);
    await answerDiscardPrompt(user, "Cancel");

    expect(bridge.commands).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(stillOpen(card)).toBe(true);
    expect(discardPrompt()).toBeNull();
  });

  it("asks when a note drag is let go, and Cancel leaves the note where it was", async () => {
    const { bridge, canvas, user } = await withAProposalOpen();
    await click(canvas, onHigh);
    const before = readout();

    await drag(canvas, onHigh, { clientX: onHigh.clientX + 96, clientY: onHigh.clientY + 40 });
    expect(bridge.commands).toEqual([]);
    await answerDiscardPrompt(user, "Cancel");

    expect(bridge.commands).toEqual([]);
    expect(readout()).toBe(before);
  });

  it("asks on ⌘Z: Discard proposal undoes, Cancel doesn't", async () => {
    const { bridge, user } = await withAProposalOpen();

    await pressKey("z", { metaKey: true });
    await answerDiscardPrompt(user, "Cancel");
    expect(bridge.undoCalls).toBe(0);

    await pressKey("z", { metaKey: true });
    await answerDiscardPrompt(user, "Discard proposal");
    expect(bridge.undoCalls).toBe(1);
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "undo" }, { type: "undo" }]);
  });

  it("asks on a chat card's Undo, and sends the undo of that step only on Discard proposal", async () => {
    const { bridge, user } = await renderApp([asks(settingsCall), says(SPED_UP), ...proposes]);
    theWriteKeepsTheSpeedUpDone(bridge);
    await askClaudeAndLeaveTheBox(user, "a bit faster", SPED_UP);
    await askClaudeAndLeaveTheBox(user, "make this busier", WROTE);
    const settingsCard = await screen.findByRole("group", { name: "Project changed" });

    await user.click(within(settingsCard).getByRole("button", { name: "Undo" }));
    await answerDiscardPrompt(user, "Cancel");
    expect(bridge.stepUndoCalls).toEqual([]);

    await user.click(within(settingsCard).getByRole("button", { name: "Undo" }));
    await answerDiscardPrompt(user, "Discard proposal");
    expect(bridge.stepUndoCalls).toEqual([SPED_UP_STEP]);
  });

  it("asks when a length would cut the proposal off, and Cancel puts the field back to the project's length", async () => {
    const { bridge, user } = await withAProposalOpen();
    bridge.respondWouldSetAside = (step) => step.type === "command" && step.command.type === "setLength";
    const lengthNow = barsField().value;

    await user.clear(barsField());
    await user.type(barsField(), "1{Enter}");
    await answerDiscardPrompt(user, "Cancel");

    await waitFor(() => expect(barsField().value).toBe(lengthNow));
    expect(bridge.commands).toEqual([]);
  });
});

describe("the discard prompt's keys", () => {
  it("cancels on Enter and on Escape, and neither accepts nor rejects the proposal while it is up", async () => {
    const { bridge, canvas, card, user } = await withAProposalOpen();

    await addNoteByHand(canvas, EMPTY_SPACE);
    await findDiscardPrompt();
    await user.keyboard("{Enter}");
    expect(discardPrompt()).toBeNull();

    await addNoteByHand(canvas, EMPTY_SPACE);
    await findDiscardPrompt();
    await user.keyboard("{Escape}");
    expect(discardPrompt()).toBeNull();

    expect(bridge.commands).toEqual([]);
    expect(bridge.acceptCalls).toEqual([]);
    expect(bridge.rejectCalls).toBe(0);
    expect(stillOpen(card)).toBe(true);
  });

  it("cancels on Enter even with Discard proposal focused", async () => {
    const { bridge, canvas, card } = await withAProposalOpen();

    await addNoteByHand(canvas, EMPTY_SPACE);
    const prompt = await findDiscardPrompt();
    within(prompt).getByRole("button", { name: "Discard proposal" }).focus();
    await act(async () => {
      fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Enter" });
    });

    expect(discardPrompt()).toBeNull();
    expect(bridge.commands).toEqual([]);
    expect(stillOpen(card)).toBe(true);
  });
});

describe("a change that keeps the proposal open", () => {
  it("asks nothing for the loop, the tempo or a mute", async () => {
    const { bridge, user } = await withAProposalOpen();
    theCoreKeepsTheProposalOpen(bridge);

    await drag(screen.getByLabelText("Ruler"), RULER_BAR_1.from, RULER_BAR_1.to);
    await letTheAppTakeInTheAnswer();
    await user.clear(field("Tempo"));
    await user.type(field("Tempo"), "96{Enter}");
    await user.click(screen.getByRole("button", { name: "Synth: mute" }));

    expect(discardPrompt()).toBeNull();
    expect(bridge.commands.map(({ type }) => type)).toEqual(["setCycle", "setTempo"]);
    expect(bridge.wouldSetAsideCalls.map((step) => step.type === "command" && step.command.type)).toEqual(["setCycle", "setTempo"]);
    expect(bridge.trackSettingCalls).toEqual([{ trackId: 1, setting: { type: "muted", on: true } }]);
  });
});

describe("with no proposal open", () => {
  it("asks nothing, and the edit goes straight through", async () => {
    const { bridge, canvas } = await renderApp();

    await addNoteByHand(canvas, EMPTY_SPACE);

    expect(discardPrompt()).toBeNull();
    expect(bridge.wouldSetAsideCalls).toEqual([]);
    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
  });
});

describe("Claude replacing the open proposal", () => {
  it("asks nothing: the open proposal is set aside with no prompt", async () => {
    const { bridge, card, user } = await withAProposalOpen([...proposes, asks(writeCall("w2")), says(WROTE_AGAIN)]);

    await askClaudeAndLeaveTheBox(user, "try again", WROTE_AGAIN);

    expect(discardPrompt()).toBeNull();
    expect(bridge.wouldSetAsideCalls).toEqual([]);
    expect(within(card).getByText("Set aside · Replaced by a newer proposal")).toBeTruthy();
  });
});

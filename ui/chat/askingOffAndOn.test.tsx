import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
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
import { addNoteByHand, GUTTER, low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const OTHER_EMPTY_SPACE = { clientX: GUTTER + 330, clientY: 230 };
const DONT_ASK_AGAIN = "Don't ask again";

type Fake = ReturnType<typeof createFakeBridge>;
type User = ReturnType<typeof userEvent.setup>;

async function renderApp({ asking, firstRead }: { asking: boolean; firstRead?: Promise<boolean> }) {
  const bridge = createFakeBridge(project);
  bridge.asking = asking;
  if (firstRead) bridge.askingBeforeDiscarding = () => firstRead;
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(asks(writeCall("w1")), says(WROTE), asks(writeCall("w2")), says(WROTE_AGAIN));
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  theCoreSetsTheProposalAsideOnEachStep(bridge);
  return { bridge, canvas, provider, user: userEvent.setup() };
}

function theCoreSetsTheProposalAsideOnEachStep(bridge: Fake) {
  bridge.respond = () => {
    bridge.setOpenProposalAside("handEdit");
    return { project, notes: [] };
  };
}

async function askClaude(user: User, words: string, answer: string) {
  await askClaudeAndLeaveTheBox(user, words, answer);
  return screen.getAllByRole("group", { name: "Proposed change" }).at(-1) as HTMLElement;
}

const addNotesSent = (bridge: Fake) => bridge.commands.filter(({ type }) => type === "addNote").length;

async function dontAskAgainBox() {
  const prompt = await findDiscardPrompt();
  return within(prompt).getByRole("checkbox", { name: DONT_ASK_AGAIN }) as HTMLInputElement;
}

async function tickDontAskAgain(user: User) {
  await user.click(await dontAskAgainBox());
}

describe("with asking turned off", () => {
  it("makes a hand edit with a proposal open with no dialog, and the card offers Bring back", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: false });
    const card = await askClaude(user, "make this busier", WROTE);

    await addNoteByHand(canvas, EMPTY_SPACE);
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.wouldSetAsideCalls).toEqual([]);
    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
    expect(await within(card).findByText("Set aside by an edit")).toBeTruthy();
    expect(within(card).getByRole("button", { name: "Bring back" })).toBeTruthy();
  });
});

describe("the dialog's Don't ask again box", () => {
  it("is offered unticked", async () => {
    const { canvas, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);

    await addNoteByHand(canvas, EMPTY_SPACE);

    expect((await dontAskAgainBox()).checked).toBe(false);
  });

  it("with Discard proposal makes the change and turns asking off, so the next edit asks nothing", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);

    await addNoteByHand(canvas, EMPTY_SPACE);
    await tickDontAskAgain(user);
    await answerDiscardPrompt(user, "Discard proposal");

    expect(bridge.settingAskingCalls).toEqual([false]);
    expect(addNotesSent(bridge)).toBe(1);

    const second = await askClaude(user, "try again", WROTE_AGAIN);
    await addNoteByHand(canvas, OTHER_EMPTY_SPACE);
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(addNotesSent(bridge)).toBe(2);
    expect(await within(second).findByText("Set aside by an edit")).toBeTruthy();
  });

  it("with Cancel changes nothing, the setting included, so the next edit asks again", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: true });
    const card = await askClaude(user, "make this busier", WROTE);

    await addNoteByHand(canvas, EMPTY_SPACE);
    await tickDontAskAgain(user);
    await answerDiscardPrompt(user, "Cancel");

    expect(bridge.settingAskingCalls).toEqual([]);
    expect(bridge.asking).toBe(true);
    expect(bridge.commands).toEqual([]);
    expect(stillOpen(card)).toBe(true);

    await addNoteByHand(canvas, EMPTY_SPACE);

    expect((await dontAskAgainBox()).checked).toBe(false);
  });
});

async function switchInSettings(bridge: Fake, user: User) {
  act(() => bridge.chooseSettingsFromMenu());
  const settings = await screen.findByRole("dialog", { name: "Settings" });
  await user.click(await within(settings).findByRole("checkbox", { name: "Ask Before Discarding a Proposal" }));
  await user.click(within(settings).getByRole("button", { name: "Done" }));
}

describe("Settings' Ask Before Discarding a Proposal", () => {
  it("turns asking back on", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: false });
    const card = await askClaude(user, "make this busier", WROTE);

    await switchInSettings(bridge, user);
    await addNoteByHand(canvas, EMPTY_SPACE);

    expect(await findDiscardPrompt()).toBeTruthy();
    expect(bridge.commands).toEqual([]);
    await answerDiscardPrompt(user, "Cancel");
    expect(stillOpen(card)).toBe(true);
  });

  it("turns asking off", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);

    await switchInSettings(bridge, user);
    await addNoteByHand(canvas, EMPTY_SPACE);
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
  });

  it("shows off after the discard prompt's Don't ask again", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);
    await addNoteByHand(canvas, EMPTY_SPACE);
    await tickDontAskAgain(user);
    await answerDiscardPrompt(user, "Discard proposal");

    act(() => bridge.chooseSettingsFromMenu());
    const settings = await screen.findByRole("dialog", { name: "Settings" });

    expect((await within(settings).findByRole<HTMLInputElement>("checkbox", { name: "Ask Before Discarding a Proposal" })).checked).toBe(false);
  });
});

describe("Settings and the discard prompt", () => {
  it("do not open over each other: SAW ▸ Settings… waits until the prompt is answered", async () => {
    const { bridge, canvas, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);
    await addNoteByHand(canvas, EMPTY_SPACE);
    await findDiscardPrompt();

    act(() => bridge.chooseSettingsFromMenu());

    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });
});

describe("the page's first read of the switch", () => {
  it("gives way to a change heard before the read comes back", async () => {
    let answerTheRead: (on: boolean) => void = () => {};
    const firstRead = new Promise<boolean>((answer) => {
      answerTheRead = answer;
    });
    const { bridge, canvas, user } = await renderApp({ asking: true, firstRead });
    await askClaude(user, "make this busier", WROTE);

    act(() => bridge.askingChangeHeard(false));
    await act(async () => answerTheRead(true));
    await addNoteByHand(canvas, EMPTY_SPACE);
    await letTheAppTakeInTheAnswer();

    expect(discardPrompt()).toBeNull();
    expect(bridge.commands).toEqual([expect.objectContaining({ type: "addNote" })]);
  });
});

describe("Claude and the switch", () => {
  it("are kept apart: nothing Claude is sent names it", async () => {
    const { provider, user } = await renderApp({ asking: true });
    await askClaude(user, "make this busier", WROTE);

    const sent = JSON.stringify(provider.requests.map(({ system, tools }) => ({ system, tools })));
    expect(sent).not.toMatch(/ask before discarding|don't ask again|asking before/i);
  });
});

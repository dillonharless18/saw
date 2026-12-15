import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelRequest, ToolCall } from "../model/provider";
import { claudeHasAnswered } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(scripts: Script[]) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={createFakeBridge(project)} createProvider={() => provider} />);
  return { provider, user: userEvent.setup() };
}

const tempo = {
  question: "How fast should the chorus be?",
  choices: [
    { label: "Keep 100 BPM", line: "The verse and chorus stay together." },
    { label: "Push to 112 BPM", line: "More drive, a clear lift." },
  ],
  recommended: 1,
};

const drums = {
  question: "Which drums under it?",
  choices: [
    { label: "Four on the floor", line: "A kick on every beat." },
    { label: "Breakbeat", line: "" },
  ],
  recommended: -1,
};

const asking = (...questions: unknown[]): ToolCall => ({ id: "q1", name: "ask_user", input: { questions } });

const theCard = () => screen.findByRole("group", { name: "Claude asks" });
const choice = (card: HTMLElement, label: string) => within(card).getByRole("button", { name: new RegExp(`^${label}`) });

const toolResult = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "toolResults" ? last.results.map((result) => result.content) : [];
};

async function ask(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

describe("a question Claude asks with a card", () => {
  it("shows the question, each choice with its line, the recommended one first and marked, and Other", async () => {
    const { user } = await renderApp([asks(asking(tempo)), says("112 it is.")]);
    await ask(user, "make the chorus lift");
    const card = await theCard();

    expect(within(card).getByText("How fast should the chorus be?")).toBeTruthy();
    const buttons = within(card).getAllByRole("button").map((button) => button.textContent);
    expect(buttons.slice(0, 2)).toEqual([
      "Push to 112 BPMRecommendedMore drive, a clear lift.",
      "Keep 100 BPMThe verse and chorus stay together.",
    ]);
    expect(within(card).getByRole("textbox", { name: "Other…" })).toBeTruthy();
  });

  it("is answered by a click, and Claude carries on in the same reply with the answer", async () => {
    const { provider, user } = await renderApp([asks(asking(tempo)), says("112 it is.")]);
    await ask(user, "make the chorus lift");
    const waiting = await theCard();
    await new Promise((later) => setTimeout(later, 50));

    expect(provider.requests).toHaveLength(1);
    expect(within(waiting).getByRole("button", { name: /^Keep 100 BPM/ })).toBeTruthy();
    await user.click(choice(waiting, "Push to 112 BPM"));
    await screen.findByText("112 it is.");
    await claudeHasAnswered();

    expect(toolResult(provider.requests[1])).toEqual(['How fast should the chorus be? The user chose "Push to 112 BPM".']);
    const card = await theCard();
    expect(within(card).getByText("Push to 112 BPM")).toBeTruthy();
    expect(within(card).queryByRole("button", { name: /Keep 100 BPM/ })).toBeNull();
  });

  it("is answered by a message typed in the box instead, with that text, without stopping the reply", async () => {
    const { provider, user } = await renderApp([asks(asking(tempo)), says("Half time, then.")]);
    await ask(user, "make the chorus lift");
    await theCard();

    expect(screen.getByText(/Enter answers Claude's question with this/)).toBeTruthy();
    await user.type(screen.getByLabelText("Ask Claude"), "actually, half time{Enter}");
    await screen.findByText("Half time, then.");
    await claudeHasAnswered();

    expect(provider.requests).toHaveLength(2);
    expect(toolResult(provider.requests[1])).toEqual(['How fast should the chorus be? The user did not choose and wrote this instead: "actually, half time".']);
    expect(within(await theCard()).getByText("actually, half time")).toBeTruthy();
  });

  it("is answered with words typed in Other", async () => {
    const { provider, user } = await renderApp([asks(asking(tempo)), says("105, then.")]);
    await ask(user, "make the chorus lift");
    const card = await theCard();

    await user.type(within(card).getByRole("textbox", { name: "Other…" }), "105 BPM{Enter}");
    await screen.findByText("105, then.");

    expect(toolResult(provider.requests[1])).toEqual(['How fast should the chorus be? The user typed their own answer: "105 BPM".']);
  });

  it("asks several questions in one card, each answered in turn", async () => {
    const { provider, user } = await renderApp([asks(asking(tempo, drums)), says("Done.")]);
    await ask(user, "make the chorus lift");
    const card = await theCard();

    expect(within(card).queryByText("Which drums under it?")).toBeNull();
    await user.click(choice(card, "Keep 100 BPM"));
    expect(within(card).getByText("Which drums under it?")).toBeTruthy();
    await user.click(choice(card, "Breakbeat"));
    await screen.findByText("Done.");

    expect(toolResult(provider.requests[1])).toEqual([
      'How fast should the chorus be? The user chose "Keep 100 BPM".\nWhich drums under it? The user chose "Breakbeat".',
    ]);
  });

  it("ends unanswered when the user stops the reply", async () => {
    const { user } = await renderApp([asks(asking(tempo))]);
    await ask(user, "make the chorus lift");
    await theCard();

    await user.click(within(screen.getByRole("complementary", { name: "Chat" })).getByRole("button", { name: "Stop" }));
    await claudeHasAnswered();

    const card = await theCard();
    expect(within(card).getByText("Not answered")).toBeTruthy();
    expect(within(card).queryByRole("textbox", { name: "Other…" })).toBeNull();
  });

  it("is offered to Claude as ask_user, and the prompt says to ask only for the user's decisions", async () => {
    const { provider, user } = await renderApp([says("Sure.")]);
    await ask(user, "hello");
    await screen.findByText("Sure.");

    expect(offeredTool(provider.requests[0], "ask_user").strict).toBe(false);
    expect(SYSTEM_PROMPT).toMatch(/ask_user/);
    expect(SYSTEM_PROMPT).toMatch(/a decision is the user's/);
    expect(SYSTEM_PROMPT).toMatch(/Never use it for what you can settle yourself/);
  });
});

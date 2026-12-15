import { describe, expect, it } from "vitest";

import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";
import { ask } from "./chat";
import type { ToolCall } from "./provider";
import { answersForModel, askedCard, withAnswer, type Question } from "./questions";
import { askUserTool } from "./tools";

const tempoCall: ToolCall = {
  id: "q1",
  name: "ask_user",
  input: {
    questions: [
      {
        question: "How fast?",
        choices: [
          { label: "Keep 100 BPM", line: "Stays together." },
          { label: "112 BPM", line: "More drive." },
        ],
        recommended: 1,
      },
    ],
  },
};

function waitingForTheUser() {
  const asked: Question[][] = [];
  let answer: (text: string) => void = () => {};
  const ask = (questions: readonly Question[]) => {
    asked.push([...questions]);
    return new Promise<string>((answered) => (answer = answered));
  };
  return { asked, ask, answer: (text: string) => answer(text) };
}

const untilAsked = async (asked: readonly unknown[]) => {
  while (asked.length === 0) await new Promise((tick) => setTimeout(tick, 0));
};

describe("the ask_user tool", () => {
  it("waits for the user's answer, and the turn carries on with it as the tool's result", async () => {
    const provider = createScriptedProvider(asks(tempoCall), says("112 it is."));
    const user = waitingForTheUser();

    const replying = ask({ provider, tools: [askUserTool(user.ask)], system: "" }, [], "make the chorus lift", () => {});
    await untilAsked(user.asked);

    expect(provider.requests).toHaveLength(1);
    expect(user.asked[0][0].choices[0]).toEqual({ label: "112 BPM", line: "More drive.", recommended: true });

    const card = withAnswer(askedCard(user.asked[0]), { how: "chose", said: "112 BPM" });
    user.answer(answersForModel(card));
    const result = await replying;

    expect(result.outcome).toEqual({ status: "answered", text: "112 it is." });
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "q1", content: 'How fast? The user chose "112 BPM".', isError: false }],
    });
  });

  it("refuses questions it cannot show, without asking", async () => {
    const user = waitingForTheUser();

    await expect(askUserTool(user.ask).run({ questions: [] })).rejects.toThrow(/1 to 4 questions/);
    expect(user.asked).toEqual([]);
  });

  it("passes the reply's stop signal to the waiting card", async () => {
    let given: AbortSignal | undefined;
    const tool = askUserTool(async (_questions, signal) => {
      given = signal;
      return "";
    });
    const stopper = new AbortController();

    await tool.run(tempoCall.input, stopper.signal);

    expect(given).toBe(stopper.signal);
  });
});

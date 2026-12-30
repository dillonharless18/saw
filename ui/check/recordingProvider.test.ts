import { describe, expect, it } from "vitest";

import type { CreateProvider } from "../model/askingAsKept";
import { CLAUDE_OPUS_5_6 } from "../model/claudeModels";
import { ModelError, type ModelEvent, type ModelProvider, type ModelRequest } from "../model/provider";
import { callOn, spends } from "../testing/scriptedProvider";
import { LIMIT_REACHED, recorder } from "./recordingProvider";

const readProfile = async () => {
  throw new Error("not read here");
};

const answering = (events: () => AsyncIterable<ModelEvent>, sent: ModelRequest[] = []): CreateProvider => () => {
  const provider: ModelProvider = {
    streamTurn: (request) => {
      sent.push(request);
      return events();
    },
  };
  return provider;
};

async function asked(provider: ModelProvider, request: ModelRequest) {
  const events: ModelEvent[] = [];
  for await (const event of provider.streamTurn(request)) events.push(event);
  return events;
}

const afterATool: ModelRequest = {
  system: "s",
  tools: [],
  messages: [
    { role: "user", text: "make the bass a bit quieter" },
    { role: "toolResults", results: [{ callId: "c1", content: "Bass: 80% → 60%", isError: false }] },
  ],
};

describe("the recorder on SAW's own provider", () => {
  it("passes every event through and records what Claude called and answered, the tool results sent back, and the cost", async () => {
    const reply = spends([callOn({ cacheWritten1h: 10_000, output: 500 }, CLAUDE_OPUS_5_6)], "Done.", { id: "t1", name: "mix_track", input: { track: "Bass" } });
    const watching = recorder(answering(async function* () {
      yield* reply;
    }), { runId: "r", limitDollars: 10, spentBefore: 0 });

    const events = await asked(watching.createProvider("key", readProfile), afterATool);
    const [call] = watching.calls();

    expect(events).toEqual(reply);
    expect(call?.toolCalls).toEqual([{ name: "mix_track", input: { track: "Bass" } }]);
    expect(call?.text).toBe("Done.");
    expect(call?.toolResultsSent).toEqual([{ content: "Bass: 80% → 60%", isError: false }]);
    expect(call?.tokens.cacheWritten1h).toBe(10_000);
    expect(call?.dollars).toBeCloseTo(10_000 * 8e-6 + 500 * 20e-6, 8);
    expect(watching.inFlight()).toBe(0);
  });

  it("records what a failed call had spent", async () => {
    const unreached = new ModelError("network", "Could not reach Anthropic.", [callOn({ output: 1_000 }, CLAUDE_OPUS_5_6)]);
    const watching = recorder(answering(async function* () {
      yield { type: "text", delta: "Let me" };
      throw unreached;
    }), { runId: "r", limitDollars: 10, spentBefore: 0 });

    await expect(asked(watching.createProvider("key", readProfile), afterATool)).rejects.toThrow("Could not reach Anthropic.");
    expect(watching.calls()[0]?.failure).toBe("Could not reach Anthropic.");
    expect(watching.calls()[0]?.dollars).toBeCloseTo(0.02, 8);
  });

  it("sends nothing more once the run's limit is reached", async () => {
    const sent: ModelRequest[] = [];
    const watching = recorder(answering(async function* () {
      yield* spends([callOn({ output: 1_000 }, CLAUDE_OPUS_5_6)], "ok");
    }, sent), { runId: "r", limitDollars: 1, spentBefore: 0.99 });
    const provider = watching.createProvider("key", readProfile);

    await asked(provider, afterATool);
    await expect(asked(provider, afterATool)).rejects.toThrow(LIMIT_REACHED);
    expect(sent).toHaveLength(1);
    expect(watching.calls()[1]?.failure).toBe(LIMIT_REACHED);
    expect(watching.calls()[1]?.dollars).toBe(0);
  });
});

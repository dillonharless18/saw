import { describe, expect, it } from "vitest";

import { asks, createScriptedProvider, says, turn } from "../testing/scriptedProvider";
import { ask, MAX_TURNS, type ChatEvent, type Tool } from "./chat";
import type { ModelMessage, ToolCall } from "./provider";

const SYSTEM = "You are a test.";

/** A tool that echoes its input, or fails when told to. */
function echoTool(calls: unknown[] = []): Tool {
  return {
    spec: { name: "echo", description: "Echo", inputSchema: { type: "object" } },
    async run(input) {
      calls.push(input);
      if ((input as { fail?: boolean }).fail) throw new Error("echo refused");
      return `echoed ${JSON.stringify(input)}`;
    },
  };
}

const call = (id: string, input: unknown, name = "echo"): ToolCall => ({ id, name, input });

function collect() {
  const events: ChatEvent[] = [];
  return { events, onEvent: (e: ChatEvent) => events.push(e) };
}

describe("asking the model a question", () => {
  it("streams the reply and returns it with the grown conversation", async () => {
    const provider = createScriptedProvider(says("Two ", "notes."));
    const { events, onEvent } = collect();

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "what is here?", onEvent);

    expect(result.outcome).toEqual({ status: "answered", text: "Two notes." });
    expect(events).toEqual([
      { type: "text", delta: "Two " },
      { type: "text", delta: "notes." },
    ]);
    expect(provider.requests[0].system).toBe(SYSTEM);
    expect(provider.requests[0].messages).toEqual([{ role: "user", text: "what is here?" }]);
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant"]);
  });

  it("sends the earlier conversation along, model turns unchanged", async () => {
    const earlier = turn("An earlier answer.");
    const history: ModelMessage[] = [
      { role: "user", text: "first" },
      { role: "assistant", turn: earlier },
    ];
    const provider = createScriptedProvider(says("Second answer."));

    const result = await ask({ provider, tools: [], system: SYSTEM }, history, "second", () => {});

    expect(provider.requests[0].messages).toEqual([...history, { role: "user", text: "second" }]);
    expect(provider.requests[0].messages[1]).toHaveProperty("turn.raw", earlier.raw);
    expect(result.history).toHaveLength(4);
    expect(history).toHaveLength(2); // the caller's list is not touched
  });

  it("runs the tools the model asks for and hands back their results", async () => {
    const ran: unknown[] = [];
    const provider = createScriptedProvider(asks(call("a", { n: 1 }), call("b", { n: 2 })), says("Done."));
    const { events, onEvent } = collect();

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", onEvent);

    expect(ran).toEqual([{ n: 1 }, { n: 2 }]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [
        { callId: "a", content: 'echoed {"n":1}', isError: false },
        { callId: "b", content: 'echoed {"n":2}', isError: false },
      ],
    });
    expect(provider.requests[1].tools.map((t) => t.name)).toEqual(["echo"]);
    expect(events).toContainEqual({ type: "tool", call: call("a", { n: 1 }) });
    expect(result.outcome).toEqual({ status: "answered", text: "Done." });
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant", "toolResults", "assistant"]);
  });

  it("tells the model when a tool fails or does not exist, and carries on", async () => {
    const provider = createScriptedProvider(
      asks(call("a", { fail: true }), call("b", {}, "no_such_tool")),
      says("Sorry."),
    );

    const result = await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", () => {});

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [
        { callId: "a", content: "echo refused", isError: true },
        { callId: "b", content: "Unknown tool: no_such_tool", isError: true },
      ],
    });
    expect(result.outcome).toEqual({ status: "answered", text: "Sorry." });
  });

  it("drops text streamed before a turn that started over", async () => {
    const provider = createScriptedProvider([
      { type: "text", delta: "Abandoned" },
      { type: "restart" },
      { type: "text", delta: "Kept" },
      { type: "turn", turn: turn("Kept") },
    ]);
    const { events, onEvent } = collect();

    await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent);

    expect(events).toEqual([
      { type: "text", delta: "Abandoned" },
      { type: "restart" },
      { type: "text", delta: "Kept" },
    ]);
  });
});

describe("turns that must not be acted on", () => {
  it("never runs tools from a refused turn, and forgets the exchange", async () => {
    const ran: unknown[] = [];
    const provider = createScriptedProvider([
      { type: "turn", turn: turn("", "refused", [call("a", { n: 1 })]) },
    ]);
    const history: ModelMessage[] = [{ role: "user", text: "first" }, { role: "assistant", turn: turn("ok") }];

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, history, "go", () => {});

    expect(ran).toEqual([]);
    expect(result.outcome).toEqual({ status: "refused" });
    expect(result.history).toEqual(history);
    expect(provider.requests).toHaveLength(1);
  });

  it("never runs tools from a turn cut off mid-output", async () => {
    const ran: unknown[] = [];
    const provider = createScriptedProvider([
      { type: "turn", turn: turn("So far", "truncated", [call("a", { n: 1 })]) },
    ]);

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(ran).toEqual([]);
    expect(result.outcome).toEqual({ status: "truncated", text: "So far" });
    expect(result.history).toEqual([]);
  });

  it("gives up when the model keeps asking for tools", async () => {
    const ran: unknown[] = [];
    const endless = Array.from({ length: MAX_TURNS + 3 }, (_, i) => asks(call(`c${i}`, { n: i })));
    const provider = createScriptedProvider(...endless);

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(result.outcome).toEqual({ status: "gaveUp" });
    expect(provider.requests).toHaveLength(MAX_TURNS);
    expect(result.history).toEqual([]);
  });

  it("lets a provider failure through to the caller", async () => {
    const provider = createScriptedProvider(new Error("network down"));
    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {})).rejects.toThrow("network down");
  });
});

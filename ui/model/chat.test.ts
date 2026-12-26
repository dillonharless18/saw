import { describe, expect, it } from "vitest";

import { asks, createScriptedProvider, says, stalls, turn } from "../testing/scriptedProvider";
import { ask, createInbox, MAX_TOOL_CALLS, nextAfter, NOT_RUN, sentMidTask, stoppedNote, type ChatEvent, type Inbox, type Tool } from "./chat";
import { ModelError, type ModelEvent, type ModelMessage, type ModelTurn, type ToolCall } from "./provider";
import { NO_TOKENS, type CallUsage } from "./usage";
import { cutOffNote } from "./workDone";

const SYSTEM = "You are a test.";

function echoTool(calls: unknown[] = []): Tool {
  return {
    spec: { name: "echo", description: "Echo", inputSchema: { type: "object" }, strict: false },
    async run(input) {
      calls.push(input);
      if ((input as { fail?: boolean }).fail) throw new Error("echo refused");
      return `echoed ${JSON.stringify(input)}`;
    },
  };
}

const call = (id: string, input: unknown, name = "echo"): ToolCall => ({ id, name, input });

function roundsMaking(total: number, perRound: number) {
  const ids = Array.from({ length: total }, (_, i) => i);
  const rounds = Array.from({ length: Math.ceil(total / perRound) }, (_, r) => ids.slice(r * perRound, (r + 1) * perRound));
  return rounds.map((round) => asks(...round.map((i) => call(`c${i}`, { n: i }))));
}

function collect() {
  const events: ChatEvent[] = [];
  return { events, onEvent: (e: ChatEvent) => events.push(e) };
}

describe("asking the model a question", () => {
  it("sends the pictures of a question with its words", async () => {
    const provider = createScriptedProvider(says("A compressor."));
    const pictures = [{ mediaType: "image/png" as const, data: "iVBORw0KGgo=" }];

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], { text: "what plugin is this?", pictures }, () => {});

    expect(provider.requests[0].messages).toEqual([{ role: "user", text: "what plugin is this?", pictures }]);
    expect(result.history[0]).toEqual({ role: "user", text: "what plugin is this?", pictures });
  });

  it("hands Claude the pictures a tool gives back, with the tool's words", async () => {
    const provider = createScriptedProvider(asks(call("c1", {}, "look")), says("Balanced."));
    const pictures = [{ mediaType: "image/png" as const, data: "iVBORw0KGgo=" }];
    const look: Tool = {
      spec: { name: "look", description: "Look", inputSchema: { type: "object" }, strict: false },
      run: async () => ({ text: "The window.", pictures }),
    };

    await ask({ provider, tools: [look], system: SYSTEM }, [], "does it look balanced?", () => {});

    expect(provider.requests[1].messages[2]).toEqual({ role: "toolResults", results: [{ callId: "c1", content: "The window.", isError: false, pictures }] });
  });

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
    expect(history, "the caller's list is not touched").toHaveLength(2);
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

  it("says Claude is thinking again before each round after the first, after that round's tools ran", async () => {
    const provider = createScriptedProvider(asks(call("a", { n: 1 })), asks(call("b", { n: 2 })), says("Done."));
    const { events, onEvent } = collect();

    await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", onEvent);

    expect(events).toEqual([
      { type: "tool", call: call("a", { n: 1 }) },
      { type: "toolEnded", call: call("a", { n: 1 }), outcome: "done" },
      { type: "thinking" },
      { type: "tool", call: call("b", { n: 2 }) },
      { type: "toolEnded", call: call("b", { n: 2 }), outcome: "done" },
      { type: "thinking" },
      { type: "text", delta: "Done." },
    ]);
  });

  it("says nothing of thinking again after the round that reaches the cap", async () => {
    const provider = createScriptedProvider(...roundsMaking(MAX_TOOL_CALLS, MAX_TOOL_CALLS / 2));
    const { events, onEvent } = collect();

    await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", onEvent);

    expect(events.at(-1)).toMatchObject({ type: "toolEnded" });
    expect(events.filter((event) => event.type === "thinking")).toHaveLength(1);
  });

  it("tells the model when a tool fails or does not exist, and carries on", async () => {
    const provider = createScriptedProvider(
      asks(call("a", { fail: true }), call("b", {}, "no_such_tool")),
      says("Sorry."),
    );

    const { events, onEvent } = collect();

    const result = await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", onEvent);

    expect(events.filter((event) => event.type === "toolEnded")).toEqual([
      { type: "toolEnded", call: call("a", { fail: true }), outcome: "refused" },
      { type: "toolEnded", call: call("b", {}, "no_such_tool"), outcome: "refused" },
    ]);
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
    const endless = Array.from({ length: MAX_TOOL_CALLS + 3 }, (_, i) => asks(call(`c${i}`, { n: i })));
    const provider = createScriptedProvider(...endless);

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(result.outcome).toEqual({ status: "gaveUp", work: { steps: MAX_TOOL_CALLS, written: [], empty: [] } });
    expect(provider.requests).toHaveLength(MAX_TOOL_CALLS);
    expect(ran).toHaveLength(MAX_TOOL_CALLS);
  });

  it("keeps a cut-off exchange in the history, with a note of what was done, for the next question", async () => {
    const earlier: ModelMessage[] = [{ role: "user", text: "first" }, { role: "assistant", turn: turn("Hi.") }];
    const writing = Array.from({ length: MAX_TOOL_CALLS }, (_, i) =>
      asks(call(`w${i}`, { track: "Drums", start_bar: i + 1, end_bar: i + 1, notes: "", variation: "", extend: false }, "write_notes")),
    );
    const writeNotes: Tool = { ...echoTool(), spec: { ...echoTool().spec, name: "write_notes" } };
    const provider = createScriptedProvider(...writing, says("Carrying on."));
    const setup = { provider, tools: [writeNotes], system: SYSTEM };

    const cutOff = await ask(setup, earlier, "make me a track", () => {});
    await ask(setup, cutOff.history, "carry on", () => {});

    const work = { steps: MAX_TOOL_CALLS, written: [{ track: "Drums", bars: [{ start: 1, end: MAX_TOOL_CALLS }] }], empty: [] };
    expect(cutOff.outcome).toEqual({ status: "gaveUp", work });
    const sentNext = provider.requests.at(-1)?.messages ?? [];
    expect(sentNext.slice(0, 3)).toEqual([...earlier, { role: "user", text: "make me a track" }]);
    expect(sentNext.filter((m) => m.role === "toolResults")).toHaveLength(MAX_TOOL_CALLS);
    expect(sentNext.slice(-2)).toEqual([
      { role: "user", text: cutOffNote(work) },
      { role: "user", text: "carry on" },
    ]);
  });

  it("allows 40 tool calls a question", () => {
    expect(MAX_TOOL_CALLS).toBe(40);
  });

  it("finishes a question whose rounds make one call fewer than the cap in all", async () => {
    const ran: unknown[] = [];
    const provider = createScriptedProvider(...roundsMaking(MAX_TOOL_CALLS - 1, 3), says("All written."));

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(ran).toHaveLength(MAX_TOOL_CALLS - 1);
    expect(result.outcome).toEqual({ status: "answered", text: "All written." });
  });

  it("counts each call of a round, stopping before the round that would start past the cap", async () => {
    const ran: unknown[] = [];
    const rounds = roundsMaking(MAX_TOOL_CALLS, 4);
    const provider = createScriptedProvider(...rounds, says("never asked for"));

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(ran).toHaveLength(MAX_TOOL_CALLS);
    expect(provider.requests).toHaveLength(rounds.length);
    expect(result.outcome).toMatchObject({ status: "gaveUp" });
  });

  it("runs every call of the round that crosses the cap, then stops", async () => {
    const ran: unknown[] = [];
    const nearly = Array.from({ length: MAX_TOOL_CALLS - 2 }, (_, i) => asks(call(`c${i}`, { n: i })));
    const crossing = asks(...Array.from({ length: 5 }, (_, j) => call(`x${j}`, { n: j })));
    const provider = createScriptedProvider(...nearly, crossing, says("never asked for"));

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(ran).toHaveLength(MAX_TOOL_CALLS + 3);
    expect(provider.requests).toHaveLength(MAX_TOOL_CALLS - 1);
    expect(result.outcome).toMatchObject({ status: "gaveUp" });
  });

  it("lets a provider failure through to the caller", async () => {
    const provider = createScriptedProvider(new Error("network down"));
    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {})).rejects.toThrow("network down");
  });
});

describe("a reply the user stops", () => {
  it("ends as stopped with the text that had arrived, and keeps the question for the model", async () => {
    const provider = createScriptedProvider(stalls("Two notes, ", "a fif"));
    const stop = new AbortController();
    const seen: string[] = [];
    const onEvent = (event: ChatEvent) => {
      if (event.type !== "text") return;
      seen.push(event.delta);
      if (seen.length === 2) stop.abort();
    };

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "what is here?", onEvent, stop.signal);

    expect(result.outcome).toEqual({ status: "stopped", text: "Two notes, a fif" });
    expect(result.history).toEqual([
      { role: "user", text: "what is here?" },
      { role: "user", text: stoppedNote("Two notes, a fif") },
    ]);
    expect(stoppedNote("Two notes, a fif")).toContain("Two notes, a fif");
  });

  it("finishes the call under way once stopped, starts no further tool or turn, and tells the model which were not run", async () => {
    const ran: unknown[] = [];
    const stop = new AbortController();
    const tool = echoTool(ran);
    const stopping: Tool = {
      spec: tool.spec,
      async run(input) {
        stop.abort();
        return tool.run(input);
      },
    };
    const calls = asks(call("a", { n: 1 }), call("b", { n: 2 }));
    const provider = createScriptedProvider(calls, says("Never asked for."));

    const result = await ask({ provider, tools: [stopping], system: SYSTEM }, [], "go", () => {}, stop.signal);

    expect(ran).toEqual([{ n: 1 }]);
    expect(provider.requests).toHaveLength(1);
    expect(result.outcome).toEqual({ status: "stopped", text: "" });
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant", "toolResults", "user"]);
    expect(result.history[2]).toEqual({
      role: "toolResults",
      results: [
        { callId: "a", content: 'echoed {"n":1}', isError: false },
        { callId: "b", content: NOT_RUN, isError: true },
      ],
    });
    expect(result.history[3]).toEqual({ role: "user", text: stoppedNote("") });
  });

  it("asks the model nothing when it was stopped before it began", async () => {
    const provider = createScriptedProvider(says("Never sent."));
    const stop = new AbortController();
    stop.abort();

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {}, stop.signal);

    expect(provider.requests).toHaveLength(0);
    expect(result.outcome).toEqual({ status: "stopped", text: "" });
  });

  it("takes whatever the dropped request throws as the stop", async () => {
    // oxlint-disable-next-line require-yield -- a reply that fails before its first event
    const provider = createScriptedProvider(async function* (signal) {
      await new Promise<never>((_, reject) => signal?.addEventListener("abort", () => reject(new Error("closed"))));
    });
    const stop = new AbortController();
    const asked = ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {}, stop.signal);
    await Promise.resolve();
    stop.abort();
    expect((await asked).outcome).toEqual({ status: "stopped", text: "" });
  });

  it("still reports a failure that was not the stop", async () => {
    const provider = createScriptedProvider(new Error("network down"));
    const stop = new AbortController();
    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {}, stop.signal)).rejects.toThrow(
      "network down",
    );
  });
});

describe("what ask does at its edges", () => {
  it("fails when the provider ends a turn without a result", async () => {
    const provider = createScriptedProvider([{ type: "text", delta: "Half" }]);
    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", () => {})).rejects.toThrow(
      "the model provider ended a turn without a result",
    );
  });

  it("ends as stopped, keeping every round, when stopped while the last round allowed runs its tools", async () => {
    const stop = new AbortController();
    const rounds = MAX_TOOL_CALLS / 2;
    const last = rounds - 1;
    const stopping: Tool = {
      spec: echoTool().spec,
      async run(input) {
        if ((input as { n: number }).n === last) stop.abort();
        return "ran";
      },
    };
    const endless = Array.from({ length: rounds }, (_, i) => asks(call(`c${i}`, { n: i }), call(`d${i}`, { n: -1 })));
    const provider = createScriptedProvider(...endless);

    const result = await ask({ provider, tools: [stopping], system: SYSTEM }, [], "go", () => {}, stop.signal);

    expect(provider.requests).toHaveLength(rounds);
    expect(result.outcome).toEqual({ status: "stopped", text: "" });
    expect(result.history).toHaveLength(2 + 2 * rounds);
    expect(result.history.at(-2)).toEqual({
      role: "toolResults",
      results: [
        { callId: `c${last}`, content: "ran", isError: false },
        { callId: `d${last}`, content: NOT_RUN, isError: true },
      ],
    });
    expect(result.history.at(-1)).toEqual({ role: "user", text: stoppedNote("") });
  });

  it("cuts a turn that had just finished when the stop came with its last event", async () => {
    const stop = new AbortController();
    const ran: unknown[] = [];
    const provider = createScriptedProvider(async function* () {
      yield { type: "text", delta: "Shown" } as const;
      stop.abort();
      yield { type: "turn", turn: turn("Shown", "tools", [call("a", { n: 1 })]) } as const;
    });

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {}, stop.signal);

    expect(ran).toEqual([]);
    expect(result.outcome).toEqual({ status: "stopped", text: "Shown" });
    expect(result.history).toEqual([
      { role: "user", text: "go" },
      { role: "user", text: stoppedNote("Shown") },
    ]);
  });

  it("answers a turn that stops for tools but names none", async () => {
    const provider = createScriptedProvider([{ type: "turn", turn: turn("Nothing to run.", "tools", []) }]);

    const result = await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", () => {});

    expect(result.outcome).toEqual({ status: "answered", text: "Nothing to run." });
    expect(provider.requests).toHaveLength(1);
  });

  it("answers a turn that ended for some other reason, running none of its tools", async () => {
    const ran: unknown[] = [];
    const provider = createScriptedProvider([{ type: "turn", turn: turn("Odd.", "other", [call("a", { n: 1 })]) }]);

    const result = await ask({ provider, tools: [echoTool(ran)], system: SYSTEM }, [], "go", () => {});

    expect(ran).toEqual([]);
    expect(result.outcome).toEqual({ status: "answered", text: "Odd." });
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant"]);
  });

  it("sends a restart on and forgets the text before it, so a stop after it keeps only the new text", async () => {
    const stop = new AbortController();
    const { events, onEvent } = collect();
    const provider = createScriptedProvider(async function* () {
      yield { type: "text", delta: "Old" } as const;
      yield { type: "restart" } as const;
      yield { type: "text", delta: "New" } as const;
      stop.abort();
      throw new Error("closed");
    });

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);

    expect(events.map((e) => e.type)).toEqual(["text", "restart", "text"]);
    expect(result.outcome).toEqual({ status: "stopped", text: "New" });
  });
});

describe("what follows a streamed turn", () => {
  const USER_STOPPED = true;
  const NOT_STOPPED = false;

  it("is the stop, with the text seen so far, when the user stopped it, even with no turn", () => {
    expect(nextAfter({ turn: null, textSoFar: "Half" }, USER_STOPPED)).toEqual({ kind: "stopped", text: "Half" });
  });

  it("fails when the turn ended without a result and the user did not stop it", () => {
    expect(() => nextAfter({ turn: null, textSoFar: "Half" }, NOT_STOPPED)).toThrow("the model provider ended a turn without a result");
  });

  it("abandons a refused turn, and a turn cut off mid-output with its text", () => {
    const refused = turn("No.", "refused", [call("a", {})]);
    const truncated = turn("Cut", "truncated", [call("a", {})]);
    expect(nextAfter({ turn: refused, textSoFar: "No." }, NOT_STOPPED)).toEqual({ kind: "abandoned", outcome: { status: "refused" } });
    expect(nextAfter({ turn: truncated, textSoFar: "Cut" }, NOT_STOPPED)).toEqual({
      kind: "abandoned",
      outcome: { status: "truncated", text: "Cut" },
    });
  });

  it("runs the tools a turn that stopped for tools names", () => {
    const asking = turn("", "tools", [call("a", { n: 1 })]);
    expect(nextAfter({ turn: asking, textSoFar: "" }, NOT_STOPPED)).toEqual({ kind: "runTools", turn: asking });
  });

  it("answers a turn that stopped for tools but names none", () => {
    const namingNone = turn("Nothing to run.", "tools", []);
    expect(nextAfter({ turn: namingNone, textSoFar: "Nothing to run." }, NOT_STOPPED)).toEqual({ kind: "answered", turn: namingNone });
  });
});

function heldTool(whileRunning: () => void): Tool {
  return {
    spec: { name: "slow", description: "Slow", inputSchema: { type: "object" }, strict: false },
    async run() {
      whileRunning();
      return "done slowly";
    },
  };
}

function putting(inbox: Inbox, ...texts: string[]) {
  return () => texts.forEach((text) => inbox.put({ role: "user", text }));
}

describe("what each turn spent", () => {
  const spending = (cacheRead: number): CallUsage[] => [{ model: "claude-opus-5-5", tokens: { ...NO_TOKENS, cacheRead } }];
  const spentIn = (events: ChatEvent[]) => events.flatMap((event) => (event.type === "spent" ? [event.calls] : []));
  const turnSpending = (text: string, stop: Parameters<typeof turn>[1], calls: CallUsage[], toolCalls: ToolCall[] = []): ModelEvent[] => [
    { type: "turn", turn: turn(text, stop, toolCalls, calls) },
  ];

  it("reports the calls of every turn of a tool loop, in order", async () => {
    const provider = createScriptedProvider(
      turnSpending("", "tools", spending(1), [call("a", { n: 1 })]),
      turnSpending("", "tools", spending(2), [call("b", { n: 2 })]),
      turnSpending("Done.", "end", spending(3)),
    );
    const { events, onEvent } = collect();

    await ask({ provider, tools: [echoTool()], system: SYSTEM }, [], "go", onEvent);

    expect(spentIn(events)).toEqual([spending(1), spending(2), spending(3)]);
  });

  it.each([
    ["a refused turn", "refused" as const],
    ["a turn cut off mid-output", "truncated" as const],
  ])("reports the calls of %s, though the exchange is forgotten", async (_case, stop) => {
    const provider = createScriptedProvider(turnSpending("", stop, spending(7)));
    const { events, onEvent } = collect();

    await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent);

    expect(spentIn(events)).toEqual([spending(7)]);
  });

  it("reports the calls of a turn that finished as the user stopped it", async () => {
    const stop = new AbortController();
    const provider = createScriptedProvider(async function* () {
      stop.abort();
      yield* turnSpending("Shown", "end", spending(5));
    });
    const { events, onEvent } = collect();

    await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);

    expect(spentIn(events)).toEqual([spending(5)]);
  });

  it("reports the calls a failure carries, then lets the failure through", async () => {
    const provider = createScriptedProvider(new ModelError("network", "Could not reach Anthropic.", spending(9)));
    const { events, onEvent } = collect();

    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent)).rejects.toBeInstanceOf(ModelError);

    expect(spentIn(events)).toEqual([spending(9)]);
  });

  it("reports the calls of a reply stopped partway, which the dropped request carries", async () => {
    const stop = new AbortController();
    const provider = createScriptedProvider(async function* () {
      yield { type: "text", delta: "Bar 1 " } as const;
      stop.abort();
      throw new ModelError("other", "Request was aborted.", spending(4));
    });
    const { events, onEvent } = collect();

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);

    expect(result.outcome.status).toBe("stopped");
    expect(spentIn(events)).toEqual([spending(4)]);
  });

  it("reports the calls of a reply stopped just as a piece arrived, once the dropped request ends", async () => {
    const stop = new AbortController();
    const provider = createScriptedProvider(async function* () {
      stop.abort();
      yield { type: "text", delta: "Bar 1 " } as const;
      yield { type: "text", delta: "and bar 2" } as const;
      throw new ModelError("other", "Request was aborted.", spending(4));
    });
    const { events, onEvent } = collect();

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);
    await new Promise((settled) => setTimeout(settled));

    expect(result.outcome).toEqual({ status: "stopped", text: "Bar 1 " });
    expect(spentIn(events)).toEqual([spending(4)]);
    expect(events.filter((event) => event.type === "text")).toEqual([{ type: "text", delta: "Bar 1 " }]);
  });

  it("reports the calls of a turn that finished after the user stopped it partway", async () => {
    const stop = new AbortController();
    const provider = createScriptedProvider(async function* () {
      yield { type: "text", delta: "Shown" } as const;
      stop.abort();
      yield { type: "text", delta: " hidden" } as const;
      yield* turnSpending("Shown hidden", "end", spending(6));
    });
    const { events, onEvent } = collect();

    await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);
    await new Promise((settled) => setTimeout(settled));

    expect(spentIn(events)).toEqual([spending(6)]);
  });

  it("settles a stopped reply at once, though the dropped request never ends", async () => {
    const stop = new AbortController();
    const provider = createScriptedProvider(async function* () {
      stop.abort();
      yield { type: "text", delta: "Bar 1 " } as const;
      await new Promise<never>(() => {});
    });
    const { onEvent } = collect();

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent, stop.signal);

    expect(result.outcome).toEqual({ status: "stopped", text: "Bar 1 " });
  });

  it("closes the request when showing a piece of the reply fails", async () => {
    let closed = false;
    const provider = createScriptedProvider(async function* () {
      try {
        yield { type: "text", delta: "Bar 1 " } as const;
        yield { type: "text", delta: "and bar 2" } as const;
      } finally {
        closed = true;
      }
    });
    const failing = () => {
      throw new Error("could not show it");
    };

    await expect(ask({ provider, tools: [], system: SYSTEM }, [], "go", failing)).rejects.toThrow("could not show it");

    expect(closed).toBe(true);
  });

  it("reports nothing for a turn that spent nothing", async () => {
    const provider = createScriptedProvider(says("Free."));
    const { events, onEvent } = collect();

    await ask({ provider, tools: [], system: SYSTEM }, [], "go", onEvent);

    expect(spentIn(events)).toEqual([]);
  });
});

describe("a message sent while Claude works", () => {
  it("marks a message as sent mid-task, keeping its pictures", () => {
    const pictures = [{ mediaType: "image/png" as const, data: "iVBORw0KGgo=" }];

    const marked = sentMidTask({ role: "user", text: "and make it minor", pictures });

    expect(marked.text).toMatch(/while you were working/);
    expect(marked.text).toMatch(/and make it minor$/);
    expect(marked.pictures).toBe(pictures);
  });

  it("reaches the model on its next step, after the tool call running when it was sent", async () => {
    const inbox = createInbox();
    const provider = createScriptedProvider(asks(call("c1", {}, "slow")), says("Done both."));

    const result = await ask({ provider, tools: [heldTool(putting(inbox, "and make it minor"))], system: SYSTEM }, [], "make it longer", () => {}, undefined, inbox);

    expect(provider.requests[1].messages.map((m) => m.role)).toEqual(["user", "assistant", "toolResults", "user"]);
    expect(provider.requests[1].messages[3]).toEqual(sentMidTask({ role: "user", text: "and make it minor" }));
    expect(result.outcome).toEqual({ status: "answered", text: "Done both." });
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant", "toolResults", "user", "assistant"]);
    expect(result.unread).toEqual([]);
  });

  it("loses nothing when two are sent, and keeps them in the order sent", async () => {
    const inbox = createInbox();
    const provider = createScriptedProvider(asks(call("c1", {}, "slow")), says("Done all."));

    await ask({ provider, tools: [heldTool(putting(inbox, "first", "second"))], system: SYSTEM }, [], "go", () => {}, undefined, inbox);

    expect(provider.requests[1].messages.slice(3)).toEqual([
      sentMidTask({ role: "user", text: "first" }),
      sentMidTask({ role: "user", text: "second" }),
    ]);
  });

  it("hands back a message sent while Claude had only text left to write, to start a new turn", async () => {
    const inbox = createInbox();
    const provider = createScriptedProvider(async function* () {
      yield { type: "text", delta: "Here it is." };
      inbox.put({ role: "user", text: "and make it minor" });
      yield { type: "turn", turn: turn("Here it is.") };
    });

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "make it longer", () => {}, undefined, inbox);

    expect(result.outcome).toEqual({ status: "answered", text: "Here it is." });
    expect(result.unread).toEqual([{ role: "user", text: "and make it minor" }]);
    expect(result.history.map((m) => m.role)).toEqual(["user", "assistant"]);
    expect(inbox.takeAll()).toEqual([]);
  });

  it("hands back a message that had reached the model in a turn it then refused, since that exchange is forgotten", async () => {
    const inbox = createInbox();
    const provider = createScriptedProvider(asks(call("c1", {}, "slow")), [{ type: "turn", turn: turn("", "refused") }]);

    const result = await ask({ provider, tools: [heldTool(putting(inbox, "and make it minor"))], system: SYSTEM }, [], "go", () => {}, undefined, inbox);

    expect(result.outcome).toEqual({ status: "refused" });
    expect(result.history).toEqual([]);
    expect(result.unread).toEqual([{ role: "user", text: "and make it minor" }]);
  });

  it("still stops when stopped, keeping a message that had not reached the model in the history", async () => {
    const inbox = createInbox();
    const stopper = new AbortController();
    const provider = createScriptedProvider(async function* (signal) {
      inbox.put({ role: "user", text: "and make it minor" });
      stopper.abort();
      yield { type: "text", delta: "Work" };
      await new Promise((_, reject) => signal?.aborted && reject(new Error("the request was aborted")));
    });

    const result = await ask({ provider, tools: [], system: SYSTEM }, [], "make it longer", () => {}, stopper.signal, inbox);

    expect(result.outcome).toEqual({ status: "stopped", text: "Work" });
    expect(provider.requests).toHaveLength(1);
    expect(result.history).toEqual([
      { role: "user", text: "make it longer" },
      { role: "user", text: stoppedNote("Work") },
      sentMidTask({ role: "user", text: "and make it minor" }),
    ]);
    expect(result.unread).toEqual([]);
  });
});

describe("a session's requests, which Claude 5.6 refuses if an earlier turn changed", () => {
  const scriptedTurnOf = (message: ModelMessage) => (message.role === "assistant" ? (message.turn.raw as { scriptedTurn: number }).scriptedTurn : null);

  it("send every model turn back after exactly the messages it was made after, through tools, mail, a refusal, a cut-off reply, a stop and giving up", async () => {
    const stopper = new AbortController();
    const inbox = createInbox();
    const mailing: Tool = {
      spec: { name: "mail", description: "Mail", inputSchema: { type: "object" }, strict: false },
      run: async () => (inbox.put({ role: "user", text: "and make it loud" }), "sent"),
    };
    const stopping: Tool = {
      spec: { name: "stop", description: "Stop", inputSchema: { type: "object" }, strict: false },
      run: async () => (stopper.abort(), "stopped"),
    };
    const scripts: ModelEvent[][] = [
      asks(call("m1", {}, "mail")),
      says("Written, and loud."),
      [{ type: "turn", turn: turn("", "refused") }],
      [{ type: "turn", turn: turn("Half an answ", "truncated") }],
      asks(call("e1", { n: 1 })),
      says("Echoed."),
      asks(call("s1", {}, "stop")),
      asks(...Array.from({ length: MAX_TOOL_CALLS }, (_, i) => call(`g${i}`, { n: i }))),
      says("Here is where it stands."),
    ];
    const madeBy = new Map(scripts.map((script, at) => [scriptedTurnOf({ role: "assistant", turn: (script.at(-1) as { turn: ModelTurn }).turn }), at]));
    const provider = createScriptedProvider(...scripts);
    const setup = { provider, tools: [echoTool(), mailing, stopping], system: SYSTEM };

    let history: ModelMessage[] = [];
    for (const [question, signal, mail] of [
      ["write a verse", undefined, inbox],
      ["and a chorus", undefined, undefined],
      ["and a bridge", undefined, undefined],
      ["echo it", undefined, undefined],
      ["stop when asked", stopper.signal, undefined],
      ["echo forty times", undefined, undefined],
      ["where are we?", undefined, undefined],
    ] as const) {
      history = (await ask(setup, history, question, () => {}, signal, mail)).history;
    }

    expect(provider.requests).toHaveLength(scripts.length);
    for (const sent of provider.requests) {
      sent.messages.forEach((message, at) => {
        const made = madeBy.get(scriptedTurnOf(message));
        if (made === undefined) return;
        expect(sent.messages.slice(0, at)).toEqual(provider.requests[made].messages);
        expect({ system: sent.system, tools: sent.tools }).toEqual({ system: provider.requests[made].system, tools: provider.requests[made].tools });
      });
    }
    expect(provider.requests.at(-1)?.messages.filter((message) => message.role === "assistant")).toHaveLength(6);
  });
});

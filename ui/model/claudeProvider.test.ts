import Anthropic from "@anthropic-ai/sdk";
import { describe, expect, it } from "vitest";

import { createClaudeProvider, toModelError } from "./claudeProvider";
import { CUT_OFF, FALLBACK_REPLY, GARBLED_TOOL_INPUT, REFUSAL, TEXT_REPLY, TOOL_CALL } from "./fixtures/claudeStreams";
import { ModelError, type ModelEvent, type ModelRequest, type ModelTurn, type ToolSpec } from "./provider";

const READ_REGION: ToolSpec = {
  name: "read_region",
  description: "Read notes",
  inputSchema: {
    type: "object",
    properties: { start_bar: { type: "integer" }, end_bar: { type: "integer" } },
    required: ["start_bar", "end_bar"],
    additionalProperties: false,
  },
  strict: true,
};

interface Sent {
  url: string;
  headers: Headers;
  body: Record<string, any>;
}

function replaying(...replies: (string | Response)[]) {
  const sent: Sent[] = [];
  const provider = createClaudeProvider({
    apiKey: "sk-test",
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        headers: new Headers(Object.fromEntries(init?.headers as Iterable<[string, string]>)),
        body: JSON.parse(String(init?.body)),
      });
      const reply = replies.shift();
      if (reply === undefined) throw new Error("no reply left to replay");
      if (reply instanceof Response) return reply;
      return new Response(reply, { status: 200, headers: { "content-type": "text/event-stream" } });
    },
  });
  return { provider, sent };
}

const request = (messages: ModelRequest["messages"]): ModelRequest => ({
  system: "You read music.",
  messages,
  tools: [READ_REGION],
});

async function run(events: AsyncIterable<ModelEvent>) {
  const seen: ModelEvent[] = [];
  for await (const event of events) seen.push(event);
  const last = seen.at(-1);
  if (last?.type !== "turn") throw new Error("the stream did not end with a turn");
  return { events: seen, turn: last.turn, streamed: seen.slice(0, -1) };
}

const QUESTION = [{ role: "user" as const, text: "what is in bar 1?" }];

const ONE_HOUR_CACHE = { type: "ephemeral", ttl: "1h" };

const overloadedResponse = () =>
  new Response(JSON.stringify({ type: "error", error: { type: "overloaded_error", message: "Overloaded" } }), {
    status: 529,
    headers: { "content-type": "application/json", "retry-after-ms": "1" },
  });

describe("what the Claude adapter sends", () => {
  it("sends a message's pictures as base64 images before its words", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    const pictures = [
      { mediaType: "image/png" as const, data: "iVBORw0KGgo=" },
      { mediaType: "image/jpeg" as const, data: "/9j/4AAQ" },
    ];
    await run(provider.streamTurn(request([{ role: "user", text: "what plugin is this?", pictures }])));

    expect(sent[0].body.messages).toEqual([
      {
        role: "user",
        content: [
          { type: "image", source: { type: "base64", media_type: "image/png", data: "iVBORw0KGgo=" } },
          { type: "image", source: { type: "base64", media_type: "image/jpeg", data: "/9j/4AAQ" } },
          { type: "text", text: "what plugin is this?" },
        ],
      },
    ]);
  });

  it("sends a tool result's pictures as base64 images before its words", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    const pictures = [{ mediaType: "image/jpeg" as const, data: "/9j/4AAQ" }];
    await run(provider.streamTurn(request([{ role: "toolResults", results: [{ callId: "t1", content: "SAW's window.", isError: false, pictures }] }])));

    expect(sent[0].body.messages).toEqual([
      {
        role: "user",
        content: [
          {
            type: "tool_result",
            tool_use_id: "t1",
            is_error: false,
            content: [
              { type: "image", source: { type: "base64", media_type: "image/jpeg", data: "/9j/4AAQ" } },
              { type: "text", text: "SAW's window." },
            ],
          },
        ],
      },
    ]);
  });

  it("asks the current model with adaptive thinking, streaming, strict tools and refusal fallbacks", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    await run(provider.streamTurn(request(QUESTION)));

    const { url, headers, body } = sent[0];
    expect(url).toContain("/v1/messages");
    expect([headers.get("x-api-key"), headers.get("authorization")], "the SDK chooses the header the key travels in").toContainEqual(
      expect.stringContaining("sk-test"),
    );
    expect(headers.get("anthropic-beta")).toContain("server-side-fallback-2026-07-01");
    expect(body).toMatchObject({
      model: "claude-opus-5-5",
      stream: true,
      thinking: { type: "adaptive" },
      output_config: { effort: "medium" },
      fallbacks: "default",
      cache_control: ONE_HOUR_CACHE,
      system: "You read music.",
      messages: [{ role: "user", content: "what is in bar 1?" }],
    });
    expect(body.max_tokens).toBeGreaterThan(0);
    expect(body.tools).toEqual([
      {
        name: "read_region",
        description: "Read notes",
        input_schema: READ_REGION.inputSchema,
        strict: true,
        eager_input_streaming: true,
      },
    ]);
  });

  it.each([
    ["a reply the fallback model finished", [FALLBACK_REPLY]],
    ["asking again after broken tool input", [GARBLED_TOOL_INPUT, TEXT_REPLY]],
    ["the SDK retrying an overloaded API", [overloadedResponse(), TEXT_REPLY]],
  ])("asks for the 1-hour prompt cache on every request, including %s", async (_case, replies) => {
    const { provider, sent } = replaying(...replies);
    await run(provider.streamTurn(request(QUESTION)));

    expect(sent).toHaveLength(replies.length);
    for (const { body } of sent) expect(body.cache_control).toEqual(ONE_HOUR_CACHE);
  });

  it("holds a tool to its schema only when the tool says so", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    const looser: ToolSpec = { ...READ_REGION, name: "set_view", strict: false };
    await run(provider.streamTurn({ ...request(QUESTION), tools: [READ_REGION, looser] }));

    expect(sent[0].body.tools.map((tool: { name: string; strict: boolean }) => [tool.name, tool.strict])).toEqual([
      ["read_region", true],
      ["set_view", false],
    ]);
  });

  it("leaves the tool choice at auto, since this model rejects a forced tool", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    await run(provider.streamTurn(request(QUESTION)));

    expect(sent[0].body).not.toHaveProperty("tool_choice");
  });

  it("replays a model turn exactly as it arrived, then the tool results", async () => {
    const first = replaying(TOOL_CALL);
    const { turn } = await run(first.provider.streamTurn(request(QUESTION)));

    const { provider, sent } = replaying(TEXT_REPLY);
    await run(
      provider.streamTurn(
        request([
          ...QUESTION,
          { role: "assistant", turn },
          { role: "toolResults", results: [{ callId: "toolu_fixture", content: "1.1.000 C4 1/4 v100", isError: false }] },
        ]),
      ),
    );

    const [, replayed, results] = sent[0].body.messages;
    expect(replayed).toEqual({
      role: "assistant",
      content: [
        { type: "thinking", thinking: "", signature: "sig-fixture" },
        { type: "text", text: "Let me look." },
        { type: "tool_use", id: "toolu_fixture", name: "read_region", input: { start_bar: 1, end_bar: 2 } },
      ],
    });
    expect(results).toEqual({
      role: "user",
      content: [{ type: "tool_result", tool_use_id: "toolu_fixture", content: "1.1.000 C4 1/4 v100", is_error: false }],
    });
  });
});

describe("what the Claude adapter reports", () => {
  it("streams the text, then the finished turn", async () => {
    const { provider } = replaying(TEXT_REPLY);
    const { streamed, turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(streamed).toEqual([
      { type: "text", delta: "Bar 1 holds " },
      { type: "text", delta: "a C major " },
      { type: "text", delta: "arpeggio." },
    ]);
    expect(turn).toMatchObject({ text: "Bar 1 holds a C major arpeggio.", toolCalls: [], stop: "end" });
  });

  it("reports a tool call with its input put back together", async () => {
    const { provider } = replaying(TOOL_CALL);
    const { turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(turn).toMatchObject<Partial<ModelTurn>>({
      text: "Let me look.",
      stop: "tools",
      toolCalls: [{ id: "toolu_fixture", name: "read_region", input: { start_bar: 1, end_bar: 2 } }],
    });
  });

  it("reports a refusal and a cut-off reply as such", async () => {
    const refused = await run(replaying(REFUSAL).provider.streamTurn(request(QUESTION)));
    expect(refused.turn).toMatchObject({ stop: "refused", text: "" });

    const cutOff = await run(replaying(CUT_OFF).provider.streamTurn(request(QUESTION)));
    expect(cutOff.turn).toMatchObject({ stop: "truncated", text: "This goes on" });
  });

  it("keeps only the fallback model's text when the first model declined partway", async () => {
    const { provider } = replaying(FALLBACK_REPLY);
    const { streamed, turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(streamed).toEqual([
      { type: "text", delta: "Abandoned start" },
      { type: "restart" },
      { type: "text", delta: "The fallback's " },
      { type: "text", delta: "answer." },
    ]);
    expect(turn).toMatchObject({ text: "The fallback's answer.", stop: "end" });
  });

  it("asks again when a tool call's input arrives as broken JSON", async () => {
    const { provider, sent } = replaying(GARBLED_TOOL_INPUT, TEXT_REPLY);
    const { streamed, turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(sent).toHaveLength(2);
    expect(streamed).toContainEqual({ type: "restart" });
    expect(turn).toMatchObject({ text: "Bar 1 holds a C major arpeggio.", stop: "end" });
  });

  it("gives up after broken tool input three times running", async () => {
    const { provider, sent } = replaying(GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT, TEXT_REPLY);
    await expect(run(provider.streamTurn(request(QUESTION)))).rejects.toBeInstanceOf(ModelError);
    expect(sent).toHaveLength(3);
  });

  it("starts over once for each time it asks again, and not for the broken input it gives up on", async () => {
    const { provider } = replaying(GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT);
    const seen: ModelEvent[] = [];
    const giving = (async () => {
      for await (const event of provider.streamTurn(request(QUESTION))) seen.push(event);
    })();

    await expect(giving).rejects.toBeInstanceOf(ModelError);
    expect(seen.filter((event) => event.type === "restart")).toHaveLength(2);
  });

  it("turns a rejected API key into an error the UI can explain", async () => {
    const unauthorised = new Response(
      JSON.stringify({ type: "error", error: { type: "authentication_error", message: "invalid x-api-key" } }),
      { status: 401, headers: { "content-type": "application/json" } },
    );
    const { provider } = replaying(unauthorised);

    const failure = await run(provider.streamTurn(request(QUESTION))).catch((e) => e);
    expect(failure).toBeInstanceOf(ModelError);
    expect(failure.kind).toBe("auth");
  });

  it("drops the request when the reply is stopped, and does not ask again", async () => {
    let requests = 0;
    const replyEndingOnlyWhenDropped = (_url: RequestInfo | URL, init?: RequestInit) => {
      requests += 1;
      return new Promise<Response>((_, reject) => {
        init?.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
      });
    };
    const provider = createClaudeProvider({ apiKey: "sk-test", fetch: replyEndingOnlyWhenDropped });
    const stop = new AbortController();

    const outcome = run(provider.streamTurn(request(QUESTION), stop.signal)).catch((e) => e);
    await new Promise((resolve) => setTimeout(resolve, 0));
    stop.abort();

    expect(await outcome).toBeInstanceOf(ModelError);
    expect(requests).toBe(1);
  });
});

describe("how a stop reason is reported", () => {
  const endingWith = (stopReason: string) => TEXT_REPLY.replace('"stop_reason":"end_turn"', `"stop_reason":"${stopReason}"`);

  it.each([
    ["end_turn", "end"],
    ["stop_sequence", "end"],
    ["tool_use", "tools"],
    ["max_tokens", "truncated"],
    ["model_context_window_exceeded", "truncated"],
    ["refusal", "refused"],
    ["pause_turn", "other"],
  ])("reports %s as %s", async (stopReason, stop) => {
    expect(endingWith(stopReason)).toContain(stopReason);
    const { turn } = await run(replaying(endingWith(stopReason)).provider.streamTurn(request(QUESTION)));
    expect(turn.stop).toBe(stop);
  });
});

describe("the errors the Claude adapter reports", () => {
  const headers = new Headers();

  it("passes a ModelError through as it is", () => {
    const error = new ModelError("network", "already said");
    expect(toModelError(error)).toBe(error);
  });

  it.each([
    [new Anthropic.AuthenticationError(401, undefined, "bad key", headers), "auth", "Anthropic rejected the API key."],
    [new Anthropic.PermissionDeniedError(403, undefined, "no", headers), "auth", "Anthropic rejected the API key."],
    [
      new Anthropic.RateLimitError(429, undefined, "slow down", headers),
      "rateLimit",
      "Anthropic's rate limit was reached. Try again in a moment.",
    ],
    [
      new Anthropic.APIConnectionError({ message: "offline" }),
      "network",
      "Could not reach Anthropic. Check the network connection.",
    ],
    [
      new Anthropic.InternalServerError(500, undefined, "boom", headers),
      "other",
      "Anthropic returned an error (500): 500 boom",
    ],
    [new Anthropic.APIUserAbortError(), "other", "Anthropic returned an error (no status): Request was aborted."],
    [new Error("odd"), "other", "odd"],
    ["a string", "other", "a string"],
  ])("turns %s into a ModelError the UI can explain", (error, kind, message) => {
    const reported = toModelError(error);
    expect(reported).toBeInstanceOf(ModelError);
    expect({ kind: reported.kind, message: reported.message }).toEqual({ kind, message });
  });

  it("reports a stopped reply as the request it dropped", async () => {
    const provider = createClaudeProvider({
      apiKey: "sk-test",
      fetch: (_url, init) =>
        new Promise<Response>((_, reject) => {
          init?.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
        }),
    });
    const stop = new AbortController();

    const outcome = run(provider.streamTurn(request(QUESTION), stop.signal)).catch((e) => e);
    await new Promise((resolve) => setTimeout(resolve, 0));
    stop.abort();

    expect(await outcome).toMatchObject({ kind: "other", message: "Anthropic returned an error (no status): Request was aborted." });
  });
});

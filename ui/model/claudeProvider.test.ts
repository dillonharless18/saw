import Anthropic from "@anthropic-ai/sdk";
import { describe, expect, it } from "vitest";

import { createClaudeProvider, NO_TOOL_CALL_FITTED, paramsOf, toModelError } from "./claudeProvider";
import { BRAIN_AS_BUILT, CLAUDE_MODELS, profileOf } from "./brain";
import {
  BOTH_CACHE_WRITES,
  boundToADifferentConversation,
  CREDITED_FALLBACK,
  CUT_OFF,
  fallingBack,
  fallingBackAfterAServerTool,
  fallingBackBeforeAnyOutput,
  fallingBackTwice,
  FALLBACK_REPLY,
  GARBLED_TOOL_INPUT,
  handedOverWithoutIterations,
  REFUSAL,
  REFUSED_BEFORE_ANY_OUTPUT_WITHOUT_DETAILS,
  refusedBeforeAnyOutput,
  refusedOnTheStickyFallback,
  TOOL_CALL_THAT_FAILED_ITS_SCHEMA,
  STARTED_ANSWERING,
  TEXT_REPLY,
  TOOL_CALL,
  UNSPLIT_CACHE_WRITE,
} from "./fixtures/handWrittenClaudeStreams";
import { ModelError, type ModelEvent, type ModelMessage, type ModelRequest, type ModelTurn, type ToolSpec } from "./provider";
import { costOf } from "./usage";
import { CLAUDE_PROFILE, type ProviderProfile } from "./providerProfile";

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

interface SentBody {
  readonly messages: readonly unknown[];
  readonly tools: readonly { name: string; strict: boolean }[];
  readonly [field: string]: unknown;
}

interface Sent {
  url: string;
  headers: Headers;
  rawBody: string;
  body: SentBody;
}

function replayingAs(profile: ProviderProfile, ...replies: (string | Response)[]) {
  const sent: Sent[] = [];
  const provider = createClaudeProvider({
    apiKey: "sk-test",
    profile,
    fetch: async (url, init) => {
      sent.push({
        url: String(url),
        headers: new Headers(Object.fromEntries(init?.headers as Iterable<[string, string]>)),
        rawBody: String(init?.body),
        body: JSON.parse(String(init?.body)) as SentBody,
      });
      const reply = replies.shift();
      if (reply === undefined) throw new Error("no reply left to replay");
      if (reply instanceof Response) return reply;
      return new Response(reply, { status: 200, headers: { "content-type": "text/event-stream" } });
    },
  });
  return { provider, sent };
}

const replaying = (...replies: (string | Response)[]) => replayingAs(CLAUDE_PROFILE, ...replies);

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

const OPUS_5_5 = "claude-opus-5-5";

const OPUS_5_6 = "claude-opus-5-6";

const QUESTION = [{ role: "user" as const, text: "what is in bar 1?" }];

const ONE_HOUR_CACHE = { type: "ephemeral", ttl: "1h" };

const overloadedResponse = () =>
  new Response(JSON.stringify({ type: "error", error: { type: "overloaded_error", message: "Overloaded" } }), {
    status: 529,
    headers: { "content-type": "application/json", "retry-after-ms": "1" },
  });

const CLAUDES_REQUEST =
  '{"model":"claude-opus-5-6","max_tokens":64000,"fallbacks":"default","thinking":{"type":"adaptive"},"output_config":{"effort":"medium"},' +
  '"cache_control":{"type":"ephemeral","ttl":"1h"},"system":[{"type":"text","text":"You read music.","cache_control":{"type":"ephemeral","ttl":"1h"}}],"tools":[{"name":"read_region","description":"Read notes",' +
  '"input_schema":{"type":"object","properties":{"start_bar":{"type":"integer"},"end_bar":{"type":"integer"}},"required":["start_bar","end_bar"],"additionalProperties":false},' +
  '"strict":true,"eager_input_streaming":true}],"messages":[{"role":"user","content":"what is in bar 1?"}],"stream":true}';

const LOCAL_PROFILE: ProviderProfile = {
  model: "gpt-oss:20b",
  maxTokens: 8_000,
  betas: [],
  fallbacks: false,
  promptCache: false,
  effort: null,
  thinking: false,
  strictTools: false,
  eagerToolInput: false,
};

describe("the request each provider profile sends", () => {
  it("sends Claude's request byte for byte, both 1-hour cache breakpoints and the fallback beta included", async () => {
    const { provider, sent } = replaying(TEXT_REPLY);
    await run(provider.streamTurn(request(QUESTION)));

    expect(sent[0].rawBody).toBe(CLAUDES_REQUEST);
    expect(sent[0].headers.get("anthropic-beta")).toBe("server-side-fallback-2026-07-01");
  });

  it("leaves out betas, fallbacks, the cache, effort, thinking and strict tools for a local model, and asks for fewer tokens", async () => {
    const { provider, sent } = replayingAs(LOCAL_PROFILE, TEXT_REPLY);
    await run(provider.streamTurn(request(QUESTION)));

    expect(sent[0].headers.get("anthropic-beta")).toBeNull();
    expect(sent[0].body).toEqual({
      model: "gpt-oss:20b",
      max_tokens: 8_000,
      system: "You read music.",
      tools: [{ name: "read_region", description: "Read notes", input_schema: READ_REGION.inputSchema }],
      messages: [{ role: "user", content: "what is in bar 1?" }],
      stream: true,
    });
  });

  it("changes only the model and effort a profile changes", () => {
    const claudes = paramsOf(request(QUESTION), CLAUDE_PROFILE);
    const sonnetAtLow = paramsOf(request(QUESTION), { ...CLAUDE_PROFILE, model: "claude-sonnet-5-5", effort: "low" });

    expect(sonnetAtLow).toEqual({ ...claudes, model: "claude-sonnet-5-5", output_config: { effort: "low" } });
  });
});

describe("where the Claude adapter puts the 1-hour cache breakpoints", () => {
  const FIXED = "You read music.";
  const PREFERENCES = "\n\n<preferences>\n- likes swing\n</preferences>";
  const withPreferences: ModelRequest = { ...request(QUESTION), system: FIXED + PREFERENCES, fixedSystemLength: FIXED.length };

  it("ends the fixed text with a breakpoint of its own, before the part of the system prompt that varies", () => {
    expect(paramsOf(withPreferences, CLAUDE_PROFILE).system).toEqual([
      { type: "text", text: FIXED, cache_control: ONE_HOUR_CACHE },
      { type: "text", text: PREFERENCES },
    ]);
  });

  it("sends the system prompt's words joined exactly as they were one string", () => {
    const blocks = paramsOf(withPreferences, CLAUDE_PROFILE).system as { text: string }[];

    expect(blocks.map((block) => block.text).join("")).toBe(withPreferences.system);
  });

  it("treats the whole system prompt as fixed when the request does not say where the fixed text ends", () => {
    expect(paramsOf(request(QUESTION), CLAUDE_PROFILE).system).toEqual([{ type: "text", text: FIXED, cache_control: ONE_HOUR_CACHE }]);
  });

  it("keeps the conversation's own breakpoint at the top level, for two breakpoints in all", () => {
    const params = paramsOf(withPreferences, CLAUDE_PROFILE);

    const systemBreakpoints = (params.system as { cache_control?: unknown }[]).filter((block) => block.cache_control !== undefined);

    expect(params.cache_control).toEqual(ONE_HOUR_CACHE);
    expect(systemBreakpoints).toHaveLength(1);
    expect(JSON.stringify(params.tools)).not.toContain("cache_control");
  });

  it.each([0, -3])("leaves the system prompt one string with no breakpoint when the fixed text's length is %i", (fixedSystemLength) => {
    expect(paramsOf({ ...withPreferences, fixedSystemLength }, CLAUDE_PROFILE).system).toBe(withPreferences.system);
  });

  it("sends no cache_control anywhere, and the system prompt as one string, with the cache off", async () => {
    const { provider, sent } = replayingAs({ ...CLAUDE_PROFILE, promptCache: false }, TEXT_REPLY);
    await run(provider.streamTurn(withPreferences));

    expect(sent[0].rawBody).not.toContain("cache_control");
    expect(sent[0].body.system).toBe(withPreferences.system);
  });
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
      model: OPUS_5_6,
      stream: true,
      thinking: { type: "adaptive" },
      output_config: { effort: "medium" },
      fallbacks: "default",
      cache_control: ONE_HOUR_CACHE,
      system: [{ type: "text", text: "You read music.", cache_control: ONE_HOUR_CACHE }],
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

    const failure = await run(provider.streamTurn(request(QUESTION))).catch((e: unknown) => e);
    expect(failure).toBeInstanceOf(ModelError);
    expect((failure as ModelError).kind).toBe("auth");
  });

  it("drops the request when the reply is stopped, and does not ask again", async () => {
    let requests = 0;
    const replyEndingOnlyWhenDropped = (_url: RequestInfo | URL, init?: RequestInit) => {
      requests += 1;
      return new Promise<Response>((_, reject) => {
        init?.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
      });
    };
    const provider = createClaudeProvider({ apiKey: "sk-test", profile: CLAUDE_PROFILE, fetch: replyEndingOnlyWhenDropped });
    const stop = new AbortController();

    const outcome = run(provider.streamTurn(request(QUESTION), stop.signal)).catch((e: unknown) => e);
    await new Promise((resolve) => setTimeout(resolve, 0));
    stop.abort();

    expect(await outcome).toBeInstanceOf(ModelError);
    expect(requests).toBe(1);
  });
});

describe("what each call cost, as the Claude adapter reports it", () => {
  it("reads the call's input, cache writes, cache reads and final output count", async () => {
    const { turn } = await run(replaying(TEXT_REPLY).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([
      { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 250 } },
    ]);
  });

  it("reads a tool-calling turn's usage too", async () => {
    const { turn } = await run(replaying(TOOL_CALL).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([
      { model: OPUS_5_5, tokens: { input: 30, cacheWritten5m: 0, cacheWritten1h: 600, cacheRead: 45_000, output: 120 } },
    ]);
  });

  it("splits a cache write between the 5-minute and 1-hour caches as the API reports it", async () => {
    const { turn } = await run(replaying(BOTH_CACHE_WRITES).provider.streamTurn(request(QUESTION)));

    expect(turn.usage[0].tokens).toMatchObject({ cacheWritten5m: 300, cacheWritten1h: 600 });
  });

  it("counts a cache write with no breakdown as the 1-hour cache every request asks for", async () => {
    const { turn } = await run(replaying(UNSPLIT_CACHE_WRITE).provider.streamTurn(request(QUESTION)));

    expect(turn.usage[0].tokens).toMatchObject({ cacheWritten5m: 0, cacheWritten1h: 900 });
  });

  it("counts the declined attempt and the fallback that answered, each under the model that ran it", async () => {
    const { turn } = await run(replaying(FALLBACK_REPLY).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([
      { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 40 } },
      { model: "claude-opus-5", tokens: { input: 15, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 60 } },
    ]);
  });

  it("counts a refused call", async () => {
    const { turn } = await run(replaying(REFUSAL).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([
      { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 250 } },
    ]);
  });

  it("counts the call it asked again after, as far as that call got, on the turn that follows", async () => {
    const { turn } = await run(replaying(GARBLED_TOOL_INPUT, TEXT_REPLY).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([
      { model: OPUS_5_5, tokens: { input: 30, cacheWritten5m: 0, cacheWritten1h: 600, cacheRead: 45_000, output: 1 } },
      { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 250 } },
    ]);
  });

  const COLD_CALL = { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 1 } };

  function replyBreakingOffAfterItStarted(endsWith: (stream: ReadableStreamDefaultController<Uint8Array>, signal?: AbortSignal | null) => void) {
    return createClaudeProvider({
      apiKey: "sk-test",
      profile: CLAUDE_PROFILE,
      fetch: async (_url, init) =>
        new Response(
          new ReadableStream<Uint8Array>({
            start(stream) {
              stream.enqueue(new TextEncoder().encode(STARTED_ANSWERING));
              endsWith(stream, init?.signal);
            },
          }),
          { status: 200, headers: { "content-type": "text/event-stream" } },
        ),
    });
  }

  async function failureOf(events: AsyncIterable<ModelEvent>, whenStarted: () => void = () => {}): Promise<ModelError> {
    try {
      for await (const event of events) if (event.type === "text") whenStarted();
    } catch (error) {
      return error as ModelError;
    }
    throw new Error("the stream did not fail");
  }

  it("carries every call it made on the error when it gives up after broken tool input", async () => {
    const { provider } = replaying(GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT);

    const failure = await failureOf(provider.streamTurn(request(QUESTION)));

    expect(failure).toBeInstanceOf(ModelError);
    expect(failure.spent.map((call) => call.tokens.cacheRead)).toEqual([45_000, 45_000, 45_000]);
  });

  it("carries the call it had started on the error when the reply is stopped partway", async () => {
    const provider = replyBreakingOffAfterItStarted((stream, signal) =>
      signal?.addEventListener("abort", () => stream.error(new DOMException("aborted", "AbortError"))),
    );
    const stop = new AbortController();

    const failure = await failureOf(provider.streamTurn(request(QUESTION), stop.signal), () => stop.abort());

    expect(failure.spent).toEqual([COLD_CALL]);
  });

  it("carries every call it had started on the error when the stream keeps breaking off, since it asks again as for broken input", async () => {
    const provider = replyBreakingOffAfterItStarted((stream) => setTimeout(() => stream.error(new TypeError("network connection lost")), 0));

    const failure = await failureOf(provider.streamTurn(request(QUESTION)));

    expect(failure.spent).toEqual([COLD_CALL, COLD_CALL, COLD_CALL]);
  });

  it("carries no calls on an error the API sent before any reply began", async () => {
    const unauthorised = new Response(JSON.stringify({ type: "error", error: { type: "authentication_error", message: "invalid x-api-key" } }), {
      status: 401,
      headers: { "content-type": "application/json" },
    });

    const failure = await failureOf(replaying(unauthorised).provider.streamTurn(request(QUESTION)));

    expect(failure.spent).toEqual([]);
  });

  it("counts every call it asked again after", async () => {
    const { turn } = await run(replaying(GARBLED_TOOL_INPUT, GARBLED_TOOL_INPUT, TEXT_REPLY).provider.streamTurn(request(QUESTION)));

    expect(turn.usage.map((call) => call.tokens.cacheRead)).toEqual([45_000, 45_000, 0]);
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
    [
      new Anthropic.BadRequestError(400, undefined, "this model needs 30-day data retention for your organization", headers),
      "other",
      "Anthropic returned an error (400): 400 this model needs 30-day data retention for your organization",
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
      profile: CLAUDE_PROFILE,
      fetch: (_url, init) =>
        new Promise<Response>((_, reject) => {
          init?.signal?.addEventListener("abort", () => reject(new DOMException("aborted", "AbortError")));
        }),
    });
    const stop = new AbortController();

    const outcome = run(provider.streamTurn(request(QUESTION), stop.signal)).catch((e: unknown) => e);
    await new Promise((resolve) => setTimeout(resolve, 0));
    stop.abort();

    expect(await outcome).toMatchObject({ kind: "other", message: "Anthropic returned an error (no status): Request was aborted." });
  });
});

const THINKING = { type: "thinking", thinking: "", signature: "sig-fixture" };

const REPLY_WORDS = { type: "text", text: "Bar 1 holds a C major arpeggio." };

const assistantContents = (body: Record<string, any>) =>
  (body.messages as { role: string; content: unknown }[]).filter(({ role }) => role === "assistant").map(({ content }) => content);

async function turnTo(asked: ModelRequest, reply = TEXT_REPLY): Promise<ModelTurn> {
  return (await run(replaying(reply).provider.streamTurn(asked))).turn;
}

const following = (before: ModelRequest["messages"], turn: ModelTurn, words: string): ModelRequest["messages"] => [
  ...before,
  { role: "assistant", turn },
  { role: "user", text: words },
];

describe("the thinking Claude's turns carry back, which Claude 5.6 refuses if anything before it changed", () => {
  const OTHER_SYSTEM = "You read music. The user lets you remember their preferences.";
  const RENAMED_TOOL: ToolSpec = { ...READ_REGION, description: "Read the notes in some bars" };

  it("sends a turn's thinking back while the system prompt and tools are the ones it was made under", async () => {
    const earlier = await turnTo(request(QUESTION));

    const body = paramsOf(request(following(QUESTION, earlier, "and bar 2?")), CLAUDE_PROFILE) as Record<string, any>;

    expect(assistantContents(body)).toEqual([[THINKING, REPLY_WORDS]]);
  });

  it.each([
    ["the system prompt changed, as when the user accepts a preference", { system: OTHER_SYSTEM }],
    ["where the fixed system prompt ends moved", { fixedSystemLength: 3 }],
    ["a tool changed, as when SAW's list of sounds grows", { tools: [RENAMED_TOOL] }],
    ["a tool was added, as when the user lets Claude remember", { tools: [READ_REGION, RENAMED_TOOL] }],
  ])("leaves out the thinking of a turn made before %s, and keeps the rest of the turn as it arrived", async (_change, changed) => {
    const earlier = await turnTo(request(QUESTION));

    const body = paramsOf({ ...request(following(QUESTION, earlier, "and bar 2?")), ...changed }, CLAUDE_PROFILE) as Record<string, any>;

    expect(assistantContents(body)).toEqual([[REPLY_WORDS]]);
  });

  it("sends the same earlier messages to each later request, so a turn made after the change keeps its thinking and its place", async () => {
    const before = await turnTo(request(QUESTION));
    const changed = (messages: ModelRequest["messages"]): ModelRequest => ({ ...request(messages), system: OTHER_SYSTEM });
    const asked = changed(following(QUESTION, before, "and bar 2?"));
    const { provider, sent } = replaying(TEXT_REPLY, TEXT_REPLY);
    const after = (await run(provider.streamTurn(asked))).turn;

    await run(provider.streamTurn(changed(following(asked.messages, after, "and bar 3?"))));

    expect(sent[1].body.messages.slice(0, sent[0].body.messages.length)).toEqual(sent[0].body.messages);
    expect(assistantContents(sent[1].body)).toEqual([[REPLY_WORDS], [THINKING, REPLY_WORDS]]);
  });

  it("keeps each turn's thinking after the very messages it followed when the system prompt changes and changes back, as when Remember is switched off and on", async () => {
    const under = (system: string, messages: ModelRequest["messages"]): ModelRequest => ({ ...request(messages), system });
    const { provider, sent } = replaying(TEXT_REPLY, TEXT_REPLY, TEXT_REPLY, TEXT_REPLY);
    const first = under("You read music.", QUESTION);
    const a = (await run(provider.streamTurn(first))).turn;
    const second = under(OTHER_SYSTEM, following(first.messages, a, "and bar 2?"));
    const b = (await run(provider.streamTurn(second))).turn;
    const third = under("You read music.", following(second.messages, b, "and bar 3?"));
    const c = (await run(provider.streamTurn(third))).turn;

    await run(provider.streamTurn(under("You read music.", following(third.messages, c, "and bar 4?"))));

    expect(assistantContents(sent[2].body)).toEqual([[THINKING, REPLY_WORDS], [REPLY_WORDS]]);
    expect(assistantContents(sent[3].body)).toEqual([[THINKING, REPLY_WORDS], [REPLY_WORDS], [THINKING, REPLY_WORDS]]);
    expect(sent[3].body.messages.slice(0, sent[2].body.messages.length)).toEqual(sent[2].body.messages);
    expect(sent[2].body.messages.slice(0, sent[0].body.messages.length)).toEqual(sent[0].body.messages);
  });

  it("sends the whole history, thinking and all, whichever model and effort the user switches to mid-chat", async () => {
    const earlier = await turnTo(request(QUESTION));
    const asked = request(following(QUESTION, earlier, "and bar 2?"));

    const sentTo = CLAUDE_MODELS.flatMap((model) =>
      (["low", "medium", "high"] as const).map((effort) => paramsOf(asked, profileOf({ ...BRAIN_AS_BUILT, model, effort })) as Record<string, any>),
    );

    for (const body of sentTo) {
      expect({ system: body.system, tools: body.tools, messages: body.messages }).toEqual({ system: sentTo[0].system, tools: sentTo[0].tools, messages: sentTo[0].messages });
    }
    expect(assistantContents(sentTo[0])).toEqual([[THINKING, REPLY_WORDS]]);
  });

  it("asks once more, with every earlier thinking block left out, when Anthropic says one is bound to a different conversation", async () => {
    const earlier = await turnTo(request(QUESTION));
    const { provider, sent } = replaying(boundToADifferentConversation(), TEXT_REPLY);

    const { turn } = await run(provider.streamTurn(request(following(QUESTION, earlier, "and bar 2?"))));

    expect(sent).toHaveLength(2);
    expect(assistantContents(sent[0].body)).toEqual([[THINKING, REPLY_WORDS]]);
    expect(assistantContents(sent[1].body)).toEqual([[REPLY_WORDS]]);
    expect(turn.text).toBe("Bar 1 holds a C major arpeggio.");
  });

  it("keeps leaving out the thinking from before that refusal, and sends back the thinking since", async () => {
    const earlier = await turnTo(request(QUESTION));
    const asked = request(following(QUESTION, earlier, "and bar 2?"));
    const { provider, sent } = replaying(boundToADifferentConversation(), TEXT_REPLY, TEXT_REPLY);
    const recovered = (await run(provider.streamTurn(asked))).turn;

    await run(provider.streamTurn(request(following(asked.messages, recovered, "and bar 3?"))));

    expect(sent).toHaveLength(3);
    expect(sent[2].body.messages.slice(0, sent[1].body.messages.length)).toEqual(sent[1].body.messages);
    expect(assistantContents(sent[2].body)).toEqual([[REPLY_WORDS], [THINKING, REPLY_WORDS]]);
  });

  it("shows Anthropic's words, and asks no third time, when the refusal comes again", async () => {
    const earlier = await turnTo(request(QUESTION));
    const { provider, sent } = replaying(boundToADifferentConversation(), boundToADifferentConversation());

    const failed = await run(provider.streamTurn(request(following(QUESTION, earlier, "and bar 2?")))).catch((error: unknown) => error);

    expect(sent).toHaveLength(2);
    expect(failed).toBeInstanceOf(ModelError);
    expect((failed as ModelError).message).toContain("The block is bound to a different conversation.");
  });

  it("leaves out the thinking of a turn made before SAW recorded what turns were made under, as one kept through a reload", async () => {
    const earlier = await turnTo(request(QUESTION));
    const fromBefore: ModelTurn = { ...earlier, raw: (earlier.raw as { message: unknown }).message };

    const body = paramsOf(request(following(QUESTION, fromBefore, "and bar 2?")), CLAUDE_PROFILE) as Record<string, any>;

    expect(assistantContents(body)).toEqual([[REPLY_WORDS]]);
  });

  it("sends no thinking back to a request whose history holds none, as for a reopened chat sent in words", () => {
    const history: ModelMessage[] = [{ role: "user", text: "<earlier_conversation>User: hello</earlier_conversation>\n\nwhat is in bar 1?" }];

    const body = paramsOf(request(history), CLAUDE_PROFILE) as Record<string, any>;

    expect(JSON.stringify(body.messages)).not.toContain("thinking");
  });
});

describe("a strict tool call Claude 5.6 could not fit to its schema", () => {
  it("is not run: SAW asks again, starts the reply over, and counts the call it threw away", async () => {
    const { provider, sent } = replaying(TOOL_CALL_THAT_FAILED_ITS_SCHEMA, TEXT_REPLY);

    const { streamed, turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(sent).toHaveLength(2);
    expect(streamed).toContainEqual({ type: "restart" });
    expect(turn).toMatchObject({ text: "Bar 1 holds a C major arpeggio.", toolCalls: [], stop: "end" });
    expect(turn.usage.map(({ model }) => model)).toEqual(["claude-opus-5-6", OPUS_5_5]);
  });

  it("is given up after three running, with words saying no tool was run, and every call counted", async () => {
    const { provider, sent } = replaying(TOOL_CALL_THAT_FAILED_ITS_SCHEMA, TOOL_CALL_THAT_FAILED_ITS_SCHEMA, TOOL_CALL_THAT_FAILED_ITS_SCHEMA, TEXT_REPLY);

    const failed = await run(provider.streamTurn(request(QUESTION))).catch((error: unknown) => error);

    expect(sent).toHaveLength(3);
    expect(failed).toBeInstanceOf(ModelError);
    expect((failed as ModelError).message).toBe(NO_TOOL_CALL_FITTED);
    expect(NO_TOOL_CALL_FITTED).toContain("after 3 tries running, so SAW ran none of them");
    expect((failed as ModelError).spent).toHaveLength(3);
  });
});

describe("a 5.6 model's refusal that a 5.5 model answered", () => {
  it.each([
    ["claude-opus-5-6", "claude-opus-5-5"],
    ["claude-sonnet-5-6", "claude-sonnet-5-5"],
  ])("is counted and priced at each model that ran it: %s, then %s", async (asked, answered) => {
    const { provider } = replayingAs({ ...CLAUDE_PROFILE, model: asked }, fallingBack(asked, answered));

    const { turn } = await run(provider.streamTurn(request(QUESTION)));

    expect(turn.text).toBe("The fallback's answer.");
    expect(turn.usage.map(({ model }) => model)).toEqual([asked, answered]);
    for (const call of turn.usage) expect(costOf(call)).not.toBeNull();
  });
});

describe("a refused call, priced as Anthropic bills it", () => {
  const DECLINED = { model: OPUS_5_5, tokens: { input: 12, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 0 } };
  const ANSWERED = { model: "claude-opus-5", tokens: { input: 15, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 0, output: 60 } };

  it.each(["cyber", "cryptanalysis", "general_harms", null])(
    "costs nothing when it declined before any output in %s, and still counts its tokens",
    async (category) => {
      const { turn } = await run(replaying(fallingBackBeforeAnyOutput(category)).provider.streamTurn(request(QUESTION)));

      expect(turn.usage).toEqual([{ ...DECLINED, unbilled: true }, ANSWERED]);
      expect(costOf(turn.usage[0])).toBe(0);
      expect(costOf(turn.usage[1])).toBeGreaterThan(0);
    },
  );

  it.each(["bio", "frontier_llm", "reasoning_extraction", "a_category_added_later"])(
    "is priced in full when it declined before any output in %s",
    async (category) => {
      const { turn } = await run(replaying(fallingBackBeforeAnyOutput(category)).provider.streamTurn(request(QUESTION)));

      expect(turn.usage).toEqual([DECLINED, ANSWERED]);
      expect(costOf(turn.usage[0])).toBeGreaterThan(0);
    },
  );

  it("is priced in full when it declined partway through its output, whatever the category", async () => {
    const { turn } = await run(replaying(FALLBACK_REPLY).provider.streamTurn(request(QUESTION)));

    expect(turn.usage.every((call) => !("unbilled" in call))).toBe(true);
  });

  it("is priced in full when the declining model wrote output in an earlier step of the same attempt", async () => {
    const { turn } = await run(replaying(fallingBackAfterAServerTool("cyber")).provider.streamTurn(request(QUESTION)));

    expect(turn.usage.map((call) => [call.model, call.unbilled === true])).toEqual([
      [OPUS_5_5, false],
      [OPUS_5_5, false],
      ["claude-opus-5", false],
    ]);
  });

  it("pairs each declined model with its own handover's category", async () => {
    const { turn } = await run(replaying(fallingBackTwice("bio", "cyber")).provider.streamTurn(request(QUESTION)));

    expect(turn.usage.map((call) => [call.model, call.unbilled === true])).toEqual([
      [OPUS_5_5, false],
      ["claude-opus-5", true],
      ["claude-opus-4-8", false],
    ]);
  });

  it("costs nothing when no fallback ran and the refusal came before any output in an unbilled category", async () => {
    const { turn } = await run(replaying(refusedBeforeAnyOutput("cyber")).provider.streamTurn(request(QUESTION)));

    expect(turn.stop).toBe("refused");
    expect(turn.usage).toEqual([{ ...DECLINED, unbilled: true }]);
  });

  it("is priced in full when no fallback ran and the refusal came before any output in a billed category", async () => {
    const { turn } = await run(replaying(refusedBeforeAnyOutput("bio")).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([DECLINED]);
  });

  it("is priced in full when the refusal carries no stop details", async () => {
    const { turn } = await run(replaying(REFUSED_BEFORE_ANY_OUTPUT_WITHOUT_DETAILS).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([DECLINED]);
  });

  it("costs nothing when the fallback that sticky routing went straight to declined before any output in an unbilled category", async () => {
    const { turn } = await run(replaying(refusedOnTheStickyFallback("cyber")).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toEqual([{ ...ANSWERED, tokens: { ...ANSWERED.tokens, output: 0 }, unbilled: true }]);
  });

  it("is priced in full when the handovers do not line up with the attempts reported", async () => {
    const { turn } = await run(replaying(handedOverWithoutIterations("cyber")).provider.streamTurn(request(QUESTION)));

    expect(turn.usage).toHaveLength(1);
    expect(turn.usage[0]).not.toHaveProperty("unbilled");
  });

  it("prices the fallback's credited cache write as the cache read the API reports it as", async () => {
    const { turn } = await run(replaying(CREDITED_FALLBACK).provider.streamTurn(request(QUESTION)));

    expect(turn.usage[1].tokens).toMatchObject({ cacheWritten1h: 0, cacheRead: 45_000 });
  });
});

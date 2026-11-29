// The Claude adapter: the only `ModelProvider` so far. Everything that knows
// about the Anthropic API lives in this file.

import Anthropic from "@anthropic-ai/sdk";

import { messageOf } from "../errors";
import {
  ModelError,
  type ModelErrorKind,
  type ModelEvent,
  type ModelMessage,
  type ModelProvider,
  type ModelRequest,
  type ModelTurn,
  type StopReason,
  type ToolSpec,
} from "./provider";

type BetaMessage = Anthropic.Beta.BetaMessage;
type BetaMessageParam = Anthropic.Beta.BetaMessageParam;

const MODEL = "claude-opus-5-5";
/** Room for thinking plus the reply; streaming makes a high ceiling safe. */
const MAX_TOKENS = 64_000;
/** Lets a declined request be answered by the fallback model Anthropic recommends, in the same call. */
const FALLBACK_BETA = "server-side-fallback-2026-07-01";
/** Times in a row a turn is asked again because a tool call's input was not parseable JSON. */
const MAX_BROKEN_INPUT_RETRIES = 2;

export interface ClaudeProviderOptions {
  apiKey: string;
  /** Replaces the network, for tests that replay recorded streams. */
  fetch?: (url: RequestInfo | URL, init?: RequestInit) => Promise<Response>;
}

function toParam(message: ModelMessage): BetaMessageParam {
  switch (message.role) {
    case "user":
      return { role: "user", content: message.text };
    case "assistant":
      // Sent back exactly as it arrived: thinking blocks must not be altered.
      return {
        role: "assistant",
        content: (message.turn.raw as BetaMessage).content as Anthropic.Beta.BetaContentBlockParam[],
      };
    case "toolResults":
      return {
        role: "user",
        content: message.results.map((r) => ({
          type: "tool_result" as const,
          tool_use_id: r.callId,
          content: r.content,
          is_error: r.isError,
        })),
      };
  }
}

const STOP_REASONS = new Map<string | null, StopReason>([
  ["end_turn", "end"],
  ["stop_sequence", "end"],
  ["tool_use", "tools"],
  ["max_tokens", "truncated"],
  ["model_context_window_exceeded", "truncated"],
  ["refusal", "refused"],
]);

const stopOf = (message: BetaMessage): StopReason => STOP_REASONS.get(message.stop_reason) ?? "other";

function toTurn(message: BetaMessage): ModelTurn {
  // After a fallback, only the model that took over speaks for the turn.
  const handover = message.content.map((block) => block.type).lastIndexOf("fallback");
  const spoken = message.content.slice(handover + 1);
  return {
    text: spoken.flatMap((block) => (block.type === "text" ? [block.text] : [])).join(""),
    toolCalls: spoken.flatMap((block) =>
      block.type === "tool_use" ? [{ id: block.id, name: block.name, input: block.input }] : [],
    ),
    stop: stopOf(message),
    raw: message,
  };
}

interface KnownFailure {
  is(error: unknown): boolean;
  kind: ModelErrorKind;
  words: string;
}

const KNOWN_FAILURES: readonly KnownFailure[] = [
  {
    is: (error) => error instanceof Anthropic.AuthenticationError || error instanceof Anthropic.PermissionDeniedError,
    kind: "auth",
    words: "Anthropic rejected the API key.",
  },
  {
    is: (error) => error instanceof Anthropic.RateLimitError,
    kind: "rateLimit",
    words: "Anthropic's rate limit was reached. Try again in a moment.",
  },
  {
    is: (error) => error instanceof Anthropic.APIConnectionError,
    kind: "network",
    words: "Could not reach Anthropic. Check the network connection.",
  },
];

export function toModelError(error: unknown): ModelError {
  if (error instanceof ModelError) return error;
  const known = KNOWN_FAILURES.find(({ is }) => is(error));
  if (known) return new ModelError(known.kind, known.words);
  if (error instanceof Anthropic.APIError) {
    return new ModelError("other", `Anthropic returned an error (${error.status ?? "no status"}): ${error.message}`);
  }
  return new ModelError("other", messageOf(error));
}

type StreamParams = Parameters<Anthropic["beta"]["messages"]["stream"]>[0];
type MessageStream = ReturnType<Anthropic["beta"]["messages"]["stream"]>;
type StreamEvent = Anthropic.Beta.BetaRawMessageStreamEvent;

const toolParam = (tool: ToolSpec): Anthropic.Beta.BetaToolUnion => ({
  name: tool.name,
  description: tool.description,
  input_schema: tool.inputSchema as Anthropic.Beta.BetaTool.InputSchema,
  strict: true,
  eager_input_streaming: true,
});

const paramsOf = (request: ModelRequest): StreamParams => ({
  model: MODEL,
  max_tokens: MAX_TOKENS,
  betas: [FALLBACK_BETA],
  fallbacks: "default",
  thinking: { type: "adaptive" },
  output_config: { effort: "medium" },
  cache_control: { type: "ephemeral" },
  system: request.system,
  tools: request.tools.map(toolParam),
  messages: request.messages.map(toParam),
});

function modelEventOf(event: StreamEvent): ModelEvent | null {
  if (event.type === "content_block_delta" && event.delta.type === "text_delta") return { type: "text", delta: event.delta.text };
  if (event.type === "content_block_start" && event.content_block.type === "fallback") return { type: "restart" };
  return null;
}

const isBrokenToolInput = (error: unknown) =>
  error instanceof Anthropic.AnthropicError && !(error instanceof Anthropic.APIError);

async function* modelEventsOf(stream: MessageStream): AsyncGenerator<ModelEvent, BetaMessage> {
  for await (const event of stream) {
    const modelEvent = modelEventOf(event);
    if (modelEvent) yield modelEvent;
  }
  return await stream.finalMessage();
}

export function createClaudeProvider(options: ClaudeProviderOptions): ModelProvider {
  const client = new Anthropic({
    apiKey: options.apiKey,
    fetch: options.fetch,
    // The UI runs in the app's own webview and the key comes from the user's Keychain.
    dangerouslyAllowBrowser: true,
  });

  async function* streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
    for (let brokenInputs = 0; ; brokenInputs += 1) {
      const stream = client.beta.messages.stream(paramsOf(request), { signal });
      let message: BetaMessage;
      try {
        message = yield* modelEventsOf(stream);
      } catch (error) {
        if (!isBrokenToolInput(error) || brokenInputs >= MAX_BROKEN_INPUT_RETRIES) throw toModelError(error);
        yield { type: "restart" };
        continue;
      }
      yield { type: "turn", turn: toTurn(message) };
      return;
    }
  }

  return { streamTurn };
}

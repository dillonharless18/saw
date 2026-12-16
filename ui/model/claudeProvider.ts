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
  type Picture,
  type StopReason,
  type ToolResult,
  type ToolSpec,
  type UserMessage,
} from "./provider";

type BetaMessage = Anthropic.Beta.BetaMessage;
type BetaMessageParam = Anthropic.Beta.BetaMessageParam;

const MODEL = "claude-opus-5-5";
const MAX_TOKENS = 64_000;
const FALLBACK_BETA = "server-side-fallback-2026-07-01";
const MAX_BROKEN_INPUT_RETRIES_IN_A_ROW = 2;
const PROMPT_CACHE: Anthropic.Beta.BetaCacheControlEphemeral = { type: "ephemeral", ttl: "1h" };

export interface ClaudeProviderOptions {
  apiKey: string;
  fetch?: (url: RequestInfo | URL, init?: RequestInit) => Promise<Response>;
}

const contentAsItArrived = (turn: ModelTurn) =>
  (turn.raw as BetaMessage).content as Anthropic.Beta.BetaContentBlockParam[];

const imageBlock = (picture: Picture): Anthropic.Beta.BetaImageBlockParam => ({
  type: "image",
  source: { type: "base64", media_type: picture.mediaType, data: picture.data },
});

const toolResultContent = ({ content, pictures = [] }: ToolResult): Anthropic.Beta.BetaToolResultBlockParam["content"] =>
  pictures.length === 0 ? content : [...pictures.map(imageBlock), { type: "text", text: content }];

const toolResultBlock = (result: ToolResult): Anthropic.Beta.BetaToolResultBlockParam => ({
  type: "tool_result",
  tool_use_id: result.callId,
  content: toolResultContent(result),
  is_error: result.isError,
});

const userContent = ({ text, pictures = [] }: UserMessage): Anthropic.Beta.BetaMessageContentParam =>
  pictures.length === 0 ? text : [...pictures.map(imageBlock), { type: "text", text }];

function toParam(message: ModelMessage): BetaMessageParam {
  switch (message.role) {
    case "user":
      return { role: "user", content: userContent(message) };
    case "assistant":
      return { role: "assistant", content: contentAsItArrived(message.turn) };
    case "toolResults":
      return { role: "user", content: message.results.map(toolResultBlock) };
  }
}

const STOP_REASONS = new Map<BetaMessage["stop_reason"], StopReason>([
  ["end_turn", "end"],
  ["stop_sequence", "end"],
  ["tool_use", "tools"],
  ["max_tokens", "truncated"],
  ["model_context_window_exceeded", "truncated"],
  ["refusal", "refused"],
]);

const stopOf = (message: BetaMessage): StopReason => STOP_REASONS.get(message.stop_reason) ?? "other";

function spokenByTheModelThatFinished(message: BetaMessage) {
  const handover = message.content.map((block) => block.type).lastIndexOf("fallback");
  return message.content.slice(handover + 1);
}

function toTurn(message: BetaMessage): ModelTurn {
  const spoken = spokenByTheModelThatFinished(message);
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

export const toolParam = (tool: ToolSpec): Anthropic.Beta.BetaToolUnion => ({
  name: tool.name,
  description: tool.description,
  input_schema: tool.inputSchema as Anthropic.Beta.BetaTool.InputSchema,
  strict: tool.strict,
  eager_input_streaming: true,
});

const paramsOf = (request: ModelRequest): StreamParams => ({
  model: MODEL,
  max_tokens: MAX_TOKENS,
  betas: [FALLBACK_BETA],
  fallbacks: "default",
  thinking: { type: "adaptive" },
  output_config: { effort: "medium" },
  cache_control: PROMPT_CACHE,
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

const asksAgainAfter = (error: unknown, brokenInputs: number) =>
  isBrokenToolInput(error) && brokenInputs < MAX_BROKEN_INPUT_RETRIES_IN_A_ROW;

const ASKING_AGAIN = null;

async function* messageOrRestart(
  stream: MessageStream,
  brokenInputs: number,
): AsyncGenerator<ModelEvent, BetaMessage | typeof ASKING_AGAIN> {
  try {
    return yield* modelEventsOf(stream);
  } catch (error) {
    if (!asksAgainAfter(error, brokenInputs)) throw toModelError(error);
    yield { type: "restart" };
    return ASKING_AGAIN;
  }
}

export function createClaudeProvider(options: ClaudeProviderOptions): ModelProvider {
  const client = new Anthropic({
    apiKey: options.apiKey,
    fetch: options.fetch,
    dangerouslyAllowBrowser: true,
  });

  async function* streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
    for (let brokenInputs = 0; ; brokenInputs += 1) {
      const stream = client.beta.messages.stream(paramsOf(request), { signal });
      const message = yield* messageOrRestart(stream, brokenInputs);
      if (message === ASKING_AGAIN) continue;
      yield { type: "turn", turn: toTurn(message) };
      return;
    }
  }

  return { streamTurn };
}

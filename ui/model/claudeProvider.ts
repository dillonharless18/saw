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
  spendingOn,
  type Picture,
  type StopReason,
  type ToolResult,
  type ToolSpec,
  type UserMessage,
} from "./provider";
import type { ProviderProfile } from "./providerProfile";
import { NO_CALLS, type CallUsage, type TokenUse } from "./usage";

type BetaMessage = Anthropic.Beta.BetaMessage;
type BetaMessageParam = Anthropic.Beta.BetaMessageParam;
type BetaCacheCreation = Anthropic.Beta.BetaCacheCreation;
type BetaAttemptUsage = Anthropic.Beta.BetaMessageIterationUsage | Anthropic.Beta.BetaFallbackMessageIterationUsage;
type BetaIterationUsage = NonNullable<Anthropic.Beta.BetaUsage["iterations"]>[number];

const MOST_TIMES_ASKED_AGAIN_IN_A_ROW = 2;
const PROMPT_CACHE: Anthropic.Beta.BetaCacheControlEphemeral = { type: "ephemeral", ttl: "1h" };

export interface ClaudeProviderOptions {
  apiKey: string;
  profile: ProviderProfile;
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

interface ReportedUsage {
  input_tokens: number | null;
  output_tokens: number | null;
  cache_creation_input_tokens: number | null;
  cache_read_input_tokens: number | null;
  cache_creation?: BetaCacheCreation | null;
}

function cacheWritesOf(written: number, lifetimes: BetaCacheCreation | null | undefined) {
  const fiveMinutes = Math.min(lifetimes?.ephemeral_5m_input_tokens ?? 0, written);
  return { cacheWritten5m: fiveMinutes, cacheWritten1h: written - fiveMinutes };
}

const tokensOf = (usage: ReportedUsage): TokenUse => ({
  input: usage.input_tokens ?? 0,
  ...cacheWritesOf(usage.cache_creation_input_tokens ?? 0, usage.cache_creation),
  cacheRead: usage.cache_read_input_tokens ?? 0,
  output: usage.output_tokens ?? 0,
});

const isModelAttempt = (iteration: BetaIterationUsage): iteration is BetaAttemptUsage =>
  iteration.type === "message" || iteration.type === "fallback_message";

function callsOf(message: BetaMessage, askedModel: string): CallUsage[] {
  const attempts = (message.usage.iterations ?? []).filter(isModelAttempt);
  if (attempts.length === 0) return [{ model: message.model, tokens: tokensOf(message.usage) }];
  return attempts.map((attempt) => ({ model: attempt.model ?? askedModel, tokens: tokensOf(attempt) }));
}

function toTurn(message: BetaMessage, askedModel: string, abandonedBefore: readonly CallUsage[]): ModelTurn {
  const spoken = spokenByTheModelThatFinished(message);
  return {
    text: spoken.flatMap((block) => (block.type === "text" ? [block.text] : [])).join(""),
    toolCalls: spoken.flatMap((block) =>
      block.type === "tool_use" ? [{ id: block.id, name: block.name, input: block.input }] : [],
    ),
    stop: stopOf(message),
    usage: [...abandonedBefore, ...callsOf(message, askedModel)],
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

export const toolParam = (tool: ToolSpec, profile: ProviderProfile): Anthropic.Beta.BetaToolUnion => ({
  name: tool.name,
  description: tool.description,
  input_schema: tool.inputSchema as Anthropic.Beta.BetaTool.InputSchema,
  ...(profile.strictTools && { strict: tool.strict }),
  ...(profile.eagerToolInput && { eager_input_streaming: true }),
});

const textBlock = (text: string): Anthropic.Beta.BetaTextBlockParam => ({ type: "text", text });

function cachedSystemOf({ system, fixedSystemLength = system.length }: ModelRequest): StreamParams["system"] {
  const fixed = system.slice(0, Math.max(0, fixedSystemLength));
  const varying = system.slice(fixed.length);
  if (fixed === "") return system;
  return [{ ...textBlock(fixed), cache_control: PROMPT_CACHE }, ...(varying === "" ? [] : [textBlock(varying)])];
}

const systemParamOf = (request: ModelRequest, profile: ProviderProfile): StreamParams["system"] =>
  profile.promptCache ? cachedSystemOf(request) : request.system;

export const paramsOf = (request: ModelRequest, profile: ProviderProfile): StreamParams => ({
  model: profile.model,
  max_tokens: profile.maxTokens,
  ...(profile.betas.length > 0 && { betas: [...profile.betas] }),
  ...(profile.fallbacks && { fallbacks: "default" as const }),
  ...(profile.thinking && { thinking: { type: "adaptive" as const } }),
  ...(profile.effort && { output_config: { effort: profile.effort } }),
  ...(profile.promptCache && { cache_control: PROMPT_CACHE }),
  system: systemParamOf(request, profile),
  tools: request.tools.map((tool) => toolParam(tool, profile)),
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

const asksAgainAfter = (error: unknown, timesAskedAgain: number) =>
  isBrokenToolInput(error) && timesAskedAgain < MOST_TIMES_ASKED_AGAIN_IN_A_ROW;

type Attempt = { finished: BetaMessage } | { abandoned: readonly CallUsage[] };

function callsSoFarOf(stream: MessageStream, askedModel: string): readonly CallUsage[] {
  const soFar = stream.currentMessage;
  return soFar ? callsOf(soFar, askedModel) : NO_CALLS;
}

async function* messageOrRestart(
  stream: MessageStream,
  askedModel: string,
  timesAskedAgain: number,
  abandonedBefore: readonly CallUsage[],
): AsyncGenerator<ModelEvent, Attempt> {
  try {
    return { finished: yield* modelEventsOf(stream) };
  } catch (error) {
    if (!asksAgainAfter(error, timesAskedAgain)) throw spendingOn(toModelError(error), [...abandonedBefore, ...callsSoFarOf(stream, askedModel)]);
    yield { type: "restart" };
    return { abandoned: callsSoFarOf(stream, askedModel) };
  }
}

export function createClaudeProvider(options: ClaudeProviderOptions): ModelProvider {
  const { profile } = options;
  const client = new Anthropic({
    apiKey: options.apiKey,
    fetch: options.fetch,
    dangerouslyAllowBrowser: true,
  });

  async function* streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
    let abandoned: readonly CallUsage[] = NO_CALLS;
    for (let timesAskedAgain = 0; ; timesAskedAgain += 1) {
      const stream = client.beta.messages.stream(paramsOf(request, profile), { signal });
      const attempt = yield* messageOrRestart(stream, profile.model, timesAskedAgain, abandoned);
      if ("abandoned" in attempt) {
        abandoned = [...abandoned, ...attempt.abandoned];
        continue;
      }
      yield { type: "turn", turn: toTurn(attempt.finished, profile.model, abandoned) };
      return;
    }
  }

  return { streamTurn };
}

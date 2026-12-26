import Anthropic from "@anthropic-ai/sdk";
import type { BetaMessageStream } from "@anthropic-ai/sdk/lib/BetaMessageStream";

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
import { fingerprintOf } from "./fingerprint";
import type { ProviderProfile } from "./providerProfile";
import { NO_CALLS, type CallUsage, type TokenUse } from "./usage";

type BetaMessage = Anthropic.Beta.BetaMessage;
type BetaMessageParam = Anthropic.Beta.BetaMessageParam;
type BetaCacheCreation = Anthropic.Beta.BetaCacheCreation;
type BetaAttemptUsage = Anthropic.Beta.BetaMessageIterationUsage | Anthropic.Beta.BetaFallbackMessageIterationUsage;
type BetaIterationUsage = NonNullable<Anthropic.Beta.BetaUsage["iterations"]>[number];

const MOST_ATTEMPTS_IN_A_ROW = 3;
const MOST_TIMES_ASKED_AGAIN_IN_A_ROW = MOST_ATTEMPTS_IN_A_ROW - 1;
const PROMPT_CACHE: Anthropic.Beta.BetaCacheControlEphemeral = { type: "ephemeral", ttl: "1h" };

export interface ClaudeProviderOptions {
  apiKey: string;
  profile: ProviderProfile;
  fetch?: (url: RequestInfo | URL, init?: RequestInit) => Promise<Response>;
}

interface ClaudeRecord {
  message: BetaMessage;
  madeUnder: string;
  leftOutEarlierThinking: boolean;
}

const MADE_UNDER_A_PREFIX_UNKNOWN = "";

const isRecord = (raw: unknown): raw is ClaudeRecord => typeof raw === "object" && raw !== null && "madeUnder" in raw;

const recordOf = ({ raw }: ModelTurn): ClaudeRecord =>
  isRecord(raw) ? raw : { message: raw as BetaMessage, madeUnder: MADE_UNDER_A_PREFIX_UNKNOWN, leftOutEarlierThinking: false };

const contentAsItArrived = (turn: ModelTurn) => recordOf(turn).message.content as Anthropic.Beta.BetaContentBlockParam[];

const isThinking = ({ type }: Anthropic.Beta.BetaContentBlockParam) => type === "thinking" || type === "redacted_thinking";

function contentSentBack(turn: ModelTurn, withThinking: boolean) {
  const content = contentAsItArrived(turn);
  return withThinking || !Array.isArray(content) ? content : content.filter((block) => !isThinking(block));
}

const madeUnderOf = ({ system, fixedSystemLength = system.length, tools }: ModelRequest, profile: ProviderProfile) =>
  fingerprintOf(JSON.stringify([system, fixedSystemLength, tools, profile.promptCache, profile.strictTools, profile.eagerToolInput]));

function lastIndexWhere<T>(items: readonly T[], test: (item: T) => boolean): number {
  for (let at = items.length - 1; at >= 0; at -= 1) if (test(items[at])) return at;
  return -1;
}

interface Sending {
  madeUnder: string;
  leavingOutThinking: boolean;
}

function thinkingSentBackIn(messages: readonly ModelMessage[], { madeUnder, leavingOutThinking }: Sending): boolean[] {
  const records = messages.map((message) => (message.role === "assistant" ? recordOf(message.turn) : null));
  const lastLeftOut = lastIndexWhere(records, (record) => record?.leftOutEarlierThinking === true);
  return records.map((record, at) => !leavingOutThinking && record !== null && record.madeUnder === madeUnder && at >= lastLeftOut);
}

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

function toParam(message: ModelMessage, withThinking: boolean): BetaMessageParam {
  switch (message.role) {
    case "user":
      return { role: "user", content: userContent(message) };
    case "assistant":
      return { role: "assistant", content: contentSentBack(message.turn, withThinking) };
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

type RefusalCategory = string | null;

const UNBILLED_BEFORE_ANY_OUTPUT: ReadonlySet<RefusalCategory> = new Set(["cyber", "cryptanalysis", "general_harms", null]);

type Decline = { category: RefusalCategory } | null;

interface AttemptByOneModel {
  model: string;
  entries: readonly ReportedUsage[];
}

const handoversOf = (message: BetaMessage): Decline[] =>
  message.content.flatMap((block) => (block.type === "fallback" ? [{ category: block.trigger.category }] : []));

const finalDeclineOf = ({ stop_reason, stop_details }: BetaMessage): Decline =>
  stop_reason === "refusal" && stop_details?.type === "refusal" ? { category: stop_details.category } : null;

function attemptsOf(entries: readonly { model: string; usage: ReportedUsage }[]): AttemptByOneModel[] {
  return entries.reduce<AttemptByOneModel[]>((attempts, { model, usage }) => {
    const last = attempts.at(-1);
    if (last?.model === model) return [...attempts.slice(0, -1), { model, entries: [...last.entries, usage] }];
    return [...attempts, { model, entries: [usage] }];
  }, []);
}

function declinesOf(message: BetaMessage, attempts: number): Decline[] {
  const handovers = handoversOf(message);
  if (handovers.length !== attempts - 1) return Array<Decline>(attempts).fill(null);
  return [...handovers, finalDeclineOf(message)];
}

const isUnbilled = ({ entries }: AttemptByOneModel, decline: Decline) =>
  decline !== null && UNBILLED_BEFORE_ANY_OUTPUT.has(decline.category) && entries.every((usage) => usage.output_tokens === 0);

const callOf = (model: string, usage: ReportedUsage, unbilled: boolean): CallUsage => ({
  model,
  tokens: tokensOf(usage),
  ...(unbilled && { unbilled: true as const }),
});

function reportedEntriesOf(message: BetaMessage, askedModel: string) {
  const attempts = (message.usage.iterations ?? []).filter(isModelAttempt);
  if (attempts.length === 0) return [{ model: message.model, usage: message.usage }];
  return attempts.map((attempt) => ({ model: attempt.model ?? askedModel, usage: attempt }));
}

function callsOfAttempt(attempt: AttemptByOneModel, decline: Decline): CallUsage[] {
  const unbilled = isUnbilled(attempt, decline);
  return attempt.entries.map((usage) => callOf(attempt.model, usage, unbilled));
}

function callsOf(message: BetaMessage, askedModel: string): CallUsage[] {
  const attempts = attemptsOf(reportedEntriesOf(message, askedModel));
  const declines = declinesOf(message, attempts.length);
  return attempts.flatMap((attempt, at) => callsOfAttempt(attempt, declines[at]));
}

interface Asking extends Sending {
  model: string;
  abandoned: readonly CallUsage[];
  timesAskedAgain: number;
}

function toTurn(message: BetaMessage, asked: Asking): ModelTurn {
  const spoken = spokenByTheModelThatFinished(message);
  return {
    text: spoken.flatMap((block) => (block.type === "text" ? [block.text] : [])).join(""),
    toolCalls: spoken.flatMap((block) =>
      block.type === "tool_use" ? [{ id: block.id, name: block.name, input: block.input }] : [],
    ),
    stop: stopOf(message),
    usage: [...asked.abandoned, ...callsOf(message, asked.model)],
    raw: { message, madeUnder: asked.madeUnder, leftOutEarlierThinking: asked.leavingOutThinking } satisfies ClaudeRecord,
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
type MessageStream = BetaMessageStream;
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

function messagesSent({ messages }: ModelRequest, sending: Sending): BetaMessageParam[] {
  const withThinking = thinkingSentBackIn(messages, sending);
  return messages.map((message, at) => toParam(message, withThinking[at]));
}

const sendingAsMade = (request: ModelRequest, profile: ProviderProfile): Sending => ({
  madeUnder: madeUnderOf(request, profile),
  leavingOutThinking: false,
});

export const paramsOf = (request: ModelRequest, profile: ProviderProfile, sending = sendingAsMade(request, profile)): StreamParams => ({
  model: profile.model,
  max_tokens: profile.maxTokens,
  ...(profile.betas.length > 0 && { betas: [...profile.betas] }),
  ...(profile.fallbacks && { fallbacks: "default" as const }),
  ...(profile.thinking && { thinking: { type: "adaptive" as const } }),
  ...(profile.effort && { output_config: { effort: profile.effort } }),
  ...(profile.promptCache && { cache_control: PROMPT_CACHE }),
  system: systemParamOf(request, profile),
  tools: request.tools.map((tool) => toolParam(tool, profile)),
  messages: messagesSent(request, sending),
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

const mayAskAgain = (timesAskedAgain: number) => timesAskedAgain < MOST_TIMES_ASKED_AGAIN_IN_A_ROW;

const asksAgainAfter = (error: unknown, timesAskedAgain: number) => isBrokenToolInput(error) && mayAskAgain(timesAskedAgain);

const isBoundToADifferentConversation = (error: unknown) =>
  error instanceof Anthropic.BadRequestError && error.message.includes("bound to a different conversation");

const FAILED_ITS_SCHEMA = "schema_enforcement_failed";

const failedItsSchema = (message: BetaMessage) => (message.stop_reason as string | null) === FAILED_ITS_SCHEMA;

export const NO_TOOL_CALL_FITTED =
  `Claude's last tool call did not fit the tool's form, after ${MOST_ATTEMPTS_IN_A_ROW} tries running, so SAW ran none of them. ` +
  "Ask again, perhaps in other words.";

type Attempt = { finished: BetaMessage } | { abandoned: readonly CallUsage[] } | { boundElsewhere: true };

type AfterAttempt = { askAgain: Asking; restart: boolean } | { turn: ModelTurn } | { fail: ModelError };

const askedAgain = (asking: Asking, spent: readonly CallUsage[]): Asking => ({
  ...asking,
  abandoned: [...asking.abandoned, ...spent],
  timesAskedAgain: asking.timesAskedAgain + 1,
});

function afterAttempt(attempt: Attempt, asking: Asking): AfterAttempt {
  if ("boundElsewhere" in attempt) return { askAgain: { ...asking, leavingOutThinking: true }, restart: false };
  if ("abandoned" in attempt) return { askAgain: askedAgain(asking, attempt.abandoned), restart: false };
  const { finished } = attempt;
  if (!failedItsSchema(finished)) return { turn: toTurn(finished, asking) };
  const spent = callsOf(finished, asking.model);
  if (!mayAskAgain(asking.timesAskedAgain)) return { fail: new ModelError("other", NO_TOOL_CALL_FITTED, [...asking.abandoned, ...spent]) };
  return { askAgain: askedAgain(asking, spent), restart: true };
}

function callsSoFarOf(stream: MessageStream, askedModel: string): readonly CallUsage[] {
  const soFar = stream.currentMessage;
  return soFar ? callsOf(soFar, askedModel) : NO_CALLS;
}

async function* messageOrRestart(stream: MessageStream, asking: Asking): AsyncGenerator<ModelEvent, Attempt> {
  try {
    return { finished: yield* modelEventsOf(stream) };
  } catch (error) {
    if (!asking.leavingOutThinking && isBoundToADifferentConversation(error)) return { boundElsewhere: true };
    const soFar = callsSoFarOf(stream, asking.model);
    if (!asksAgainAfter(error, asking.timesAskedAgain)) throw spendingOn(toModelError(error), [...asking.abandoned, ...soFar]);
    yield { type: "restart" };
    return { abandoned: soFar };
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
    let asking: Asking = { ...sendingAsMade(request, profile), model: profile.model, abandoned: NO_CALLS, timesAskedAgain: 0 };
    for (;;) {
      const stream = client.beta.messages.stream(paramsOf(request, profile, asking), { signal });
      const next = afterAttempt(yield* messageOrRestart(stream, asking), asking);
      if ("turn" in next) {
        yield { type: "turn", turn: next.turn };
        return;
      }
      if ("fail" in next) throw next.fail;
      if (next.restart) yield { type: "restart" };
      asking = next.askAgain;
    }
  }

  return { streamTurn };
}

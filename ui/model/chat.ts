import { messageOf } from "../errors";
import { ModelError, NO_PICTURES, type ModelEvent, type ModelMessage, type ModelProvider, type ModelRequest, type ModelTurn, type Picture, type ToolCall, type ToolResult, type ToolSpec, type UserMessage } from "./provider";
import type { CallUsage } from "./usage";
import { cutOffNote, workDoneIn, type WorkDone } from "./workDone";

export interface ToolReply {
  text: string;
  pictures: readonly Picture[];
}

export interface Tool {
  spec: ToolSpec;
  run(input: unknown, signal?: AbortSignal): Promise<string | ToolReply>;
}

export interface ChatSetup {
  provider: ModelProvider;
  tools: Tool[];
  system: string;
  fixedSystemLength?: number;
}

export type ToolOutcome = "done" | "refused";

export type ChatEvent =
  | { type: "text"; delta: string }
  | { type: "restart" }
  | { type: "tool"; call: ToolCall }
  | { type: "toolEnded"; call: ToolCall; outcome: ToolOutcome }
  | { type: "thinking" }
  | { type: "spent"; calls: readonly CallUsage[] };

export type Outcome =
  | { status: "answered"; text: string }
  | { status: "truncated"; text: string }
  | { status: "refused" }
  | { status: "gaveUp"; work: WorkDone }
  | { status: "stopped"; text: string };

export type Question = string | { text: string; pictures: readonly Picture[] };

export function userMessageOf(question: Question): UserMessage {
  const { text, pictures } = typeof question === "string" ? { text: question, pictures: NO_PICTURES } : question;
  return pictures.length > 0 ? { role: "user", text, pictures } : { role: "user", text };
}

export const MAX_TOOL_CALLS = 40;

const roomForAnotherRound = (callsSoFar: number) => callsSoFar < MAX_TOOL_CALLS;

export const NOT_RUN = "Not run: the user stopped the reply.";

export function stoppedNote(seenOfStoppedTurn: string): string {
  const shown = seenOfStoppedTurn.trim();
  return shown
    ? `(The user stopped your reply before it finished. What they saw of it: "${shown}")`
    : "(The user stopped your reply here.)";
}

type Exchange = { outcome: Outcome; history: ModelMessage[] };

type Settled = Exchange & { unread: UserMessage[] };

export interface Inbox {
  put(message: UserMessage): void;
  takeAll(): UserMessage[];
}

export function createInbox(): Inbox {
  let waiting: UserMessage[] = [];
  return {
    put: (message) => void waiting.push(message),
    takeAll: () => {
      const taken = waiting;
      waiting = [];
      return taken;
    },
  };
}

const MID_TASK_NOTE = "(Sent while you were working. Take it into account as you carry on.)";

export const sentMidTask = (message: UserMessage): UserMessage => ({ ...message, text: `${MID_TASK_NOTE}\n\n${message.text}` });

const forgetsTheExchange = ({ status }: Outcome) => status === "refused" || status === "truncated";

export function settledWith({ outcome, history }: Exchange, delivered: readonly UserMessage[], unread: readonly UserMessage[]): Settled {
  if (outcome.status === "stopped") return { outcome, history: [...history, ...unread.map(sentMidTask)], unread: [] };
  if (forgetsTheExchange(outcome)) return { outcome, history, unread: [...delivered, ...unread] };
  return { outcome, history, unread: [...unread] };
}

type StreamedText = Extract<ChatEvent, { type: "text" | "restart" }>;

interface StreamedTurn {
  turn: ModelTurn | null;
  textSoFar: string;
}

const NO_RESULT = "the model provider ended a turn without a result";

const isStopped = (signal?: AbortSignal) => signal?.aborted === true;

export const whenStopped = (signal: AbortSignal): Promise<void> =>
  new Promise((stopped) => (isStopped(signal) ? stopped() : signal.addEventListener("abort", () => stopped(), { once: true })));

const textAfter = (textSoFar: string, event: StreamedText) => (event.type === "text" ? textSoFar + event.delta : "");

function chatEventOf(event: ModelEvent): ChatEvent | null {
  if (event.type !== "turn") return event;
  return event.turn.usage.length > 0 ? { type: "spent", calls: event.turn.usage } : null;
}

const spentBy = (error: unknown): ChatEvent | null =>
  error instanceof ModelError && error.spent.length > 0 ? { type: "spent", calls: error.spent } : null;

function reportSpentBy(error: unknown, onEvent: (event: ChatEvent) => void) {
  const spent = spentBy(error);
  if (spent) onEvent(spent);
}

const streamedAfter = (streamed: StreamedTurn, event: ModelEvent): StreamedTurn =>
  event.type === "turn"
    ? { ...streamed, turn: event.turn }
    : { ...streamed, textSoFar: textAfter(streamed.textSoFar, event) };

const requestOf = (setup: ChatSetup, messages: readonly ModelMessage[]): ModelRequest => ({
  system: setup.system,
  ...(setup.fixedSystemLength !== undefined && { fixedSystemLength: setup.fixedSystemLength }),
  messages: [...messages],
  tools: setup.tools.map((t) => t.spec),
});

function outcomeNotToActOn(turn: ModelTurn): Outcome | null {
  if (turn.stop === "refused") return { status: "refused" };
  if (turn.stop === "truncated") return { status: "truncated", text: turn.text };
  return null;
}

const asksForTools = (turn: ModelTurn) => turn.stop === "tools" && turn.toolCalls.length > 0;

type TurnNext =
  | { kind: "stopped"; text: string }
  | { kind: "abandoned"; outcome: Outcome }
  | { kind: "answered"; turn: ModelTurn }
  | { kind: "runTools"; turn: ModelTurn };

type EndingTurn = Exclude<TurnNext, { kind: "runTools" }>;

export function nextAfter({ turn, textSoFar }: StreamedTurn, userStopped: boolean): TurnNext {
  if (userStopped) return { kind: "stopped", text: textSoFar };
  if (!turn) throw new Error(NO_RESULT);
  const notActedOn = outcomeNotToActOn(turn);
  if (notActedOn) return { kind: "abandoned", outcome: notActedOn };
  return asksForTools(turn) ? { kind: "runTools", turn } : { kind: "answered", turn };
}

const abandonedExchange = (history: readonly ModelMessage[], outcome: Outcome): Exchange => ({ outcome, history: [...history] });

function gaveUpExchange(history: readonly ModelMessage[], messages: readonly ModelMessage[]): Exchange {
  const work = workDoneIn(messages.slice(history.length));
  return { outcome: { status: "gaveUp", work }, history: [...messages, { role: "user", text: cutOffNote(work) }] };
}

const stoppedExchange = (messages: readonly ModelMessage[], text: string): Exchange => ({
  outcome: { status: "stopped", text },
  history: [...messages, { role: "user", text: stoppedNote(text) }],
});

const answeredExchange = (messages: readonly ModelMessage[], turn: ModelTurn): Exchange => ({
  outcome: { status: "answered", text: turn.text },
  history: [...messages, { role: "assistant", turn }],
});

function exchangeEndedBy(next: EndingTurn, history: readonly ModelMessage[], messages: readonly ModelMessage[]): Exchange {
  switch (next.kind) {
    case "stopped":
      return stoppedExchange(messages, next.text);
    case "abandoned":
      return abandonedExchange(history, next.outcome);
    case "answered":
      return answeredExchange(messages, next.turn);
  }
}

const outcomeOf = (result: ToolResult): ToolOutcome => (result.isError ? "refused" : "done");

const refused = (call: ToolCall, words: string): ToolResult => ({ callId: call.id, content: words, isError: true });

const notRun = (call: ToolCall): ToolResult => refused(call, NOT_RUN);

function doneResult(call: ToolCall, reply: string | ToolReply): ToolResult {
  if (typeof reply === "string") return { callId: call.id, content: reply, isError: false };
  return { callId: call.id, content: reply.text, isError: false, pictures: reply.pictures };
}

async function runTool(tools: Tool[], call: ToolCall, signal?: AbortSignal): Promise<ToolResult> {
  const tool = tools.find((t) => t.spec.name === call.name);
  if (!tool) return refused(call, `Unknown tool: ${call.name}`);
  try {
    return doneResult(call, await tool.run(call.input, signal));
  } catch (error) {
    return refused(call, messageOf(error));
  }
}

async function runCalls(
  tools: Tool[],
  calls: readonly ToolCall[],
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<ToolResult[]> {
  const results: ToolResult[] = [];
  for (const call of calls) {
    if (isStopped(signal)) {
      results.push(notRun(call));
      continue;
    }
    onEvent({ type: "tool", call });
    const result = await runTool(tools, call, signal);
    onEvent({ type: "toolEnded", call, outcome: outcomeOf(result) });
    results.push(result);
  }
  return results;
}

const spentInTurn = (event: ModelEvent): ChatEvent | null => (event.type === "turn" ? chatEventOf(event) : null);

async function whatTheRestSpent(events: AsyncIterator<ModelEvent>): Promise<ChatEvent | null> {
  let spent: ChatEvent | null = null;
  try {
    for (let next = await events.next(); !next.done; next = await events.next()) spent = spentInTurn(next.value) ?? spent;
    return spent;
  } catch (error) {
    return spentBy(error);
  }
}

async function streamOneTurn(
  setup: ChatSetup,
  messages: readonly ModelMessage[],
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<StreamedTurn> {
  let streamed: StreamedTurn = { turn: null, textSoFar: "" };
  const request = requestOf(setup, messages);
  const events = setup.provider.streamTurn(request, signal)[Symbol.asyncIterator]();
  let handedOn = false;
  try {
    for (let next = await events.next(); !next.done; next = await events.next()) {
      streamed = streamedAfter(streamed, next.value);
      const chatEvent = chatEventOf(next.value);
      if (chatEvent) onEvent(chatEvent);
      if (isStopped(signal)) {
        handedOn = true;
        void whatTheRestSpent(events).then((spent) => spent && onEvent(spent));
        break;
      }
    }
  } catch (error) {
    reportSpentBy(error, onEvent);
    if (!isStopped(signal)) throw error;
  } finally {
    if (!handedOn) await events.return?.();
  }
  return streamed;
}

export async function ask(
  setup: ChatSetup,
  history: readonly ModelMessage[],
  question: Question,
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
  inbox: Inbox = createInbox(),
): Promise<Settled> {
  const delivered: UserMessage[] = [];
  const taking = (): UserMessage[] => {
    const taken = inbox.takeAll();
    delivered.push(...taken);
    return taken;
  };
  const exchange = await exchangeTakingMail(setup, history, question, onEvent, taking, signal);
  return settledWith(exchange, delivered, inbox.takeAll());
}

async function exchangeTakingMail(
  setup: ChatSetup,
  history: readonly ModelMessage[],
  question: Question,
  onEvent: (event: ChatEvent) => void,
  takeMail: () => UserMessage[],
  signal?: AbortSignal,
): Promise<Exchange> {
  const messages: ModelMessage[] = [...history, userMessageOf(question)];
  let calls = 0;
  while (roomForAnotherRound(calls)) {
    if (isStopped(signal)) return stoppedExchange(messages, "");
    messages.push(...takeMail().map(sentMidTask));
    if (calls > 0) onEvent({ type: "thinking" });
    const next = nextAfter(await streamOneTurn(setup, messages, onEvent, signal), isStopped(signal));
    if (next.kind !== "runTools") return exchangeEndedBy(next, history, messages);
    messages.push({ role: "assistant", turn: next.turn });
    messages.push({ role: "toolResults", results: await runCalls(setup.tools, next.turn.toolCalls, onEvent, signal) });
    calls += next.turn.toolCalls.length;
  }
  return isStopped(signal) ? stoppedExchange(messages, "") : gaveUpExchange(history, messages);
}

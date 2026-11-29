// The tool loop: one question in, model turns until the model stops asking
// for tools. Provider-neutral; it only knows the `ModelProvider` seam.

import { messageOf } from "../errors";
import type { ModelMessage, ModelProvider, ModelRequest, ModelTurn, ToolCall, ToolResult, ToolSpec } from "./provider";

/** A tool the loop can run. `run` validates its own input; a throw is reported to the model. */
export interface Tool {
  spec: ToolSpec;
  run(input: unknown): Promise<string>;
}

export interface ChatSetup {
  provider: ModelProvider;
  tools: Tool[];
  system: string;
}

export type ChatEvent =
  | { type: "text"; delta: string }
  /** Text streamed so far in the current turn is void; drop it. */
  | { type: "restart" }
  /** A tool is about to run. */
  | { type: "tool"; call: ToolCall };

export type Outcome =
  | { status: "answered"; text: string }
  /** The reply ran out of output; `text` is what arrived. */
  | { status: "truncated"; text: string }
  | { status: "refused" }
  /** The model was still asking for tools after `MAX_TURNS` turns. */
  | { status: "gaveUp" }
  /** The user stopped the reply; `text` is what had arrived of the turn under way. */
  | { status: "stopped"; text: string };

/** Model turns allowed for one question. */
export const MAX_TURNS = 8;

/** The result given for a tool call that was never started because the reply was stopped. */
export const NOT_RUN = "Not run: the user stopped the reply.";

/** What the model is told in place of a turn the user stopped: `seen` is the text of that turn they saw. */
export function stoppedNote(seen: string): string {
  const shown = seen.trim();
  return shown
    ? `(The user stopped your reply before it finished. What they saw of it: "${shown}")`
    : "(The user stopped your reply here.)";
}

type Exchange = { outcome: Outcome; history: ModelMessage[] };

type StreamedText = Exclude<ChatEvent, { type: "tool" }>;

interface StreamedTurn {
  turn: ModelTurn | null;
  textSoFar: string;
}

const NO_RESULT = "the model provider ended a turn without a result";

const isStopped = (signal?: AbortSignal) => signal?.aborted === true;

const textAfter = (textSoFar: string, event: StreamedText) => (event.type === "text" ? textSoFar + event.delta : "");

const requestOf = (setup: ChatSetup, messages: readonly ModelMessage[]): ModelRequest => ({
  system: setup.system,
  messages: [...messages],
  tools: setup.tools.map((t) => t.spec),
});

function outcomeNotToActOn(turn: ModelTurn): Outcome | null {
  if (turn.stop === "refused") return { status: "refused" };
  if (turn.stop === "truncated") return { status: "truncated", text: turn.text };
  return null;
}

const asksForTools = (turn: ModelTurn) => turn.stop === "tools" && turn.toolCalls.length > 0;

const notRun = (call: ToolCall): ToolResult => ({ callId: call.id, content: NOT_RUN, isError: true });

async function runTool(tools: Tool[], call: ToolCall): Promise<ToolResult> {
  const tool = tools.find((t) => t.spec.name === call.name);
  if (!tool) return { callId: call.id, content: `Unknown tool: ${call.name}`, isError: true };
  try {
    return { callId: call.id, content: await tool.run(call.input), isError: false };
  } catch (error) {
    return { callId: call.id, content: messageOf(error), isError: true };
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
    results.push(await runTool(tools, call));
  }
  return results;
}

async function streamOneTurn(
  setup: ChatSetup,
  messages: readonly ModelMessage[],
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<StreamedTurn> {
  let turn: ModelTurn | null = null;
  let textSoFar = "";
  const request = requestOf(setup, messages);
  try {
    for await (const event of setup.provider.streamTurn(request, signal)) {
      if (event.type === "turn") turn = event.turn;
      else {
        textSoFar = textAfter(textSoFar, event);
        onEvent(event);
      }
      if (isStopped(signal)) break;
    }
  } catch (error) {
    if (!isStopped(signal)) throw error;
  }
  return { turn, textSoFar };
}

/**
 * Ask `question` after `history`. Resolves to the outcome and the
 * conversation to continue from: `history` plus this exchange when it was
 * answered, `history` as it was otherwise (a refused or cut-off exchange is
 * not replayed). Provider failures reject.
 *
 * `signal` stops the reply: the request under way is dropped, a tool already
 * running finishes and no other is started. The conversation then keeps the
 * question and every finished tool round, since their effects stand, and
 * ends with a note to the model in place of the turn that was cut.
 */
export async function ask(
  setup: ChatSetup,
  history: readonly ModelMessage[],
  question: string,
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<Exchange> {
  const messages: ModelMessage[] = [...history, { role: "user", text: question }];
  const abandoned = (outcome: Outcome): Exchange => ({ outcome, history: [...history] });
  const stopped = (text: string): Exchange => ({
    outcome: { status: "stopped", text },
    history: [...messages, { role: "user", text: stoppedNote(text) }],
  });

  for (let turns = 0; turns < MAX_TURNS; turns++) {
    if (isStopped(signal)) return stopped("");
    const { turn, textSoFar } = await streamOneTurn(setup, messages, onEvent, signal);
    if (isStopped(signal)) return stopped(textSoFar);
    if (!turn) throw new Error(NO_RESULT);
    const notActedOn = outcomeNotToActOn(turn);
    if (notActedOn) return abandoned(notActedOn);
    messages.push({ role: "assistant", turn });
    if (!asksForTools(turn)) return { outcome: { status: "answered", text: turn.text }, history: messages };
    messages.push({ role: "toolResults", results: await runCalls(setup.tools, turn.toolCalls, onEvent, signal) });
  }
  return isStopped(signal) ? stopped("") : abandoned({ status: "gaveUp" });
}

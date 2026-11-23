// The tool loop: one question in, model turns until the model stops asking
// for tools. Provider-neutral; it only knows the `ModelProvider` seam.

import { messageOf } from "../errors";
import type { ModelMessage, ModelProvider, ModelTurn, ToolCall, ToolResult, ToolSpec } from "./provider";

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

async function runTool(tools: Tool[], call: ToolCall): Promise<ToolResult> {
  const tool = tools.find((t) => t.spec.name === call.name);
  if (!tool) return { callId: call.id, content: `Unknown tool: ${call.name}`, isError: true };
  try {
    return { callId: call.id, content: await tool.run(call.input), isError: false };
  } catch (error) {
    return { callId: call.id, content: messageOf(error), isError: true };
  }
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
): Promise<{ outcome: Outcome; history: ModelMessage[] }> {
  const messages: ModelMessage[] = [...history, { role: "user", text: question }];
  const abandoned = (outcome: Outcome) => ({ outcome, history: [...history] });
  const stopped = (text: string) => ({
    outcome: { status: "stopped", text } satisfies Outcome,
    history: [...messages, { role: "user", text: stoppedNote(text) } satisfies ModelMessage],
  });

  for (let turns = 0; turns < MAX_TURNS; turns++) {
    if (signal?.aborted) return stopped("");
    let turn: ModelTurn | null = null;
    // The text of this turn so far, in case it is stopped.
    let text = "";
    const request = { system: setup.system, messages: [...messages], tools: setup.tools.map((t) => t.spec) };
    try {
      for await (const event of setup.provider.streamTurn(request, signal)) {
        if (event.type === "turn") turn = event.turn;
        else {
          text = event.type === "text" ? text + event.delta : "";
          onEvent(event);
        }
        // Checked here too: a provider need not notice the signal itself.
        if (signal?.aborted) break;
      }
    } catch (error) {
      // Whatever a dropped request throws, it was the stop.
      if (!signal?.aborted) throw error;
    }
    // A turn that had just finished is cut too: acting on it would start what the user stopped.
    if (signal?.aborted) return stopped(text);
    if (!turn) throw new Error("the model provider ended a turn without a result");

    // A refused or cut-off turn may hold half-written tool calls: never run them.
    if (turn.stop === "refused") return abandoned({ status: "refused" });
    if (turn.stop === "truncated") return abandoned({ status: "truncated", text: turn.text });

    messages.push({ role: "assistant", turn });
    if (turn.stop !== "tools" || turn.toolCalls.length === 0) {
      return { outcome: { status: "answered", text: turn.text }, history: messages };
    }

    const results: ToolResult[] = [];
    for (const call of turn.toolCalls) {
      if (signal?.aborted) {
        results.push({ callId: call.id, content: NOT_RUN, isError: true });
        continue;
      }
      onEvent({ type: "tool", call });
      results.push(await runTool(setup.tools, call));
    }
    messages.push({ role: "toolResults", results });
  }
  // Stopped while the last turn allowed was running its tools.
  if (signal?.aborted) return stopped("");
  return abandoned({ status: "gaveUp" });
}

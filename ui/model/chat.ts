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
  | { status: "gaveUp" };

/** Model turns allowed for one question. */
export const MAX_TURNS = 8;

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
 */
export async function ask(
  setup: ChatSetup,
  history: readonly ModelMessage[],
  question: string,
  onEvent: (event: ChatEvent) => void,
): Promise<{ outcome: Outcome; history: ModelMessage[] }> {
  const messages: ModelMessage[] = [...history, { role: "user", text: question }];
  const abandoned = (outcome: Outcome) => ({ outcome, history: [...history] });

  for (let turns = 0; turns < MAX_TURNS; turns++) {
    let turn: ModelTurn | null = null;
    const request = { system: setup.system, messages, tools: setup.tools.map((t) => t.spec) };
    for await (const event of setup.provider.streamTurn(request)) {
      if (event.type === "turn") turn = event.turn;
      else onEvent(event);
    }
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
      onEvent({ type: "tool", call });
      results.push(await runTool(setup.tools, call));
    }
    messages.push({ role: "toolResults", results });
  }
  return abandoned({ status: "gaveUp" });
}

// A model provider that plays back scripted turns, for tests of everything
// above the provider seam. It records the requests it was sent.

import type { ModelEvent, ModelProvider, ModelRequest, ModelTurn, StopReason, ToolCall } from "../model/provider";

/** One scripted turn: the events to stream, an error to throw, or a turn that plays itself. */
export type Script = ModelEvent[] | Error | ((signal?: AbortSignal) => AsyncIterable<ModelEvent>);

let nextTurn = 1;

/** A finished turn; `raw` is a marker so tests can see it replayed unchanged. */
export function turn(text: string, stop: StopReason = "end", toolCalls: ToolCall[] = []): ModelTurn {
  return { text, toolCalls, stop, raw: { scriptedTurn: nextTurn++ } };
}

/** A turn that streams `text` in the given pieces, then ends. */
export function says(...pieces: string[]): ModelEvent[] {
  return [
    ...pieces.map((delta): ModelEvent => ({ type: "text", delta })),
    { type: "turn", turn: turn(pieces.join("")) },
  ];
}

/** A turn that asks for tools. */
export function asks(...toolCalls: ToolCall[]): ModelEvent[] {
  return [{ type: "turn", turn: turn("", "tools", toolCalls) }];
}

/** A turn that streams `pieces` and then never finishes: it ends only by being stopped, as a cut connection does. */
export function stalls(...pieces: string[]): Script {
  return async function* (signal) {
    for (const delta of pieces) yield { type: "text", delta } satisfies ModelEvent;
    await new Promise<never>((_, reject) => {
      const cut = () => reject(new Error("the request was aborted"));
      if (signal?.aborted) cut();
      else signal?.addEventListener("abort", cut, { once: true });
    });
  };
}

export function createScriptedProvider(...scripts: Script[]) {
  const scripted = {
    /** Each request as it was sent (messages copied, since callers keep appending). */
    requests: [] as ModelRequest[],
    /** Resolve to let a turn begin; unset means turns start at once. */
    gate: null as Promise<void> | null,
    async *streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
      scripted.requests.push({ ...request, messages: [...request.messages] });
      if (scripted.gate) await scripted.gate;
      const script = scripts.shift();
      if (!script) throw new Error("the scripted provider ran out of turns");
      if (script instanceof Error) throw script;
      yield* typeof script === "function" ? script(signal) : script;
    },
  } satisfies ModelProvider & Record<string, unknown>;
  return scripted;
}

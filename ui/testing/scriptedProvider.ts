import type { ModelEvent, ModelProvider, ModelRequest, ModelTurn, StopReason, ToolCall, ToolSpec } from "../model/provider";
import { NO_CALLS, type CallUsage } from "../model/usage";

export type Script = ModelEvent[] | Error | ((signal?: AbortSignal) => AsyncIterable<ModelEvent>);

let nextTurn = 1;

export function turn(text: string, stop: StopReason = "end", toolCalls: ToolCall[] = [], usage: readonly CallUsage[] = NO_CALLS): ModelTurn {
  return { text, toolCalls, stop, usage, raw: { scriptedTurn: nextTurn++ } };
}

export function says(...pieces: string[]): ModelEvent[] {
  return [
    ...pieces.map((delta): ModelEvent => ({ type: "text", delta })),
    { type: "turn", turn: turn(pieces.join("")) },
  ];
}

export function asks(...toolCalls: ToolCall[]): ModelEvent[] {
  return [{ type: "turn", turn: turn("", "tools", toolCalls) }];
}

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

export function offeredTool(request: ModelRequest, name: string): ToolSpec {
  const tool = request.tools.find((offered) => offered.name === name);
  if (!tool) throw new Error(`Claude was not offered ${name}`);
  return tool;
}

export const TOOLS_OFFERED_IN_ORDER: readonly string[] = [
  "read_region",
  "plugin_controls",
  "write_notes",
  "copy_bars",
  "transform_notes",
  "put_words_on_notes",
  "set_project",
  "change_track",
  "change_clip",
  "mix_track",
  "set_view",
  "set_notes_behind",
  "pick_variation",
  "propose_lyrics",
  "lyrics_list",
  "ask_user",
  "update_checklist",
  "look_at_window",
  "set_aside_proposals",
];

export const toolNamesOffered = (request: ModelRequest) => request.tools.map((tool) => tool.name);

const asSent = (request: ModelRequest): ModelRequest => ({ ...request, messages: [...request.messages] });

export function createScriptedProvider(...scripts: Script[]) {
  const scripted = {
    requests: [] as ModelRequest[],
    gate: null as Promise<void> | null,
    async *streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent> {
      scripted.requests.push(asSent(request));
      if (scripted.gate) await scripted.gate;
      const script = scripts.shift();
      if (!script) throw new Error("the scripted provider ran out of turns");
      if (script instanceof Error) throw script;
      yield* typeof script === "function" ? script(signal) : script;
    },
  } satisfies ModelProvider & Record<string, unknown>;
  return scripted;
}

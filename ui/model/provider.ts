// The seam between SAW and whichever model answers. Everything here is
// provider-neutral, so a local model can sit behind the same interface later.

/** A tool the model may call. `inputSchema` is JSON Schema for an object. */
export interface ToolSpec {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
  strict: boolean;
}

/** The model asking for a tool to be run. `input` is unvalidated model output. */
export interface ToolCall {
  id: string;
  name: string;
  input: unknown;
}

export interface ToolResult {
  callId: string;
  content: string;
  isError: boolean;
}

/**
 * Why a turn ended: the model finished ("end"), wants tools run ("tools"),
 * ran out of output ("truncated"), declined ("refused"), or something else.
 */
export type StopReason = "end" | "tools" | "truncated" | "refused" | "other";

/** One finished model turn. */
export interface ModelTurn {
  text: string;
  toolCalls: ToolCall[];
  stop: StopReason;
  /** The provider's own record of the turn. Opaque here; sent back unchanged in later requests. */
  raw: unknown;
}

export type ModelMessage =
  | { role: "user"; text: string }
  | { role: "assistant"; turn: ModelTurn }
  | { role: "toolResults"; results: ToolResult[] };

export interface ModelRequest {
  system: string;
  messages: ModelMessage[];
  tools: ToolSpec[];
}

export type ModelEvent =
  /** More of the reply's text. */
  | { type: "text"; delta: string }
  /** The text streamed so far in this turn is void (the turn started over); drop it. */
  | { type: "restart" }
  /** Always last: the finished turn. */
  | { type: "turn"; turn: ModelTurn };

export interface ModelProvider {
  /**
   * Run one model turn: text as it arrives, then the finished turn. Throws
   * `ModelError`. When `signal` fires the request is dropped and the stream
   * throws.
   */
  streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent>;
}

export type ModelErrorKind = "auth" | "rateLimit" | "network" | "other";

/** A failed model call, with a message fit to show the user. */
export class ModelError extends Error {
  constructor(
    readonly kind: ModelErrorKind,
    message: string,
  ) {
    super(message);
    this.name = "ModelError";
  }
}

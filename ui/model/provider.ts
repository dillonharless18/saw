export type JsonObjectSchema = Record<string, unknown>;

export interface ToolSpec {
  name: string;
  description: string;
  inputSchema: JsonObjectSchema;
  strict: boolean;
}

export type UncheckedModelOutput = unknown;

export interface ToolCall {
  id: string;
  name: string;
  input: UncheckedModelOutput;
}

export interface ToolResult {
  callId: string;
  content: string;
  isError: boolean;
}

export type StopReason = "end" | "tools" | "truncated" | "refused" | "other";

export type ProviderRecordSentBackAsItIs = unknown;

export interface ModelTurn {
  text: string;
  toolCalls: ToolCall[];
  stop: StopReason;
  raw: ProviderRecordSentBackAsItIs;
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

export interface MoreReplyText {
  type: "text";
  delta: string;
}

export interface DropTheTextStreamedSoFar {
  type: "restart";
}

export interface FinishedTurnComesLast {
  type: "turn";
  turn: ModelTurn;
}

export type ModelEvent = MoreReplyText | DropTheTextStreamedSoFar | FinishedTurnComesLast;

export interface ModelProvider {
  streamTurn(request: ModelRequest, dropTheRequestOn?: AbortSignal): AsyncIterable<ModelEvent>;
}

export type ModelErrorKind = "auth" | "rateLimit" | "network" | "other";

export class ModelError extends Error {
  constructor(
    readonly kind: ModelErrorKind,
    messageForTheUser: string,
  ) {
    super(messageForTheUser);
    this.name = "ModelError";
  }
}

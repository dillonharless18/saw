import { NO_CALLS, type CallUsage } from "./usage";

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
  pictures?: readonly Picture[];
}

export type StopReason = "end" | "tools" | "truncated" | "refused" | "other";

export type ProviderRecordSentBackAsItIs = unknown;

export interface ModelTurn {
  text: string;
  toolCalls: ToolCall[];
  stop: StopReason;
  usage: readonly CallUsage[];
  raw: ProviderRecordSentBackAsItIs;
}

export const PICTURE_TYPES = ["image/png", "image/jpeg", "image/webp", "image/gif"] as const;

export type PictureType = (typeof PICTURE_TYPES)[number];

export interface Picture {
  mediaType: PictureType;
  data: string;
}

export const NO_PICTURES: readonly Picture[] = [];

export interface UserMessage {
  role: "user";
  text: string;
  pictures?: readonly Picture[];
}

export type ModelMessage =
  | UserMessage
  | { role: "assistant"; turn: ModelTurn }
  | { role: "toolResults"; results: ToolResult[] };

export interface ModelRequest {
  system: string;
  fixedSystemLength?: number;
  messages: ModelMessage[];
  tools: ToolSpec[];
}

export interface MoreReplyText {
  type: "text";
  delta: string;
}

export interface RestartedTurn {
  type: "restart";
}

export interface FinishedTurn {
  type: "turn";
  turn: ModelTurn;
}

export type ModelEvent = MoreReplyText | RestartedTurn | FinishedTurn;

export interface ModelProvider {
  streamTurn(request: ModelRequest, signal?: AbortSignal): AsyncIterable<ModelEvent>;
}

export type ModelErrorKind = "auth" | "rateLimit" | "network" | "other";

export class ModelError extends Error {
  constructor(
    readonly kind: ModelErrorKind,
    messageForTheUser: string,
    readonly spent: readonly CallUsage[] = NO_CALLS,
  ) {
    super(messageForTheUser);
    this.name = "ModelError";
  }
}

export const spendingOn = (error: ModelError, spent: readonly CallUsage[]): ModelError =>
  spent.length === 0 ? error : new ModelError(error.kind, error.message, [...error.spent, ...spent]);

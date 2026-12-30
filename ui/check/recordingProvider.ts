import type { CreateProvider } from "../model/askingAsKept";
import { ModelError, type ModelEvent, type ModelMessage, type ModelProvider, type ModelRequest, type ModelTurn } from "../model/provider";
import { type CallUsage, NOTHING_SPENT, spentAfter, type TokenUse } from "../model/usage";

export const LIMIT_REACHED = "The run's spending limit is reached, so SAW Check sent nothing more to Claude.";

export interface ToolCallSeen {
  name: string;
  input: unknown;
}

export interface ToolResultSeen {
  content: string;
  isError: boolean;
}

export interface CallRecord {
  runId: string;
  toolResultsSent: ToolResultSeen[];
  toolCalls: ToolCallSeen[];
  text: string;
  stop: string;
  failure: string | null;
  usage: CallUsage[];
  tokens: TokenUse;
  dollars: number;
}

export interface Ledger {
  runId: string;
  limitDollars: number;
  spentBefore: number;
}

export interface Recorder {
  createProvider: CreateProvider;
  calls: () => readonly CallRecord[];
  inFlight: () => number;
}

const lastToolResults = (messages: readonly ModelMessage[]): ToolResultSeen[] => {
  const last = messages.at(-1);
  return last?.role === "toolResults" ? last.results.map(({ content, isError }) => ({ content, isError })) : [];
};

const priced = (usage: readonly CallUsage[]) => spentAfter(NOTHING_SPENT, usage);

function recordOf(runId: string, request: ModelRequest, turn: ModelTurn | null, failure: ModelError | null): CallRecord {
  const usage = [...(turn?.usage ?? []), ...(failure?.spent ?? [])];
  const spent = priced(usage);
  return {
    runId,
    toolResultsSent: lastToolResults(request.messages),
    toolCalls: (turn?.toolCalls ?? []).map(({ name, input }) => ({ name, input })),
    text: turn?.text ?? "",
    stop: turn?.stop ?? "failed",
    failure: failure?.message ?? null,
    usage,
    tokens: spent.tokens,
    dollars: spent.dollars,
  };
}

export const dollarsOf = (calls: readonly CallRecord[]) => calls.reduce((total, call) => total + call.dollars, 0);

export function recorder(create: CreateProvider, ledger: Ledger, onCall: (calls: readonly CallRecord[]) => void = () => {}): Recorder {
  const calls: CallRecord[] = [];
  let inFlight = 0;
  const keep = (call: CallRecord) => {
    calls.push(call);
    onCall(calls);
  };
  const overTheLimit = () => ledger.spentBefore + dollarsOf(calls) >= ledger.limitDollars;

  const watched = (inner: ModelProvider): ModelProvider => ({
    async *streamTurn(request, signal): AsyncIterable<ModelEvent> {
      if (overTheLimit()) {
        const refused = new ModelError("other", LIMIT_REACHED);
        keep(recordOf(ledger.runId, request, null, refused));
        throw refused;
      }
      inFlight += 1;
      try {
        for await (const event of inner.streamTurn(request, signal)) {
          if (event.type === "turn") keep(recordOf(ledger.runId, request, event.turn, null));
          yield event;
        }
      } catch (error) {
        if (error instanceof ModelError) keep(recordOf(ledger.runId, request, null, error));
        throw error;
      } finally {
        inFlight -= 1;
      }
    },
  });

  return {
    createProvider: (apiKey, readProfile) => watched(create(apiKey, readProfile)),
    calls: () => calls,
    inFlight: () => inFlight,
  };
}

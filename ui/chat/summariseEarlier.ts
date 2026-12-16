import type { ChatSummary, SavedChatEntry } from "../bridge";
import type { ChatEvent } from "../model/chat";
import { ModelError, type ModelProvider, type ModelRequest, type ModelTurn } from "../model/provider";
import { SUMMARY_SYSTEM, summaryRequestText } from "./restoredHistory";

export const NO_SUMMARY = "Claude gave back no summary of the earlier conversation. Ask again to try once more.";

export interface Summarising {
  before: ChatSummary | null;
  older: readonly SavedChatEntry[];
  covers: number;
}

const summaryRequest = ({ before, older }: Summarising): ModelRequest => ({
  system: SUMMARY_SYSTEM,
  messages: [{ role: "user", text: summaryRequestText(before, older) }],
  tools: [],
});

async function lastTurnOf(events: AsyncIterable<{ type: string; turn?: ModelTurn }>): Promise<ModelTurn | null> {
  let last: ModelTurn | null = null;
  for await (const event of events) if (event.turn) last = event.turn;
  return last;
}

export async function summaryOf(
  provider: ModelProvider,
  summarising: Summarising,
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<ChatSummary> {
  try {
    const turn = await lastTurnOf(provider.streamTurn(summaryRequest(summarising), signal));
    if (turn && turn.usage.length > 0) onEvent({ type: "spent", calls: turn.usage });
    const text = turn?.stop === "end" ? turn.text.trim() : "";
    if (text === "") throw new Error(NO_SUMMARY);
    return { text, covers: summarising.covers };
  } catch (error) {
    if (error instanceof ModelError && error.spent.length > 0) onEvent({ type: "spent", calls: error.spent });
    throw error;
  }
}

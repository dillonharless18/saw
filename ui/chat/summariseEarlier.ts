import type { ChatSummary } from "../bridge";
import type { ChatEvent } from "../model/chat";
import { oneTurnOf } from "../model/oneTurn";
import type { ModelProvider, ModelRequest } from "../model/provider";
import { SUMMARY_SYSTEM, summaryRequestText, type Summarising } from "./restoredHistory";

export const NO_SUMMARY = "Claude gave back no summary of the earlier conversation. Ask again to try once more.";

const summaryRequest = ({ before, older }: Summarising): ModelRequest => ({
  system: SUMMARY_SYSTEM,
  messages: [{ role: "user", text: summaryRequestText(before, older) }],
  tools: [],
});

export async function summaryOf(
  provider: ModelProvider,
  summarising: Summarising,
  onEvent: (event: ChatEvent) => void,
  signal?: AbortSignal,
): Promise<ChatSummary> {
  const turn = await oneTurnOf(provider, summaryRequest(summarising), onEvent, signal);
  const text = turn?.stop === "end" ? turn.text.trim() : "";
  if (text === "") throw new Error(NO_SUMMARY);
  return { text, covers: summarising.covers };
}

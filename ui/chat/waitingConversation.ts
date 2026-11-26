import type { ChatSaved, SavedChatEntry } from "../bridge";

export function isWaitingForFirstSave(latestWriteOutcome: ChatSaved | null, conversation: readonly SavedChatEntry[]): boolean {
  return latestWriteOutcome === "waitingForFirstSave" && conversation.length > 0;
}

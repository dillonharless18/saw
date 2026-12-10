import type { ChatSaved, LyricsCard, SavedChatEntry } from "../bridge";

export interface HeldWithTheChat {
  conversation: readonly SavedChatEntry[];
  lyrics: readonly LyricsCard[];
}

const holdsNothing = ({ conversation, lyrics }: HeldWithTheChat): boolean => conversation.length === 0 && lyrics.length === 0;

export function isWaitingForFirstSave(latestWriteOutcome: ChatSaved | null, held: HeldWithTheChat): boolean {
  return latestWriteOutcome === "waitingForFirstSave" && !holdsNothing(held);
}

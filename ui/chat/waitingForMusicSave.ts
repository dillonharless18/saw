import type { ChatSaved } from "../bridge";

export type WhenToWriteWhatWaited = "now" | "onceAnswered" | "notNow";

export function whenToWriteWhatWaited(
  musicUnsaved: boolean,
  latestWriteOutcome: ChatSaved | null,
  writesUnanswered: number,
): WhenToWriteWhatWaited {
  if (musicUnsaved || latestWriteOutcome !== "waitingForMusicSave") return "notNow";
  return writesUnanswered > 0 ? "onceAnswered" : "now";
}

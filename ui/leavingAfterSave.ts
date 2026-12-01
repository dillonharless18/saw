import type { ConversationSaved } from "./chat/savedConversation";

export const SOMETHING_CHANGED_WHILE_SAVING = "Something changed while saving. Save again.";

export type AfterSavingToLeave = "goAhead" | "somethingChanged" | { failed: string };

export function afterSavingToLeave(musicStillUnsaved: boolean, conversation: ConversationSaved): AfterSavingToLeave {
  if (typeof conversation === "object") return conversation;
  if (musicStillUnsaved || conversation === "waitingForMusicSave") return "somethingChanged";
  return "goAhead";
}

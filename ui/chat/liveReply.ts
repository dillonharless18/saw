import type { ChatEvent } from "../model/chat";
import { describeToolCall } from "./toolActivity";

export interface Pending {
  text: string;
  activity: string | null;
}

export const NOTHING_YET: Pending = { text: "", activity: null };

export function pendingAfter(now: Pending, event: ChatEvent): Pending {
  if (event.type === "text") return { text: now.text + event.delta, activity: null };
  if (event.type === "restart") return NOTHING_YET;
  return { ...now, activity: describeToolCall(event.call) };
}

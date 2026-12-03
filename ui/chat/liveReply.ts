import type { ChatEvent } from "../model/chat";
import { describeToolCall } from "./toolActivity";

export interface Pending {
  text: string;
  status: string;
}

export const THINKING = "Thinking…";

export const NOTHING_YET: Pending = { text: "", status: THINKING };

export function pendingAfter(now: Pending, event: ChatEvent): Pending {
  if (event.type === "text") return { ...now, text: now.text + event.delta };
  if (event.type === "restart") return NOTHING_YET;
  if (event.type === "thinking") return { ...now, status: THINKING };
  return { ...now, status: describeToolCall(event.call) };
}

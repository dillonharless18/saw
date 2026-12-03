import type { ChatEvent } from "../model/chat";
import { describeToolCall, stepWorded } from "./toolActivity";

export interface Pending {
  text: string;
  status: string;
  steps: readonly string[];
}

export const THINKING = "Thinking…";

export const NOTHING_YET: Pending = { text: "", status: THINKING, steps: [] };

export function pendingAfter(now: Pending, event: ChatEvent): Pending {
  switch (event.type) {
    case "text":
      return { ...now, text: now.text + event.delta };
    case "restart":
      return { ...NOTHING_YET, steps: now.steps };
    case "thinking":
      return { ...now, status: THINKING };
    case "tool":
      return { ...now, status: describeToolCall(event.call), steps: [...now.steps, stepWorded(event.call, "done")] };
    case "toolEnded":
      return { ...now, steps: [...now.steps.slice(0, -1), stepWorded(event.call, event.outcome)] };
  }
}

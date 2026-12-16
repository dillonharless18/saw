import type { ChatEvent, ToolOutcome } from "../model/chat";
import type { ToolCall } from "../model/provider";
import { describeToolCall, isListedAsAStep, stepWorded } from "./toolActivity";

export interface Pending {
  text: string;
  status: string;
  steps: readonly string[];
}

export const THINKING = "Thinking…";

export const NOTHING_YET: Pending = { text: "", status: THINKING, steps: [] };

function rewordedStep(steps: readonly string[], call: ToolCall, outcome: ToolOutcome): readonly string[] {
  const place = steps.lastIndexOf(stepWorded(call, "done"));
  return place < 0 ? steps : steps.map((step, at) => (at === place ? stepWorded(call, outcome) : step));
}

export function pendingAfter(now: Pending, event: ChatEvent): Pending {
  switch (event.type) {
    case "text":
      return { ...now, text: now.text + event.delta };
    case "restart":
      return { ...NOTHING_YET, steps: now.steps };
    case "thinking":
      return { ...now, status: THINKING };
    case "tool":
      return { ...now, status: describeToolCall(event.call), steps: isListedAsAStep(event.call) ? [...now.steps, stepWorded(event.call, "done")] : now.steps };
    case "toolEnded":
      return { ...now, steps: rewordedStep(now.steps, event.call, event.outcome) };
    case "spent":
      return now;
  }
}

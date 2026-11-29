import { messageOf } from "../errors";
import type { Outcome } from "../model/chat";
import { ModelError } from "../model/provider";

export interface Said {
  from: "claude" | "notice";
  text: string;
}

export const STOPPED_NOTICE = "You stopped this reply.";
export const EMPTY_REPLY = "(Claude sent an empty reply.)";
export const CUT_OFF_NOTICE = "The reply was cut off before it finished. Try asking for less at once.";
export const REFUSED_NOTICE = "Claude declined to answer that.";
export const GAVE_UP_NOTICE = "Claude kept reading without answering, so the question was stopped. Try asking again.";

const claude = (text: string): Said[] => (text ? [{ from: "claude", text }] : []);
const notice = (text: string): Said => ({ from: "notice", text });

export function outcomeSaid(outcome: Outcome, shown: string): Said[] {
  switch (outcome.status) {
    case "stopped":
      return [...claude(shown), notice(STOPPED_NOTICE)];
    case "answered":
      return claude(outcome.text || EMPTY_REPLY);
    case "truncated":
      return [...claude(outcome.text), notice(CUT_OFF_NOTICE)];
    case "refused":
      return [notice(REFUSED_NOTICE)];
    case "gaveUp":
      return [notice(GAVE_UP_NOTICE)];
  }
}

export interface Failure {
  notice: string;
  askForAnotherKey: boolean;
}

export function failureSaid(error: unknown): Failure {
  if (!(error instanceof ModelError)) return { notice: `Something went wrong: ${messageOf(error)}`, askForAnotherKey: false };
  return { notice: error.message, askForAnotherKey: error.kind === "auth" };
}
